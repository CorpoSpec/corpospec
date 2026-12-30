use std::path::Path;

use corpospec_bridge::*;
use corpospec_ontology::*;
use corpospec_report::loader::load_company_data;
use corpospec_validate::runner::{InsightFilter, run_structured_with_dir};

use crate::app::App;

/// Load all data from disk and populate caches.
pub fn load_all(app: &mut App) {
    let corpospec_dir = find_corpospec_dir(&app.corpospec_root, &app.corpospec_dir_name);

    let load_result = load_company_data(&corpospec_dir);
    match load_result {
        Ok(data) => {
            // Extract baseline
            match extract_baseline(&data) {
                Ok(baseline) => {
                    app.baseline = Some(baseline);
                }
                Err(e) => {
                    app.baseline = None;
                    app.set_status(format!("Baseline error: {}", e));
                }
            }

            // Extract dilution scenario
            match extract_dilution_scenario(&data) {
                Ok(scenario) => {
                    app.dilution.scenario = Some(scenario);
                }
                Err(e) => {
                    app.dilution.scenario = None;
                    app.set_status(format!("Dilution error: {}", e));
                }
            }

            app.data = Some(data);
            app.load_error = None;
        }
        Err(e) => {
            app.data = None;
            app.baseline = None;
            app.load_error = Some(format!("{:#}", e));
        }
    }

    // Compute derived state
    recompute_simulation(app);
    recompute_runway(app);
    recompute_dilution(app);
    recompute_compliance(app);
    recompute_consistency(app);
}

/// Find the CorpoSpec directory relative to `root`, using the configured
/// directory name (default `.corpospec`). Falls back to treating `root`
/// itself as the CorpoSpec directory when the named subdirectory is absent.
fn find_corpospec_dir(root: &Path, dir_name: &str) -> std::path::PathBuf {
    let candidate = root.join(dir_name);
    if candidate.is_dir() {
        candidate
    } else {
        // Maybe root IS the CorpoSpec dir.
        root.to_path_buf()
    }
}

/// Recompute simulation from current state.
pub fn recompute_simulation(app: &mut App) {
    let baseline = match &app.baseline {
        Some(b) => b,
        None => {
            app.simulation.result = None;
            return;
        }
    };

    let (cash, rev, exp, hc) = baseline_to_simulation_params(baseline);
    match SimulationEngine::simulate_with_events(
        cash,
        rev,
        exp,
        hc,
        &app.simulation.events,
        app.simulation.horizon,
    ) {
        Ok(output) => app.simulation.result = Some(output),
        Err(e) => {
            app.simulation.result = None;
            app.set_status(format!("Simulation error: {}", e));
        }
    }
}

/// Recompute runway from baseline.
pub fn recompute_runway(app: &mut App) {
    let baseline = match &app.baseline {
        Some(b) => b,
        None => {
            app.runway_state.result = None;
            return;
        }
    };

    let projection = baseline_to_runway(baseline);
    match projection.calculate() {
        Ok(result) => app.runway_state.result = Some(result),
        Err(e) => {
            app.runway_state.result = None;
            app.set_status(format!("Runway error: {}", e));
        }
    }
}

/// Recompute dilution from current inputs.
pub fn recompute_dilution(app: &mut App) {
    let scenario = match &app.dilution.scenario {
        Some(s) => s.clone(),
        None => return,
    };

    let investment: f64 = app.dilution.investment.parse().unwrap_or(0.0);
    let pre_money: f64 = app.dilution.pre_money.parse().unwrap_or(0.0);
    let option_pool_pct: f64 = app.dilution.option_pool.parse::<f64>().unwrap_or(0.0) / 100.0;

    let terms = RoundTerms {
        investment_amount: investment,
        pre_money_valuation: pre_money,
        new_option_pool_pct: option_pool_pct,
    };

    match scenario.calculate(&terms) {
        Ok(result) => app.dilution.result = Some(result),
        Err(_) => app.dilution.result = None,
    }
}

/// Recompute compliance check.
pub fn recompute_compliance(app: &mut App) {
    let corpospec_dir = find_corpospec_dir(&app.corpospec_root, &app.corpospec_dir_name);
    let paths = match scan_file_paths(&corpospec_dir) {
        Ok(p) => p,
        Err(_) => return,
    };

    let result = ComplianceChecker::check(&app.compliance.framework, &paths);
    app.compliance.result = Some(result);
}

/// Recompute consistency check.
pub fn recompute_consistency(app: &mut App) {
    let data = match &app.data {
        Some(d) => d,
        None => return,
    };

    let consistency_data = aggregate_consistency(data);
    let report = ConsistencyCheck::check(&consistency_data);
    app.consistency.result = Some(report);
}

/// Run validation and store results.
pub fn run_validation(app: &mut App) {
    app.set_status("Running validation...".to_string());
    // Respect the configured CorpoSpec directory name so validation agrees
    // with `load_all`/`recompute_compliance`/`run_generate_report` instead of
    // hardcoding `.corpospec` via `run_structured`.
    let result = run_structured_with_dir(
        &app.corpospec_root,
        None,
        &app.corpospec_dir_name,
        InsightFilter::All,
    );
    match result {
        Ok(report) => {
            let msg = if report.passed {
                format!("Validation passed ({} layers)", report.layers.len())
            } else {
                format!(
                    "Validation failed: {} errors, {} warnings",
                    report.total_errors, report.total_warnings
                )
            };
            app.validation.result = Some(report);
            app.set_status(msg);
        }
        Err(e) => {
            app.set_status(format!("Validation error: {:#}", e));
        }
    }
}

/// Run coverage check.
pub fn run_coverage(app: &mut App) {
    app.set_status("Running coverage check...".to_string());
    let schemas_dir = app.corpospec_root.join("schemas");
    let result = corpospec_report::coverage::load_canonical_schemas(&schemas_dir);
    match result {
        Ok(canonical) => {
            let model = corpospec_report::coverage::model_schemas();
            let comparison = corpospec_report::coverage::compare_coverage(&canonical, &model);

            let mut total_canonical = 0usize;
            let mut total_missing = 0usize;
            let mut lines = Vec::new();

            for (slug, (missing, _extra)) in &comparison {
                let count = canonical.get(slug).map(|p| p.len()).unwrap_or(0);
                total_canonical += count;
                total_missing += missing.len();
                let covered = count - missing.len();
                if missing.is_empty() {
                    lines.push(format!("  ok   {} ({} fields)", slug, count));
                } else {
                    lines.push(format!(
                        "  MISS {} ({}/{} covered, {} missing)",
                        slug,
                        covered,
                        count,
                        missing.len()
                    ));
                }
            }

            let total_covered = total_canonical - total_missing;
            let pct = if total_canonical > 0 {
                total_covered as f64 / total_canonical as f64 * 100.0
            } else {
                100.0
            };
            lines.push(String::new());
            lines.push(format!(
                "Coverage: {}/{} fields ({:.1}%)",
                total_covered, total_canonical, pct
            ));
            if total_missing > 0 {
                lines.push(format!("{} fields missing", total_missing));
            } else {
                lines.push("All schema fields covered.".to_string());
            }

            let result_text = lines.join("\n");
            app.report.coverage = Some(result_text);
            if total_missing > 0 {
                app.set_status(format!("Coverage: {:.1}% ({} missing)", pct, total_missing));
            } else {
                app.set_status(format!("Coverage: {:.1}% -- all fields covered", pct));
            }
        }
        Err(e) => {
            app.report.coverage = Some(format!("Error: {:#}", e));
            app.set_status(format!("Coverage check failed: {:#}", e));
        }
    }
}

/// Open the last generated PDF with the system default viewer.
pub fn open_last_report(app: &mut App) {
    if let Some(ref path) = app.report.last_generated_path {
        match std::process::Command::new("open").arg(path).spawn() {
            Ok(_) => app.set_status(format!("Opened {}", path.display())),
            Err(e) => app.set_status(format!("Failed to open PDF: {}", e)),
        }
    } else {
        app.set_status("No report generated yet. Press 'g' first.".to_string());
    }
}

/// Generate PDF report.
pub fn run_generate_report(app: &mut App) {
    app.set_status("Generating report...".to_string());
    let output_path = app.corpospec_root.join("company-briefing.pdf");
    let config = corpospec_report::config::ReportConfig::default();
    let result = corpospec_report::generate::run_generate(
        &app.corpospec_root,
        &output_path,
        None,
        None,
        true,
        &config,
        Some(&app.corpospec_dir_name),
    );
    match result {
        Ok(()) => {
            let display = output_path.display().to_string();
            app.report.last_generated = Some(display.clone());
            app.report.last_generated_path = Some(output_path);
            app.set_status(format!("Report generated: {}", display));
        }
        Err(e) => {
            app.set_status(format!("Report generation failed: {:#}", e));
        }
    }
}
