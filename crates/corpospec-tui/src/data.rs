use corpospec_bridge::*;
use corpospec_ontology::*;
use corpospec_report::loader::{load_company_data, snapshot_rows};
use corpospec_validate::runner::{InsightFilter, run_structured_with_dir};

use crate::app::App;

/// Resolve the same directory for reading, validation and reporting.
fn directory_name(app: &App) -> &str {
    if app.corpospec_dir_name == ".corpospec"
        && !app.corpospec_root.join(".corpospec").exists()
        && app.corpospec_root.join("manifest.yaml").is_file()
    {
        "."
    } else {
        &app.corpospec_dir_name
    }
}

pub fn load_all(app: &mut App) {
    // Drop the previous snapshot, including derived reports, even on a failed reload.
    app.status = None;
    app.data = None;
    app.baseline = None;
    app.dilution.scenario = None;
    app.dilution.overissued.clear();
    app.dilution.issuers.clear();
    app.dilution.issuer_index = None;
    app.dilution.result = None;
    app.simulation.result = None;
    app.simulation.headcount_source = None;
    app.runway_state = Default::default();
    app.consistency = Default::default();
    app.compliance.result = None;
    app.compliance.selected_control = 0;
    app.validation = Default::default();
    app.report = Default::default();
    app.dashboard = Default::default();
    app.data_browser = Default::default();
    app.measures.reset();
    app.currency.clear();
    app.financial_note.clear();
    app.equity_note.clear();
    app.load_error = load_snapshot(app).err();
    if app.measures.path.is_some() && app.data_browser.rows.is_empty() {
        app.measures.report = None;
        app.measures.active = true;
    }
}

fn load_snapshot(app: &mut App) -> Result<(), String> {
    let dir = app.corpospec_root.join(directory_name(app));
    if !dir.join("manifest.yaml").is_file() {
        return Err(format!(
            "Missing manifest.yaml in {}. Check the directory and press r to reload.",
            dir.display()
        ));
    }
    let ordinary_snapshot = || {
        corpospec_report::inventory::Snapshot::load(&dir)
            .map_err(|e| format!("{e} Press 7 then Enter for details."))
    };
    let snapshot = if let Some(path) = &app.measures.path {
        match corpospec_report::measures::review(&app.corpospec_root, directory_name(app), path) {
            Ok((report, snapshot)) => {
                app.measures.set_report(report);
                snapshot
            }
            Err(error) => {
                // Keep Data and Validation usable after a failed reload.
                app.measures.active = true;
                app.measures.error = Some(error.to_string().chars().take(240).collect());
                ordinary_snapshot()?
            }
        }
    } else {
        ordinary_snapshot()?
    };
    // Link failures do not remove access to raw data or validation.
    app.data_browser.links.index(&snapshot);
    let records: std::collections::BTreeMap<_, _> = snapshot.records().collect();
    let inventory = snapshot.inventory();
    app.data_browser.excluded = inventory.invalid;
    app.data_browser.unmapped = inventory.unmapped;
    let financial_issues = inventory
        .roots
        .values()
        .any(|u| u.invalid > 0 && u.pillar == "financials");
    // Missing positions or acquisition evidence must not look like fewer issued shares.
    let equity_issues = [
        "stock-class",
        "stakeholder",
        "shareholder",
        "share-register",
        "equity-transaction",
    ]
    .iter()
    .any(|slug| inventory.roots.get(*slug).is_some_and(|u| u.invalid > 0));
    app.consistency.skip_equity = equity_issues;
    // The general report loader may omit unreadable records. Never treat
    // an incomplete input population as a successful consistency review.
    if ["contract", "metric", "okr", "financial-model"]
        .iter()
        .any(|slug| inventory.roots[*slug].invalid > 0)
    {
        app.consistency.error =
            Some("Invalid consistency inputs. Press 7 then Enter for details.".into());
    }
    let metadata = serde_json::to_value(inventory).map_err(|e| e.to_string())?;
    let paths = corpospec_validate::collect::collect_yaml_files(&dir).map_err(|e| e.to_string())?;
    let mut budget = corpospec_validate::yaml::Budget::with_limit(128 * 1024 * 1024);
    let mut errors = 0;
    let mut source = serde_json::json!({});
    let mut aliases = std::collections::BTreeMap::new();
    let mut readings = Vec::new();
    let mut missing = Vec::new();
    for path in paths {
        if path.starts_with(dir.join(".git")) {
            continue;
        }
        let rel = path
            .strip_prefix(&dir)
            .map_err(|_| "Unexpected document path")?;
        let relative = rel
            .to_str()
            .ok_or("Expected UTF-8 document names")?
            .replace('\\', "/");
        let value = if let Some(record) = records.get(relative.as_str()) {
            (*record).clone()
        } else if let Ok(local) = load_record(&path, &mut budget) {
            local
        } else {
            errors += 1;
            continue;
        };
        if let Some(id) = value["id"].as_str()
            && (rel.starts_with("entity") || rel.starts_with("people/team"))
        {
            aliases.insert(
                rel.with_extension("").to_string_lossy().replace('\\', "/"),
                id.to_owned(),
            );
        }
        if rel.starts_with("entity/equity/transactions")
            && !corpospec_validate::integrity::matches(&value)
        {
            app.consistency.skip_equity = true;
            app.consistency.error = Some(
                "An equity transaction content_hash disagrees with its payload. Run validation."
                    .into(),
            );
        }
        if rel.starts_with("metrics/snapshots") {
            match snapshot_rows(&value, &mut missing) {
                Ok(rows) => readings.extend(rows),
                Err(e) => app.consistency.error = Some(e.to_string()),
            }
        }
        let mut dest = &mut source;
        for (i, key) in rel.iter().enumerate() {
            let name = key.to_str().ok_or("Expected UTF-8 document names")?;
            if i == 0 {
                *app.data_browser.documents.entry(name.into()).or_default() += 1;
            }
            dest = &mut dest[name];
        }
        *dest = value;
    }
    match snapshot.consistency_coverage(&readings, &missing) {
        Ok(rows) => app.consistency.observations = rows,
        Err(e) => app.consistency.error = Some(e.to_string()),
    }
    // Decision front matter participates in the same graph as YAML records.
    // Keep the dashboard's YAML file totals separate from decisions.
    for (path, document) in records {
        if path.ends_with(".md") {
            let mut dest = &mut source;
            for key in path.split('/') {
                dest = &mut dest[key];
            }
            *dest = document.clone();
        }
    }
    if errors > 0 {
        app.data_browser.load(source, None, metadata)?;
        return Err(format!(
            "{} unreadable YAML files. Press 7 then Enter for details.",
            errors
        ));
    }
    let mut data = match load_company_data(&dir) {
        Ok(data) => data,
        Err(e) => {
            app.data_browser.load(source, None, metadata)?;
            return Err(e.to_string());
        }
    };
    // Keep source records and the rendered report faithful to the original spelling.
    app.consistency.okrs = data.governance.okrs.clone();
    if let Err(e) = snapshot.resolve_okr_metrics(&mut app.consistency.okrs) {
        app.consistency.error = Some(e.to_string());
    }
    drop(snapshot);
    let report = serde_json::to_value(&data).map_err(|e| e.to_string())?;
    if let Err(e) = resolve_equity_refs(&mut data.equity, &aliases) {
        app.consistency.skip_equity = true;
        app.consistency.error = Some(e.to_string());
    }
    match financial_context(&data) {
        Ok(_) if financial_issues => {
            app.financial_note = "Invalid financial records. Run validation.".into()
        }
        Ok(mut c) => {
            // The typed report omits company-local statement extensions.
            // Resolve headcount only on the statement selected by the bridge.
            let key = format!("/{}.yaml/custom/headcount", c.model.id.0);
            if let Some(value) = source.pointer(&key) {
                if let Some(count) = value.as_u64().and_then(|n| u32::try_from(n).ok()) {
                    c.baseline.headcount = count;
                    app.simulation.headcount_source = Some("statement");
                } else {
                    app.financial_note = "Check the reported headcount.".into();
                }
            } else if !data.people.team.is_empty() {
                app.simulation.headcount_source = Some("roster");
            }
            if app.financial_note.is_empty() {
                app.currency.clone_from(&c.model.currency.0);
                app.financial_note = format!("{} · {} mo", c.model.id.0, c.months);
                app.baseline = Some(c.baseline);
            }
        }
        Err(e) => app.financial_note = e.to_string(),
    }
    app.data_browser.load(source, Some(report), metadata)?;
    app.data = Some(data);
    select_issuer(app, None);
    recompute_simulation(app);
    recompute_runway(app);
    recompute_dilution(app);
    recompute_compliance(app);
    recompute_consistency(app);
    Ok(())
}

/// A group never implicitly selects an issuer or combines its share classes.
/// Reuse the loaded snapshot so switching a view cannot change the inputs.
pub(crate) fn cycle_issuer(app: &mut App) {
    let count = app.dilution.issuers.len();
    if count < 2 {
        return;
    }
    let next = app.dilution.issuer_index.map_or(0, |idx| (idx + 1) % count);
    select_issuer(app, Some(next));
    recompute_dilution(app);
}

fn select_issuer(app: &mut App, index: Option<usize>) {
    let Some(data) = app.data.as_ref() else {
        return;
    };
    let d = &mut app.dilution;
    d.issuer_index = index;
    d.scenario = None;
    d.result = None;
    d.overissued.clear();
    if app.consistency.skip_equity {
        app.equity_note = "Invalid equity records. Run validation.".into();
        return;
    }
    let tables = match cap_tables(&data.equity) {
        Ok(tables) => tables,
        Err(e) => {
            app.equity_note = e.to_string();
            return;
        }
    };
    if tables.len() > 1 {
        d.issuers = tables.keys().flatten().map(|id| id.to_string()).collect();
        if index.is_none() {
            app.equity_note = format!(
                "Multiple issuers. Press i to select an issuer.\n{}",
                d.issuers.join(" · ")
            );
            return;
        }
    }
    let Some(table) = tables.into_values().nth(index.unwrap_or_default()) else {
        app.equity_note = "No outstanding shares recorded.".into();
        return;
    };
    let issuer = table
        .entity
        .map_or_else(String::new, |id| format!("{id} · "));
    if table.scenario.total_outstanding == 0 && table.treasury_shares > 0 {
        app.equity_note = format!(
            "{issuer}All {} issued shares are held in treasury.",
            table.treasury_shares
        );
        return;
    }
    if table.scenario.total_outstanding == 0 {
        app.equity_note = format!("{issuer}No outstanding shares recorded.");
        return;
    }
    let currency = table.currency.unwrap_or("same units");
    app.equity_note = format!("{issuer}{currency}");
    if table.treasury_shares > 0 {
        app.equity_note
            .push_str(&format!(" · {} treasury excluded", table.treasury_shares));
    }
    if table.register_only
        && let Some(day) = table.register_as_of
    {
        app.equity_note.push_str(&format!(" · register {day}"));
    }
    for (id, class) in table.classes {
        if class.shortfall() > 0 {
            d.overissued.push((id.to_owned(), class.shortfall()));
        }
    }
    d.scenario = Some(table.scenario);
}

fn load_record(
    path: &std::path::Path,
    budget: &mut corpospec_validate::yaml::Budget,
) -> Result<serde_json::Value, ()> {
    use std::{fs::File, io::Read};
    let mut bytes = Vec::new();
    const MAX: u64 = 4 * 1024 * 1024;
    File::open(path)
        .map_err(|_| ())?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > MAX as usize {
        return Err(());
    }
    budget.parse(&bytes).map_err(|_| ())
}

pub fn recompute_simulation(app: &mut App) {
    app.simulation.selected_row = app
        .simulation
        .selected_row
        .min(app.simulation.horizon.saturating_sub(1));
    app.simulation.result = None;
    if let Some(baseline) = &app.baseline
        && let Some(data) = &app.data
        && let Ok(mut c) = financial_context(data)
    {
        c.baseline.headcount = baseline.headcount;
        match c.simulate(&app.simulation.events, app.simulation.horizon) {
            Ok(output) => app.simulation.result = Some(output),
            Err(e) => app.set_status(format!("Simulation error: {e}")),
        }
    }
}

pub fn recompute_runway(app: &mut App) {
    app.runway_state.result = None;
    if app.baseline.is_some()
        && let Some(data) = &app.data
        && let Ok(c) = financial_context(data)
    {
        match c.runway() {
            Ok(result) => app.runway_state.result = Some(result),
            Err(e) => app.set_status(format!("Runway error: {e}")),
        }
    }
}

pub fn recompute_dilution(app: &mut App) {
    app.dilution.result = None;
    let d = &app.dilution;
    let Some(scenario) = &d.scenario else { return };
    let (Ok(investment_amount), Ok(pre_money_valuation), Ok(pool)) = (
        d.investment.parse(),
        d.pre_money.parse(),
        d.option_pool.parse::<f64>(),
    ) else {
        app.set_status("Enter numeric terms for each field.".into());
        return;
    };
    match scenario.calculate(&RoundTerms {
        investment_amount,
        pre_money_valuation,
        new_option_pool_pct: pool / 100.0,
    }) {
        Ok(r) => app.dilution.result = Some(r),
        Err(e) => app.set_status(e.to_string()),
    }
}

/// Recompute compliance check.
pub fn recompute_compliance(app: &mut App) {
    app.compliance.result = None;
    if app.data.is_none() {
        return;
    }
    let corpospec_dir = app.corpospec_root.join(directory_name(app));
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

    let state = &mut app.consistency;
    state.result = None;
    if state.error.is_some() {
        return;
    }
    let inputs = consistency::ConsistencyInputs {
        contracts: &data.legal.contracts,
        metrics: &data.metrics,
        observations: &state.observations,
        okrs: &state.okrs,
        equity: (!state.skip_equity).then_some(&data.equity),
        statements: &data.financials.models,
    };
    match inputs.check(&today()) {
        Ok(mut review) => {
            review
                .report
                .violations
                .sort_by_key(|v| v.severity != ViolationSeverity::Error);
            state.skipped = review.skipped;
            state.result = Some(review.report);
        }
        Err(e) => state.error = Some(e.to_string()),
    }
}

/// Run validation and store results.
pub fn run_validation(app: &mut App) {
    app.set_status("Running validation...".to_string());
    // Respect the configured CorpoSpec directory name so validation agrees
    // with `load_all`/`recompute_compliance`/`run_generate_report` instead of
    // hardcoding `.corpospec` via `run_structured`.
    app.validation = Default::default();
    let result = run_structured_with_dir(
        &app.corpospec_root,
        None,
        directory_name(app),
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
    app.report.scroll = 0;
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

            if total_canonical == 0 {
                app.report.coverage = Some("No canonical schema fields found in schemas/.".into());
                return;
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
        Some(directory_name(app)),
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
