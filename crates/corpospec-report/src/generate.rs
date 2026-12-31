use std::path::{Path, PathBuf};
use std::process::Command;

use colored::Colorize;

use crate::config::{ReportConfig, SectionId};
use crate::error::{ReportError, ReportResult as Result};
use crate::loader;

fn bail<T>(message: impl Into<String>) -> Result<T> {
    Err(ReportError::Message(message.into()))
}

// Clear the typed fields before serializing for any template. Keep unrelated
// keys with the same spelling. The data-room appendix selects its own links.
fn separate_operating_links(data: &mut corpospec_types::aggregate::CompanyData) {
    data.manifest.operating_model = None;
    // Both historical and current spellings carry the same private prose.
    for entity in &mut data.entities {
        if let Some(custom) = &mut entity.custom {
            custom.relationship_to_operating_entity = None;
            custom.relationship_to_unstarter = None;
        }
    }
    for role in &mut data.people.roles {
        if let Some(boundaries) = role.custom.as_mut().and_then(|c| c.ip_boundaries.as_mut()) {
            boundaries.employer_work = None;
            boundaries.unstarter_work = None;
        }
    }
    if let Some(de) = &mut data.jurisdiction.de {
        de.handelsregister.incorporation_filing = None;
    }
    // Participation is a workforce aggregate. Only the private operating
    // appendix can receive this reading, including in single-entity reports.
    data.metrics.retain(|metric| {
        metric.calculation != Some(corpospec_types::commerce::YieldCalculation::SurveyResponseRate)
    });
    // An endpoint URI can carry credentials, signed parameters or a private
    // host. Remove it before serializing for any template, including custom ones.
    for connector in &mut data.integrations {
        if let Some(port) = &mut connector.input_port {
            port.endpoint = None;
        }
        connector.config = None;
        connector.typed_config = None;
        connector.secret_bindings.clear();
    }
    if let Some(brand) = &mut data.brand.foundation {
        brand.colors_ref = None;
        brand.typography_ref = None;
        brand.logo_ref = None;
        brand.iconography_ref = None;
        brand.voice_ref = None;
    }
    if let Some(sizing) = &mut data.market.sizing {
        sizing.icps.clear();
    }
    if let Some(strategy) = &mut data.market.gtm_strategy {
        strategy.market_sizing = None;
        strategy.competitive_landscape.clear();
    }
    for action in &mut data.legal.action_items {
        action.entity = None;
        action.owner = None;
        action.filing = None;
        action.depends_on.clear();
    }
    for statement in &mut data.financials.models {
        statement.revenue_breakdown = None;
    }
}

pub fn run_generate(
    root: &Path,
    output: &Path,
    template_dir: Option<&Path>,
    font_path: Option<&Path>,
    quiet: bool,
    config: &ReportConfig,
    corpospec_dir_name: Option<&str>,
) -> Result<()> {
    let include_operating = config
        .includes_operating_records()
        .map_err(ReportError::Message)?;
    let dir_name = corpospec_dir_name.unwrap_or(".corpospec");
    let corpospec_dir = root.join(dir_name);
    if !quiet {
        println!(
            "{} Loading CorpoSpec data from {}",
            ">>".cyan(),
            corpospec_dir.display()
        );
    }

    let register_only = config.sections == [SectionId::FieldRegister];
    let mut company = if register_only {
        None
    } else {
        let mut data = loader::load_company_data(&corpospec_dir)?;
        if let Some(period) = &config.period {
            if !quiet {
                println!("{} Filtering data for period {}", ">>".cyan(), period);
            }
            data = loader::filter_by_period(data, period)?;
        }
        Some(data)
    };

    // Determine template directory
    let template_path = template_dir
        .map(Path::to_path_buf)
        .or_else(|| find_template_dir().ok());

    if !quiet {
        println!(
            "{} Using template from {}",
            ">>".cyan(),
            template_path
                .as_deref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "embedded templates".into())
        );
        println!(
            "{} Profile: {}, Sections: {}",
            ">>".cyan(),
            config.profile,
            config.sections.len()
        );
    }

    // Create temp directory, copy templates, write data
    let tmp = tempfile::tempdir().map_err(|source| {
        ReportError::io("creating temp directory at", std::env::temp_dir(), source)
    })?;
    let tmp_path = tmp.path();

    if let Some(path) = template_path {
        copy_dir_recursive(&path, tmp_path)?;
    } else {
        unpack_templates(tmp_path)?;
    }

    // Serialize company data and inject report_config
    let mut data_value = if let Some(data) = company.as_mut() {
        separate_operating_links(data);
        loader::template_data(data, &corpospec_dir, config)?
    } else {
        // Only the minimized register reaches the template. Even a custom
        // main.typ gets no names, company payloads or brand metadata.
        let register = crate::register::Report::load(&corpospec_dir, None, None, false)
            .map_err(|e| ReportError::Message(format!("{e:#}")))?;
        serde_json::json!({
            "field_register": register,
            "manifest":{"corpospec_version":env!("CARGO_PKG_VERSION")},
            "generated_at":chrono::Utc::now().to_rfc3339(),
        })
    };
    data_value["report_config"] = serde_json::to_value(config)?;
    if let Some(data) = company.as_ref()
        && let Some(obj) = data_value.as_object_mut()
    {
        if include_operating {
            let operating = loader::operating_records(&corpospec_dir, config.period.as_deref())?;
            obj.insert("operating_records".into(), serde_json::to_value(operating)?);
        }
        if data.financials.models.is_empty()
            && config
                .sections
                .iter()
                .any(|id| matches!(id, SectionId::FinancialHighlights | SectionId::Financials))
        {
            let postings = loader::postings(&corpospec_dir, data, config.period.as_deref())?;
            obj.insert("postings".into(), serde_json::to_value(postings)?);
        }
        if config
            .sections
            .iter()
            .any(|id| matches!(id, SectionId::KeyMetrics | SectionId::Metrics))
        {
            let readings = loader::metric_readings(
                &corpospec_dir,
                &data.metrics,
                &data.entities,
                config.period.as_deref(),
            )?;
            obj.insert(
                "metric_readings".into(),
                serde_json::to_value(&readings.snapshots)?,
            );
            obj.insert("metric_intervals".into(), serde_json::to_value(readings)?);
        }
    }

    // Run typst compile
    if !quiet {
        println!("{} Compiling PDF with Typst", ">>".cyan());
    }

    let resolved_font_path = font_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| corpospec_dir.join("brand/fonts"));
    let resolved_font_path =
        std::fs::canonicalize(&resolved_font_path).unwrap_or(resolved_font_path);

    let mut typst_args = vec![
        "compile".to_string(),
        "main.typ".to_string(),
        "output.pdf".to_string(),
    ];
    if (!register_only || font_path.is_some()) && resolved_font_path.exists() {
        if !quiet {
            println!(
                "{} Using fonts from {}",
                ">>".cyan(),
                resolved_font_path.display()
            );
        }
        typst_args.push("--font-path".to_string());
        typst_args.push(resolved_font_path.to_string_lossy().to_string());
    } else if font_path.is_some() {
        eprintln!(
            "warning: font path {} does not exist — PDF will use fallback fonts",
            resolved_font_path.display()
        );
    }

    // Always load the default font bundle (Inter, Space Grotesk,
    // JetBrains Mono) as a second font-path. Corpospec-declared families win
    // when present because Typst resolves by name; the defaults only fire for
    // roles the corpospec does not ship (typically `mono` for B2C brands).
    // Prevents Typst from silently falling back to a generic serif.
    match find_default_fonts_dir() {
        Ok(defaults) => {
            // Both Typst invocations run inside the private temporary directory.
            let defaults = std::fs::canonicalize(&defaults).unwrap_or(defaults);
            if !quiet {
                println!(
                    "{} Loading default font bundle from {}",
                    ">>".cyan(),
                    defaults.display()
                );
            }
            typst_args.push("--font-path".to_string());
            typst_args.push(defaults.to_string_lossy().to_string());
        }
        Err(err) => {
            eprintln!(
                "warning: default font bundle unavailable ({}) — fallback roles may render as serif",
                err
            );
        }
    }

    // Resolve only the declared families, without copying a machine's font
    // catalogue into the template data. Preserve the brand records verbatim.
    if let Some(brand) = company
        .as_ref()
        .and_then(|data| data.brand.typography.as_ref())
        && let Ok(fonts) = Command::new("typst")
            .arg("fonts")
            .args(&typst_args[3..])
            .current_dir(tmp_path)
            .output()
        && fonts.status.success()
    {
        let listing = String::from_utf8_lossy(&fonts.stdout);
        let mut available = Vec::new();
        for family in &brand.families {
            for name in std::iter::once(&family.name).chain(&family.fallback_stack) {
                if listing.lines().any(|line| line.eq_ignore_ascii_case(name)) {
                    available.push(name);
                }
            }
        }
        data_value["available_fonts"] = serde_json::to_value(available)?;
    }
    let data_json = serde_json::to_string_pretty(&data_value)?;
    let data_path = tmp_path.join("data.json");
    std::fs::write(&data_path, &data_json)
        .map_err(|source| ReportError::io("writing", &data_path, source))?;

    let typst_output = Command::new("typst")
        .args(&typst_args)
        .current_dir(tmp_path)
        .output()
        .map_err(|source| {
            ReportError::io(
                "running typst compile — is typst installed?",
                tmp_path,
                source,
            )
        })?;

    if !typst_output.status.success() {
        let stderr = String::from_utf8_lossy(&typst_output.stderr)
            .trim()
            .to_string();
        return Err(ReportError::TypstCompile { stderr });
    }

    // Surface Typst warnings (font fallbacks, missing glyphs, etc.)
    if !typst_output.stderr.is_empty() {
        let stderr = String::from_utf8_lossy(&typst_output.stderr);
        eprintln!("typst: {}", stderr.trim());
    }

    // Copy output
    let generated = tmp_path.join("output.pdf");
    if register_only {
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut private = tempfile::NamedTempFile::new_in(parent)?;
        std::io::copy(&mut std::fs::File::open(&generated)?, private.as_file_mut())?;
        private
            .persist_noclobber(output)
            .map_err(|_| ReportError::msg("Choose a new file for the private register PDF."))?;
    } else {
        std::fs::copy(&generated, output)
            .map_err(|source| ReportError::io("copying PDF to", output, source))?;
    }

    let size = std::fs::metadata(output)
        .map_err(|source| ReportError::io("stat", output, source))?
        .len();
    if !quiet {
        println!(
            "{} Generated {} ({:.1} KB)",
            "ok".green().bold(),
            output.display(),
            size as f64 / 1024.0
        );
    }

    Ok(())
}

// A cargo-installed binary can outlive the registry's unpacked source tree.
// Keep every local Typst import available when no template directory exists.
fn unpack_templates(root: &Path) -> Result<()> {
    macro_rules! bundle {
        ($($name:literal),+ $(,)?) => {
            $(std::fs::write(root.join($name),include_str!(concat!("../template/",$name)))?;)+
        };
    }
    std::fs::create_dir_all(root.join("sections"))?;
    bundle!(
        "cover.typ",
        "layout.typ",
        "main.typ",
        "sections/ask-next-steps.typ",
        "sections/brand.typ",
        "sections/cap-table.typ",
        "sections/decisions-made.typ",
        "sections/entity.typ",
        "sections/executive-summary.typ",
        "sections/field-register.typ",
        "sections/financial-highlights.typ",
        "sections/financials.typ",
        "sections/fundraising.typ",
        "sections/governance.typ",
        "sections/integrations.typ",
        "sections/jurisdiction.typ",
        "sections/key-metrics.typ",
        "sections/knowledge.typ",
        "sections/legal.typ",
        "sections/market.typ",
        "sections/metrics.typ",
        "sections/okr-progress.typ",
        "sections/operating-records.typ",
        "sections/operations.typ",
        "sections/people.typ",
        "sections/privacy.typ",
        "sections/product.typ",
        "sections/registers.typ",
        "sections/risk-register.typ",
        "sections/sustainability.typ",
        "statement.typ",
        "theme.typ",
    );
    Ok(())
}

pub fn find_template_dir() -> Result<PathBuf> {
    // 1. Explicit override via environment variable (highest priority)
    if let Ok(dir) = std::env::var("CORPOSPEC_REPORT_TEMPLATE_DIR") {
        let candidate = PathBuf::from(&dir);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    // 2. Relative to the binary
    if let Ok(exe) = std::env::current_exe() {
        let candidate = exe.parent().unwrap_or(Path::new(".")).join("template");
        if candidate.exists() {
            return Ok(candidate);
        }
        // Try up from target/release or target/debug
        let candidate = exe
            .ancestors()
            .nth(3)
            .map(|p| p.join("template"))
            .unwrap_or_default();
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    // 3. Current directory
    let candidate = PathBuf::from("template");
    if candidate.exists() {
        return Ok(candidate);
    }

    // 4. Well-known system path
    let candidate = PathBuf::from("/usr/share/corpospec-report/template");
    if candidate.exists() {
        return Ok(candidate);
    }

    // 5. Compile-time fallback: resolve relative to the crate source directory
    let candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("template");
    if candidate.exists() {
        return Ok(candidate);
    }

    bail(
        "cannot find template directory. Set CORPOSPEC_REPORT_TEMPLATE_DIR or use --template-dir to specify it.",
    )
}

/// Locate the default font bundle shipped with the crate.
/// Mirrors `find_template_dir` probing order so binary, cwd, system installs,
/// and cargo-run all resolve without configuration.
pub fn find_default_fonts_dir() -> Result<PathBuf> {
    if let Ok(dir) = std::env::var("CORPOSPEC_REPORT_FONTS_DIR") {
        let candidate = PathBuf::from(&dir);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let candidate = exe.parent().unwrap_or(Path::new(".")).join("fonts");
        if candidate.exists() {
            return Ok(candidate);
        }
        let candidate = exe
            .ancestors()
            .nth(3)
            .map(|p| p.join("fonts"))
            .unwrap_or_default();
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    let candidate = PathBuf::from("fonts");
    if candidate.exists() {
        return Ok(candidate);
    }

    let candidate = PathBuf::from("/usr/share/corpospec-report/fonts");
    if candidate.exists() {
        return Ok(candidate);
    }

    let candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fonts");
    if candidate.exists() {
        return Ok(candidate);
    }

    bail(
        "cannot find default fonts directory. Set CORPOSPEC_REPORT_FONTS_DIR or reinstall the corpospec-report crate with its bundled font files.",
    )
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    // A flat or empty directory has no child directory that could
    // incidentally create its parent. Directory order is unspecified.
    std::fs::create_dir_all(dst)
        .map_err(|source| ReportError::io("creating directory", dst, source))?;
    for entry in std::fs::read_dir(src).map_err(|source| ReportError::io("reading", src, source))? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)
                .map_err(|source| ReportError::io("copying", &dst_path, source))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod observation_tests;
#[cfg(test)]
mod register_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ReportConfig, ReportProfile};
    use crate::testenv::{company_dir, examples_root, missing_prerequisite};
    use std::process::Command as StdCommand;

    #[test]
    fn copying_a_flat_or_empty_directory_creates_the_destination_first() {
        let temp = tempfile::tempdir().unwrap();
        let src = temp.path().join("source");
        std::fs::create_dir(&src).unwrap();
        let empty = temp.path().join("a/empty");
        copy_dir_recursive(&src, &empty).unwrap();
        assert!(empty.is_dir());
        std::fs::write(src.join("manifest.yaml"), "version: trial").unwrap();
        let flat = temp.path().join("b/flat");
        copy_dir_recursive(&src, &flat).unwrap();
        assert_eq!(
            std::fs::read_to_string(flat.join("manifest.yaml")).unwrap(),
            "version: trial"
        );
    }

    /// Whether a `typst` binary is on `$PATH`.
    ///
    /// A `false` return is routed through
    /// [`missing_prerequisite`](crate::testenv::missing_prerequisite), so it
    /// hard-fails under `CI` and only skips on a developer machine.
    fn typst_available() -> bool {
        let available = StdCommand::new("typst")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !available {
            missing_prerequisite("the typst binary");
        }
        available
    }

    #[test]
    fn data_room_bundle_renders_measured_work_and_its_source() {
        let tmp = tempfile::tempdir().unwrap();
        let templates = tmp.path().join("installed");
        unpack_templates(&templates).unwrap();
        assert!(templates.join("sections/operating-records.typ").is_file());
        if !typst_available() {
            return;
        }
        let file = tmp.path().join("private.pdf");
        let config = crate::config::build_config(
            "data-room",
            Some("operating-records"),
            None,
            Some("2026-05".into()),
        )
        .unwrap();
        run_generate(
            &examples_root(),
            &file,
            Some(&templates),
            None,
            true,
            &config,
            Some("forge"),
        )
        .unwrap();
        if let Ok(output) = StdCommand::new("pdftotext").arg(&file).arg("-").output() {
            assert!(output.status.success());
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.contains("Operating records") && text.contains("FF-0507"));
            assert!(text.contains("96.5") && text.contains("396 piece"));
            assert!(!text.contains("29520.00"));
        }
    }

    #[test]
    fn operating_links_render_only_selected_records_and_exact_stream_amounts() {
        if !typst_available() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let templates = tmp.path().join("installed");
        unpack_templates(&templates).unwrap();
        let file = tmp.path().join("operating.pdf");
        for (company, period, present, absent) in [
            (
                "acme",
                None,
                &[
                    "governance/model",
                    "brand/colors",
                    "brand/logo",
                    "brand/typography",
                    "brand/iconography",
                    "brand/voice",
                    "governance/decisions/0015-equity-pool",
                    "legal/regulatory-filings/berlin-registration",
                    "Prerequisite",
                    "people/team/alex-chen",
                    "market/competitors/asana",
                    "market/tam-sam-som",
                    "market/icp/smb-saas-founder",
                    "product/overview",
                    "Retention decimals",
                    "financials/tax/statutory/us-ca-sui-2026",
                    "US-CA",
                    "financials/tax/statutory/de-rv-2026",
                ][..],
                &["HRB ACME-EXAMPLE", "California Unemployment Insurance Code"][..],
            ),
            (
                "acme",
                Some("2025-09"),
                &[
                    "2025-09-30",
                    "legal/regulatory-filings/berlin-registration",
                    "2025-09-15",
                ][..],
                &[
                    "governance/model",
                    "market/competitors/asana",
                    "governance/decisions/0015-equity-pool",
                    "legal/action-items/de-transparenzregister",
                    "financials/tax/statutory/us-ca-sui-2026",
                ][..],
            ),
            (
                "forge",
                Some("2026-05"),
                &["operations/stock-movements/sleeves"][..],
                &[
                    "operations/returns/cedar-bend",
                    "evidence/forge/ff-0608/intake",
                ][..],
            ),
            (
                "forge",
                Some("2026-06"),
                &[
                    "operations/returns/cedar-bend",
                    "Received on hold",
                    "Returned to usable stock",
                    "Written off",
                    "evidence/forge/ff-0608/intake",
                    "evidence/forge/ff-0608/scrap",
                    "settlement unverified",
                    "68.00 USD",
                ][..],
                &["evidence/forge/ff-0608/refund"][..],
            ),
            (
                "swim",
                None,
                &[
                    "operations/service-series/spring-junior",
                    "lessons_per_place",
                    "commercial/customers/learning-club",
                    "operations/executions/club",
                    "Replaces session",
                    "6 attended of 6 booked",
                    "evidence/registers/junior-2026-05-16",
                ][..],
                &["1, 2, 3, 4, 5, 6"][..],
            ),
            (
                "swim",
                Some("2026-04"),
                &[
                    "operations/service-series/spring-adult",
                    "4 attended of 5 booked",
                    "operations/incidents/2026-04-18-roster",
                    "evidence/postponements/junior-2026-04-18",
                ][..],
                &[
                    "Replaces session",
                    "evidence/registers/junior-2026-05-16",
                    "operations/executions/club",
                ][..],
            ),
            (
                "creator-acme",
                Some("2026-10"),
                &[
                    "2026-10-01",
                    "2026-10-31",
                    "creator/revenue-streams/course-revenue",
                    "61250.00 USD",
                    "18500.00 USD",
                    "7389.30 USD",
                    "3970.00 USD",
                    "1490.70 USD",
                ][..],
                &["289000"][..],
            ),
            (
                "creator-acme",
                Some("2026-09"),
                &["Operating records"][..],
                &["financials/actuals/2026-10", "61250.00 USD", "7389.30 USD"][..],
            ),
        ] {
            let config = crate::config::build_config(
                "data-room",
                Some("operating-records"),
                None,
                period.map(str::to_owned),
            )
            .unwrap();
            run_generate(
                &examples_root(),
                &file,
                Some(&templates),
                None,
                true,
                &config,
                Some(company),
            )
            .unwrap();
            if let Ok(output) = StdCommand::new("pdftotext").arg(&file).arg("-").output() {
                assert!(output.status.success());
                let raw = String::from_utf8(output.stdout).unwrap();
                let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                for needle in present {
                    assert!(
                        text.contains(needle),
                        "{company} {period:?} missing {needle}"
                    );
                }
                for needle in absent {
                    assert!(
                        !text.contains(needle),
                        "{company} {period:?} leaked {needle}"
                    );
                }
            }
        }
    }

    #[test]
    fn operating_links_are_separate_from_general_template_data() {
        let mut acme = loader::load_company_data(&examples_root().join("acme")).unwrap();
        let before = serde_json::to_value(&acme).unwrap();
        separate_operating_links(&mut acme);
        let after = serde_json::to_value(&acme).unwrap();
        for path in [
            "/manifest/operating_model",
            "/brand/foundation/colors_ref",
            "/market/sizing/icps",
            "/market/gtm_strategy/market_sizing",
            "/market/gtm_strategy/competitive_landscape",
        ] {
            assert!(
                before.pointer(path).is_some() && after.pointer(path).is_none(),
                "{path}"
            );
        }
        for path in ["/market/icps", "/market/gtm_strategy/custom", "/entities"] {
            assert!(before.pointer(path).is_some(), "{path}");
            assert_eq!(before.pointer(path), after.pointer(path), "{path}");
        }
        let actions = after["legal"]["action_items"].as_array().unwrap();
        assert!(actions.iter().any(|a| a.get("custom").is_some()));
        for action in actions {
            assert!(action.get("item").is_some());
            for key in ["entity", "owner", "filing", "depends_on"] {
                assert!(action.get(key).is_none(), "{key}");
            }
        }

        let mut creator = loader::load_company_data(&examples_root().join("creator-acme")).unwrap();
        assert!(
            creator
                .financials
                .models
                .iter()
                .any(|m| m.revenue_breakdown.is_some())
        );
        separate_operating_links(&mut creator);
        assert!(
            creator
                .financials
                .models
                .iter()
                .all(|m| m.revenue_breakdown.is_none())
        );
        assert!(
            creator
                .financials
                .models
                .iter()
                .any(|m| m.income_statement.is_some())
        );
    }

    #[test]
    fn portable_text_stays_out_of_templates_and_register_summaries() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        copy_dir_recursive(&examples_root().join("forge"), root).unwrap();
        let company = root.join("entity/company.yaml");
        let manager = root.join("people/roles/general-manager.yaml");
        let entity = std::fs::read_to_string(&company).unwrap();
        let role = std::fs::read_to_string(&manager).unwrap();
        for (relationship, work) in [
            ("relationship_to_operating_entity", "employer_work"),
            ("relationship_to_unstarter", "unstarter_work"),
        ] {
            std::fs::write(
                &company,
                format!("{entity}\ncustom:\n  primary_role: KEEP_ROLE\n  {relationship}: PRIVATE_RELATION\n"),
            )
            .unwrap();
            std::fs::write(
                &manager,
                format!("{role}\ncustom:\n  ip_boundaries:\n    separation: KEEP_METHOD\n    {work}: PRIVATE_WORK\n"),
            )
            .unwrap();

            let mut data = loader::load_company_data(root).unwrap();
            let before = serde_json::to_value(&data).unwrap();
            let role_index = before["people"]["roles"]
                .as_array()
                .unwrap()
                .iter()
                .position(|r| r["id"] == "people/roles/general-manager")
                .unwrap();
            assert_eq!(
                before["entities"][0]["custom"][relationship],
                "PRIVATE_RELATION"
            );
            assert_eq!(
                before["people"]["roles"][role_index]["custom"]["ip_boundaries"][work],
                "PRIVATE_WORK"
            );
            separate_operating_links(&mut data);
            let config = ReportConfig::from_profile(ReportProfile::DataRoom);
            let after = loader::template_data(&mut data, root, &config).unwrap();
            let custom = &after["entities"][0]["custom"];
            let boundaries = &after["people"]["roles"][role_index]["custom"]["ip_boundaries"];
            assert!(custom.get(relationship).is_none());
            assert!(boundaries.get(work).is_none());
            assert_eq!(custom["primary_role"], "KEEP_ROLE");
            assert_eq!(boundaries["separation"], "KEEP_METHOD");

            // The register reads the original records separately. It lists
            // the paths without disclosing even the presence of either value.
            let register = crate::register::Report::load(root, None, None, false).unwrap();
            for (slug, path) in [
                ("entity", format!("custom.{relationship}")),
                ("role", format!("custom.ip_boundaries.{work}")),
            ] {
                let entry = register.entries.iter().find(|e| e.schema == slug).unwrap();
                let field = entry.fields.iter().find(|f| f.path == path).unwrap();
                assert_eq!(field.treatment, crate::register::Treatment::Withhold);
                assert_eq!(field.records, None);
                assert_eq!(field.samples, 0);
                assert_eq!(field.summary, None);
            }
            for projection in [after.to_string(), serde_json::to_string(&register).unwrap()] {
                assert!(!projection.contains("PRIVATE_RELATION"));
                assert!(!projection.contains("PRIVATE_WORK"));
            }
        }
    }

    #[test]
    fn non_data_room_profiles_do_not_supply_operating_records_to_templates() {
        if !typst_available() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        // Use a marker found exclusively in a private observation. Its calculation
        // name also occurs in the public metric definition and is safe to display.
        let company = tmp.path().join("company");
        std::fs::create_dir_all(&company).unwrap();
        copy_dir_recursive(&examples_root().join("forge"), &company).unwrap();
        let observation = company.join("metrics/observations/ff-0507.yaml");
        // Keep the lot tied to released stock. A separate dimension can carry
        // the private marker without invalidating the calculated observation.
        let body = std::fs::read_to_string(&observation).unwrap().replacen(
            "dimensions:\n",
            "dimensions:\n  - { name: inspection_group, value: PRIVATE_LOT_MARKER }\n",
            1,
        );
        assert!(body.contains("PRIVATE_LOT_MARKER"));
        assert!(body.contains("name: lot, value: FF-0507"));
        std::fs::write(observation, body).unwrap();
        // Use the profile's filename alias only on the private sizing link.
        // The existing market section still gets the profile's canonical ID.
        std::fs::rename(
            company.join("market/icp/shutdown-depot.yaml"),
            company.join("market/icp/private-link-marker.yaml"),
        )
        .unwrap();
        let sizing = company.join("market/tam-sam-som.yaml");
        let body = std::fs::read_to_string(&sizing).unwrap().replace(
            "market/icp/shutdown-depot",
            "market/icp/private-link-marker",
        );
        assert!(body.contains("private-link-marker"));
        std::fs::write(sizing, body).unwrap();
        let templates = tmp.path().join("check-profile");
        std::fs::create_dir_all(&templates).unwrap();
        std::fs::write(
            templates.join("main.typ"),
            r#"#let info = json("data.json")
#let requested = "operating-records" in info.report_config.sections
#assert(("operating_records" in info) == requested)
#assert(json.encode(info).contains("PRIVATE_LOT_MARKER") == requested)
#assert(json.encode(info).contains("private-link-marker") == requested)
#assert("operating_model" not in info.manifest)
#assert("icps" not in info.market.sizing)
#assert(info.market.icps.first().id == "market/icp/shutdown-depot")
#if requested {
  assert(info.operating_records.manifest.first().operating_model == "governance/model")
  assert(info.operating_records.at("market-sizing").first().icps == ("market/icp/private-link-marker",))
}
Profile check"#,
        )
        .unwrap();
        for profile in [
            ReportProfile::FounderBriefing,
            ReportProfile::BoardPack,
            ReportProfile::MonthlyUpdate,
            ReportProfile::DataRoom,
        ] {
            let config = ReportConfig::from_profile(profile).with_sections(vec![SectionId::Market]);
            run_generate(
                tmp.path(),
                &tmp.path().join("restricted.pdf"),
                Some(&templates),
                None,
                true,
                &config,
                Some("company"),
            )
            .unwrap();
        }
        run_generate(
            tmp.path(),
            &tmp.path().join("internal.pdf"),
            Some(&templates),
            None,
            true,
            &ReportConfig::from_profile(ReportProfile::DataRoom),
            Some("company"),
        )
        .unwrap();
    }

    #[test]
    fn rendered_profiles_use_complete_dated_evidence() {
        // Text extraction is an additional assertion when Poppler is installed.
        if !typst_available() || StdCommand::new("pdftotext").arg("-v").output().is_err() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("brief.pdf");
        let render = |company: &str, profile: &str, sections, period: Option<&str>| {
            let config =
                crate::config::build_config(profile, sections, None, period.map(str::to_owned))
                    .unwrap();
            run_generate(
                &examples_root(),
                &file,
                None,
                None,
                true,
                &config,
                Some(company),
            )
            .unwrap();
            let text = StdCommand::new("pdftotext")
                .arg(&file)
                .arg("-")
                .output()
                .unwrap();
            assert!(text.status.success());
            String::from_utf8(text.stdout).unwrap()
        };
        let report = render(
            "acme",
            "monthly-update",
            Some("financial-highlights,key-metrics,okr-progress"),
            None,
        );
        for value in ["$7,300,000", "-$555,000", "20.56", "190.5%", "114.6%"] {
            assert!(report.contains(value), "{value}");
        }
        assert!(!report.contains("$4,620,000"));
        assert!(!report.contains("pre-revenue"));
        let january = render("acme", "board-pack", Some("financials"), Some("2026-01"));
        assert!(january.contains("$7,995,000"));
        assert!(!january.contains("2026-03-31"));
        assert!(!january.contains("forecast"));
        let sparse = render("swim", "board-pack", Some("financials"), Some("2026-03"));
        assert!(sparse.contains("EUR"));
        assert!(sparse.contains("2026-03-13"));
        assert!(!sparse.contains("Limestone Sound Bank"));
        assert!(!sparse.contains("TS-2026-SP-02"));
        let fieldwork = render(
            "fieldwork",
            "founder-briefing",
            Some("knowledge,sustainability"),
            None,
        );
        assert!(fieldwork.contains("2026-04-09"));
        assert!(fieldwork.contains("0.72"));
        assert!(!fieldwork.contains("$77,000"));
        let ops = render("acme", "founder-briefing", Some("operations"), None);
        assert!(ops.contains("ai_suggestions_inline"));
        assert!(ops.contains("API Endpoints"));
    }

    #[test]
    fn statement_selection_and_progress_are_based_on_evidence() {
        if !typst_available() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for file in ["statement.typ", "theme.typ"] {
            std::fs::copy(find_template_dir().unwrap().join(file), dir.join(file)).unwrap();
        }
        std::fs::write(dir.join("data.json"), r#"{
            "entities":[{"id":"entity/main","functional_currency":"EUR"}],
            "financials":{"models":[
                {"id":"financials/actuals/a","entity":"entity/main","period":{"start":"2026-03-31"}},
                {"id":"financials/actuals/z","entity":"entity/main","period":{"start":"2024-01-01"}},
                {"id":"financials/actuals/x","entity":"entity/other","period":{"start":"2026-08-31"}},
                {"id":"financials/forecasts/up","entity":"entity/main","period":{"start":"2027-01-01"}}
            ]}
        }"#).unwrap();
        std::fs::write(
            dir.join("main.typ"),
            r#"
#import "theme.typ": *
#import "statement.typ": *
#assert.eq(latest.id, "financials/actuals/a")
#assert.eq(cash(latest), none)
#assert.eq(fmt-currency(-1234.56), "-€1,234.56")
#assert.eq(kr-progress((start_value: 10, current_value: 4, target_value: 0)), 0.6)
#assert.eq(kr-progress((start_value: 0, current_value: 4, target_value: 0)), none)
#assert.eq(kr-progress((current_value: 4, target_value: 10)), none)
"#,
        )
        .unwrap();
        let result = StdCommand::new("typst")
            .args(["compile", "main.typ"])
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    /// The report bundles Inter, Space
    /// Grotesk, and JetBrains Mono so Typst can resolve the default-role
    /// fallbacks declared in theme.typ even when the corpospec under report
    /// omits a role (typically `mono`).
    #[test]
    fn find_default_fonts_dir_returns_bundled_families() {
        let dir = find_default_fonts_dir().expect("default fonts directory should be found");
        let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        for (family, notice) in [
            ("Inter", "LICENSE.txt"),
            ("SpaceGrotesk", "OFL.txt"),
            ("JetBrainsMono", "OFL.txt"),
        ] {
            let font = dir.join(family).join(format!("{family}-Regular.ttf"));
            assert!(font.is_file(), "missing {}", font.display());
            let license = std::fs::read_to_string(bundle.join(family).join(notice))
                .expect("bundled fonts require an accompanying license");
            assert!(
                license.contains("SIL OPEN FONT LICENSE Version 1.1"),
                "{family}"
            );
        }
    }

    /// A missing monospace role falls back to the bundled JetBrains Mono.
    #[test]
    fn e2e_generate_succeeds_when_corpospec_omits_mono_role() {
        if !typst_available() {
            return;
        }
        // Modify a disposable copy to exercise the bundled monospace fallback.
        let source = examples_root().join("acme");
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().to_path_buf();
        let cloned = root.join(".corpospec");
        std::fs::create_dir_all(&cloned).unwrap();
        copy_dir_recursive(&source, &cloned).unwrap();

        let typo_path = cloned.join("brand/typography.yaml");
        let typo_raw = std::fs::read_to_string(&typo_path).unwrap();
        let mut typo: serde_yaml::Value = serde_yaml::from_str(&typo_raw).unwrap();
        if let Some(families) = typo.get_mut("families").and_then(|v| v.as_sequence_mut()) {
            families.retain(|family| {
                let roles = family
                    .get("roles")
                    .and_then(|r| r.as_sequence())
                    .cloned()
                    .unwrap_or_default();
                !roles
                    .iter()
                    .any(|r| r.as_str().is_some_and(|s| s == "mono"))
            });
        }
        std::fs::write(&typo_path, serde_yaml::to_string(&typo).unwrap()).unwrap();

        let output_path = root.join("report.pdf");
        let config = ReportConfig::from_profile(ReportProfile::FounderBriefing);
        run_generate(&root, &output_path, None, None, true, &config, None)
            .expect("report must generate even when the corpospec omits mono role");

        let bytes = std::fs::read(&output_path).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-");
        assert!(bytes.len() > 2048);
    }

    /// Keep imports pinned so offline users can prepare a matching Typst cache.
    #[test]
    fn template_preview_package_imports_are_pinned_and_known() {
        let template = find_template_dir().expect("template directory should be found");
        let re = regex::Regex::new(r"@preview/[A-Za-z0-9_-]+:[0-9]+\.[0-9]+\.[0-9]+")
            .expect("static regex compiles");

        let mut found = std::collections::BTreeSet::new();
        let mut stack = vec![template.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("template subdir is readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("typ") {
                    let text = std::fs::read_to_string(&path).expect("typ file is readable");
                    for m in re.find_iter(&text) {
                        found.insert(m.as_str().to_string());
                    }
                }
            }
        }

        let expected: std::collections::BTreeSet<String> =
            ["@preview/cetz:0.4.2", "@preview/fletcher:0.5.8"]
                .into_iter()
                .map(str::to_string)
                .collect();

        assert_eq!(
            found, expected,
            "Report imports changed. Verify the pinned Typst packages and update the offline cache."
        );
    }

    #[test]
    fn find_template_dir_succeeds() {
        let dir = find_template_dir().expect("template directory should be found");
        assert!(
            dir.join("main.typ").exists(),
            "template must contain main.typ"
        );
        assert!(
            dir.join("theme.typ").exists(),
            "template must contain theme.typ"
        );
        assert!(
            dir.join("layout.typ").exists(),
            "template must contain layout.typ"
        );
        assert!(
            dir.join("cover.typ").exists(),
            "template must contain cover.typ"
        );
        assert!(
            dir.join("sections").is_dir(),
            "template must contain sections/"
        );
    }

    #[test]
    fn e2e_generate_founder_briefing_from_example() {
        if !typst_available() {
            return;
        }
        let root = company_dir();

        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("report.pdf");
        let config = ReportConfig::from_profile(ReportProfile::FounderBriefing);

        run_generate(&root, &output_path, None, None, true, &config, Some("."))
            .expect("founder-briefing report generation must succeed");

        assert!(output_path.exists(), "PDF output must exist");
        let bytes = std::fs::read(&output_path).unwrap();
        assert!(
            bytes.len() > 1024,
            "PDF must be non-trivial (got {} bytes)",
            bytes.len()
        );
        assert_eq!(&bytes[..5], b"%PDF-", "output must be a valid PDF");
    }

    #[test]
    fn e2e_generate_all_profiles_from_example() {
        if !typst_available() {
            return;
        }
        let root = company_dir();

        for profile in [
            ReportProfile::FounderBriefing,
            ReportProfile::MonthlyUpdate,
            ReportProfile::BoardPack,
            ReportProfile::DataRoom,
        ] {
            let output_dir = tempfile::tempdir().unwrap();
            let output_path = output_dir.path().join("report.pdf");
            let config = ReportConfig::from_profile(profile);

            run_generate(&root, &output_path, None, None, true, &config, Some("."))
                .unwrap_or_else(|e| panic!("profile {} failed: {}", profile, e));

            let bytes = std::fs::read(&output_path).unwrap();
            assert!(
                bytes.len() > 512,
                "profile {} produced too-small PDF ({} bytes)",
                profile,
                bytes.len()
            );
            assert_eq!(
                &bytes[..5],
                b"%PDF-",
                "profile {} output must be PDF",
                profile
            );
        }
    }

    #[test]
    fn e2e_generate_with_custom_corpospec_dir_name() {
        if !typst_available() {
            return;
        }
        let root = examples_root();

        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("report.pdf");
        let config = ReportConfig::from_profile(ReportProfile::FounderBriefing);

        run_generate(&root, &output_path, None, None, true, &config, Some("acme"))
            .expect("explicit corpospec_dir_name must work");

        let bytes = std::fs::read(&output_path).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-");
    }

    #[test]
    fn e2e_generate_with_period_filter() {
        if !typst_available() {
            return;
        }
        let root = company_dir();

        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("report.pdf");
        let config = ReportConfig::from_profile(ReportProfile::MonthlyUpdate)
            .with_period("2026-Q1".to_string());

        run_generate(&root, &output_path, None, None, true, &config, Some("."))
            .expect("period-filtered report generation must succeed");

        let bytes = std::fs::read(&output_path).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-");
    }

    #[test]
    fn e2e_generate_with_section_subset() {
        if !typst_available() {
            return;
        }
        let root = company_dir();

        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("report.pdf");
        let config =
            ReportConfig::from_profile(ReportProfile::FounderBriefing).with_sections(vec![
                crate::config::SectionId::Entity,
                crate::config::SectionId::Financials,
            ]);

        run_generate(&root, &output_path, None, None, true, &config, Some("."))
            .expect("section-subset report generation must succeed");

        let bytes = std::fs::read(&output_path).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-");
    }

    /// No typst guard: `run_generate` fails while loading the missing
    /// directory, long before it would shell out to Typst.
    #[test]
    fn generate_fails_on_missing_corpospec_dir() {
        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("report.pdf");
        let config = ReportConfig::default();

        let result = run_generate(
            Path::new("/nonexistent/path"),
            &output_path,
            None,
            None,
            true,
            &config,
            None,
        );

        assert!(result.is_err());
        let msg = format!("{:#}", result.unwrap_err());
        assert!(
            msg.contains("directory not found") || msg.contains("manifest.yaml not found"),
            "error should mention what's missing, got: {msg}"
        );
    }

    /// Validates the complete E2E pipeline: load example data → serialize to
    /// JSON → compile with Typst → produce valid PDF. This test catches
    /// type mismatches between CorpoSpec YAML and the Rust types, and
    /// between the JSON output and the Typst templates.
    #[test]
    fn e2e_generate_validates_data_json_roundtrip() {
        if !typst_available() {
            return;
        }
        let root = company_dir();

        // Phase 1: Load company data (catches YAML → Rust type mismatches)
        let data =
            crate::loader::load_company_data(&root).expect("company data must load successfully");

        // Phase 2: Serialize to JSON (catches Serialize issues)
        let json = serde_json::to_value(&data).expect("company data must serialize to JSON");
        assert!(json.is_object());
        assert!(json.get("manifest").is_some(), "JSON must contain manifest");
        assert!(json.get("entities").is_some(), "JSON must contain entities");

        // Phase 3: Verify all expected sections have data
        let manifest = json.get("manifest").unwrap();
        assert_eq!(
            manifest.get("company_id").and_then(|v| v.as_str()),
            Some(data.manifest.company_id.as_str()),
            "manifest.company_id must match"
        );

        // Phase 4: Full PDF generation (catches template issues)
        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("roundtrip.pdf");
        let config = ReportConfig::from_profile(ReportProfile::FounderBriefing);

        run_generate(&root, &output_path, None, None, true, &config, Some("."))
            .expect("full roundtrip report generation must succeed");

        let bytes = std::fs::read(&output_path).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-");
        assert!(
            bytes.len() > 2048,
            "PDF should be substantial (got {} bytes)",
            bytes.len()
        );
    }

    /// The creator example has its own branding and a different set of pillars.
    #[test]
    fn e2e_generate_creator_briefing() {
        if !typst_available() {
            return;
        }
        let acme_root = examples_root();
        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("acme-report.pdf");
        let config = ReportConfig::from_profile(ReportProfile::FounderBriefing);

        run_generate(
            &acme_root,
            &output_path,
            None,
            None,
            true,
            &config,
            Some("creator-acme"),
        )
        .expect("Creator ACME founder-briefing report generation must succeed");

        assert!(output_path.exists(), "Creator ACME PDF output must exist");
        let bytes = std::fs::read(&output_path).unwrap();
        assert!(
            bytes.len() > 1024,
            "Creator ACME PDF must be non-trivial (got {} bytes)",
            bytes.len()
        );
        assert_eq!(&bytes[..5], b"%PDF-", "output must be a valid PDF");
    }

    #[test]
    fn e2e_generate_with_explicit_template_and_data_directory() {
        if !typst_available() {
            return;
        }
        let root = examples_root();
        let template_dir = find_template_dir().expect("template dir must be found");

        let output_dir = tempfile::tempdir().unwrap();
        let output_path = output_dir.path().join("custom-template.pdf");
        let config = ReportConfig::from_profile(ReportProfile::FounderBriefing);

        run_generate(
            &root,
            &output_path,
            Some(&template_dir),
            None,
            true,
            &config,
            Some("acme"),
        )
        .expect("custom-template report generation must succeed");

        let bytes = std::fs::read(&output_path).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-");
        assert!(
            bytes.len() > 2048,
            "custom-template PDF must be substantial (got {} bytes)",
            bytes.len()
        );
    }
}
