use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};
use glob::glob;

use corpospec_types::aggregate::*;
use corpospec_types::governance::Bdr;
use corpospec_types::market;
use corpospec_types::{
    api_endpoint::ApiEndpoint,
    change_request::ChangeRequest,
    consent_record::StandaloneConsentRecord,
    dpa::DataProcessingAgreement,
    emissions_inventory::EmissionsInventory,
    entity,
    feature_flag::FeatureFlagRecord,
    gdpr_dpia::GdprDpia,
    gdpr_processing_record::GdprProcessingRecord,
    gdpr_subject_request::GdprSubjectRequest,
    governance,
    incident::Incident,
    integration,
    knowledge_artefact::KnowledgeArtefact,
    manifest,
    meeting_record::MeetingRecord,
    metrics,
    process_map::ProcessMap,
    product::{self, FeatureMatrix, ProductFeature},
    release_record::ReleaseRecord,
    retention_schedule::RetentionSchedule,
    runbook::Runbook,
    service_catalog_entry::ServiceCatalogEntry,
    service_level_agreement::ServiceLevelAgreement,
    sop::StandardOperatingProcedure,
    subprocessor::SubprocessorEntry,
    supply_chain_due_diligence::SupplyChainDueDiligence,
    sustainability_disclosure::SustainabilityDisclosure,
};

use crate::error::{ReportError, ReportResult as Result};

fn bail<T>(message: impl Into<String>) -> Result<T> {
    Err(ReportError::Message(message.into()))
}

fn collect_yaml(root: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let full = root.join(pattern);
    let mut files: Vec<PathBuf> = glob(&full.to_string_lossy())?
        .filter_map(|e| e.ok())
        .collect();
    files.sort();
    Ok(files)
}

fn load_yaml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let content =
        std::fs::read_to_string(path).map_err(|source| ReportError::io("reading", path, source))?;
    serde_yaml::from_str(&content).map_err(|source| ReportError::yaml(path, source))
}

/// Load a collection of YAML files, skipping individual files that fail to
/// parse. Logs a warning for each skipped file via stderr. Returns `Err` only
/// if the glob pattern itself is invalid.
fn load_yaml_collection<T: serde::de::DeserializeOwned>(
    root: &Path,
    pattern: &str,
) -> Result<Vec<T>> {
    let mut result = Vec::new();
    for path in collect_yaml(root, pattern)? {
        match load_yaml::<T>(&path) {
            Ok(item) => result.push(item),
            Err(e) => {
                eprintln!("warning: skipping {}: {:#}", path.display(), e);
            }
        }
    }
    Ok(result)
}

fn extract_frontmatter(content: &str) -> Option<(&str, &str)> {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return None;
    }
    let after_first = &trimmed[3..];
    let end = after_first.find("\n---")?;
    let yaml = &after_first[..end];
    let body = &after_first[end + 4..];
    Some((yaml.trim(), body.trim()))
}

fn extract_title(body: &str) -> String {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(title) = trimmed.strip_prefix("# ") {
            return title.trim().to_string();
        }
    }
    String::new()
}

pub fn load_company_data(corpospec_root: &Path) -> Result<CompanyData> {
    if !corpospec_root.exists() {
        return bail(format!("directory not found: {}", corpospec_root.display()));
    }

    let manifest = load_manifest(corpospec_root)?;
    let mut entities = load_entities(corpospec_root)?;
    prioritize_primary_entity(&mut entities, &manifest);
    let equity = load_equity(corpospec_root)?;
    let financials = load_financials(corpospec_root)?;
    let people = load_people(corpospec_root)?;
    let products = load_products(corpospec_root)?;
    let feature_matrix = load_feature_matrix(corpospec_root)?;
    let product_features = load_product_features(corpospec_root)?;
    let market = load_market(corpospec_root)?;
    let metrics = load_metrics(corpospec_root)?;
    let governance = load_governance(corpospec_root)?;
    let brand = load_brand(corpospec_root)?;
    let legal = load_legal(corpospec_root)?;
    let integrations = load_integrations(corpospec_root)?;
    let privacy = load_privacy(corpospec_root)?;
    let operations = load_operations(corpospec_root)?;
    let knowledge = load_knowledge(corpospec_root)?;
    let sustainability = load_sustainability(corpospec_root)?;

    let jurisdiction = load_jurisdiction(corpospec_root)?;

    let generated_at = chrono::Utc::now().to_rfc3339();

    Ok(CompanyData {
        generated_at,
        manifest,
        entities,
        jurisdiction,
        equity,
        financials,
        people,
        products,
        feature_matrix,
        product_features,
        market,
        metrics,
        governance,
        brand,
        legal,
        integrations,
        privacy,
        operations,
        knowledge,
        sustainability,
    })
}

fn load_manifest(root: &Path) -> Result<manifest::Manifest> {
    let path = root.join("manifest.yaml");
    if !path.exists() {
        return bail(format!(
            "manifest.yaml not found at {} — is this a valid CorpoSpec directory?",
            path.display()
        ));
    }
    load_yaml(&path)
}

fn load_jurisdiction(root: &Path) -> Result<JurisdictionData> {
    // Support both nested (entity/jurisdiction/de.yaml) and flat
    // (entity/jurisdiction-de.yaml) layouts.
    let nested = root.join("entity/jurisdiction/de.yaml");
    let flat = root.join("entity/jurisdiction-de.yaml");
    let de = if nested.exists() {
        load_yaml(&nested).ok()
    } else if flat.exists() {
        load_yaml(&flat).ok()
    } else {
        None
    };
    Ok(JurisdictionData { de })
}

fn load_entities(root: &Path) -> Result<Vec<entity::Entity>> {
    load_yaml_collection(root, "entity/*.yaml")
}

/// Reorder entities so the one matching `manifest.company_id` comes first.
/// The cover page and layout header use `entities.first()` as the primary entity.
fn prioritize_primary_entity(entities: &mut [entity::Entity], manifest: &manifest::Manifest) {
    let target = format!("entity/{}", manifest.company_id);
    if let Some(pos) = entities.iter().position(|e| e.id.0 == target)
        && pos > 0
    {
        entities.swap(0, pos);
    }
}

fn load_equity(root: &Path) -> Result<EquityData> {
    let stock_classes = load_yaml_collection(root, "entity/equity/stock-classes/*.yaml")?;
    let stakeholders = load_yaml_collection(root, "entity/equity/stakeholders/*.yaml")?;

    Ok(EquityData {
        stock_classes,
        stakeholders,
    })
}

fn load_financials(root: &Path) -> Result<FinancialsData> {
    let mut models = Vec::new();

    // Load model, actuals, and forecasts — all conform to financial-model schema
    for pattern in &[
        "financials/model.yaml",
        "financials/actuals/*.yaml",
        "financials/forecasts/*.yaml",
    ] {
        for path in collect_yaml(root, pattern)? {
            if let Ok(m) = load_yaml(&path) {
                models.push(m);
            }
        }
    }

    // Bank accounts (optional)
    let bank_accounts = collect_yaml(root, "financials/bank-accounts.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    Ok(FinancialsData {
        models,
        bank_accounts,
    })
}

fn load_people(root: &Path) -> Result<PeopleData> {
    let team = load_yaml_collection(root, "people/team/*.yaml")?;
    let roles = load_yaml_collection(root, "people/roles/*.yaml")?;

    let org_structure = collect_yaml(root, "people/org.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    Ok(PeopleData {
        team,
        roles,
        org_structure,
    })
}

fn load_products(root: &Path) -> Result<Vec<product::Product>> {
    let mut result = Vec::new();
    for path in collect_yaml(root, "product/*.yaml")? {
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if fname == "feature-matrix.yaml" {
            continue;
        }
        match load_yaml::<product::Product>(&path) {
            Ok(item) => result.push(item),
            Err(e) => {
                eprintln!("warning: skipping {}: {:#}", path.display(), e);
            }
        }
    }
    Ok(result)
}

fn load_feature_matrix(root: &Path) -> Result<Option<FeatureMatrix>> {
    let path = root.join("product/feature-matrix.yaml");
    if path.exists() {
        Ok(Some(load_yaml(&path)?))
    } else {
        Ok(None)
    }
}

fn load_product_features(root: &Path) -> Result<Vec<ProductFeature>> {
    load_yaml_collection(root, "product/features/*.yaml")
}

fn load_market(root: &Path) -> Result<MarketData> {
    let sizing = collect_yaml(root, "market/tam-sam-som.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    let gtm_strategy = collect_yaml(root, "market/gtm-strategy.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    // Campaigns
    let mut campaigns = Vec::new();
    for path in collect_yaml(root, "market/campaigns/*.yaml")? {
        if let Ok(val) = load_yaml::<market::Campaign>(&path) {
            campaigns.push(val);
        }
    }

    // Services pricing
    let services_pricing = collect_yaml(root, "market/services-pricing.yaml")?
        .first()
        .and_then(|p| load_yaml::<market::ServicesPricing>(p).ok());

    // ICPs
    let mut icps = Vec::new();
    for path in collect_yaml(root, "market/icp/*.yaml")? {
        if let Ok(val) = load_yaml::<market::Icp>(&path) {
            icps.push(val);
        }
    }

    // Competitors
    let mut competitors = Vec::new();
    for path in collect_yaml(root, "market/competitors/*.yaml")? {
        if let Ok(val) = load_yaml::<market::Competitor>(&path) {
            competitors.push(val);
        }
    }

    // Monetizations
    let mut monetizations = Vec::new();
    for path in collect_yaml(root, "market/monetization/*.yaml")? {
        if let Ok(val) = load_yaml::<market::Monetization>(&path) {
            monetizations.push(val);
        }
    }

    Ok(MarketData {
        sizing,
        gtm_strategy,
        campaigns,
        services_pricing,
        icps,
        competitors,
        monetizations,
    })
}

fn load_metrics(root: &Path) -> Result<Vec<metrics::MetricDefinition>> {
    load_yaml_collection(root, "metrics/definitions/*.yaml")
}

fn load_governance(root: &Path) -> Result<GovernanceData> {
    let decisions = load_bdrs(root)?;
    let okrs = load_yaml_collection(root, "governance/strategy/okrs/*.yaml")?;

    let board = collect_yaml(root, "governance/board/members.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    let resolutions = load_yaml_collection(root, "governance/resolutions/*.yaml")?;

    let risk_register = collect_yaml(root, "governance/risk/*.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    Ok(GovernanceData {
        decisions,
        okrs,
        board,
        resolutions,
        risk_register,
    })
}

fn load_bdrs(root: &Path) -> Result<Vec<governance::BdrRecord>> {
    let pattern = root.join("governance/decisions/*.md");
    let mut files: Vec<PathBuf> = glob(&pattern.to_string_lossy())?
        .filter_map(|e| e.ok())
        .collect();
    files.sort();

    let mut records = Vec::new();
    for path in files {
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("warning: skipping {}: {}", path.display(), e);
                continue;
            }
        };

        let Some((yaml_str, body)) = extract_frontmatter(&content) else {
            continue;
        };

        let frontmatter: Bdr = match serde_yaml::from_str(yaml_str) {
            Ok(fm) => fm,
            Err(e) => {
                eprintln!("warning: skipping {}: {}", path.display(), e);
                continue;
            }
        };

        let title = extract_title(body);

        records.push(governance::BdrRecord {
            frontmatter,
            title,
            body: body.to_string(),
        });
    }

    Ok(records)
}

fn load_brand(root: &Path) -> Result<BrandData> {
    let foundation = collect_yaml(root, "brand/foundation.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());
    let colors = collect_yaml(root, "brand/colors.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());
    let typography = collect_yaml(root, "brand/typography.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());
    let logo = collect_yaml(root, "brand/logo.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());
    let voice = collect_yaml(root, "brand/voice.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());
    let architecture = collect_yaml(root, "brand/architecture.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    Ok(BrandData {
        foundation,
        colors,
        typography,
        logo,
        voice,
        architecture,
    })
}

fn load_legal(root: &Path) -> Result<LegalData> {
    let contracts = load_yaml_collection(root, "legal/contracts/*.yaml")?;
    let controls = load_yaml_collection(root, "legal/controls/*.yaml")?;
    let policies = load_yaml_collection(root, "legal/policies/*.yaml")?;
    let action_items = load_yaml_collection(root, "legal/action-items/*.yaml")?;

    Ok(LegalData {
        contracts,
        controls,
        policies,
        action_items,
    })
}

fn load_integrations(root: &Path) -> Result<Vec<integration::Integration>> {
    let mut sources = load_yaml_collection(root, "integrations/sources/*.yaml")?;
    let destinations = load_yaml_collection(root, "integrations/destinations/*.yaml")?;
    sources.extend(destinations);
    Ok(sources)
}

/// Load privacy pillar. Every collection is optional; an
/// empty `PrivacyData` is the correct state for a company that has
/// not yet recorded any GDPR processing activity. Subdirectories are
/// the canonical layout per `corpospec_types::ROOTS`.
fn load_privacy(root: &Path) -> Result<PrivacyData> {
    Ok(PrivacyData {
        processing_records: load_yaml_collection::<GdprProcessingRecord>(
            root,
            "privacy/processing-records/*.yaml",
        )?,
        dpias: load_yaml_collection::<GdprDpia>(root, "privacy/dpias/*.yaml")?,
        subject_requests: load_yaml_collection::<GdprSubjectRequest>(
            root,
            "privacy/subject-requests/*.yaml",
        )?,
        consents: load_yaml_collection::<StandaloneConsentRecord>(root, "privacy/consents/*.yaml")?,
        dpas: load_yaml_collection::<DataProcessingAgreement>(root, "privacy/dpas/*.yaml")?,
        subprocessors: load_yaml_collection::<SubprocessorEntry>(
            root,
            "privacy/subprocessors/*.yaml",
        )?,
        retention_schedules: load_yaml_collection::<RetentionSchedule>(
            root,
            "privacy/retention-schedules/*.yaml",
        )?,
    })
}

/// Load operations pillar. Subdir names follow the YAML
/// layout in `.corpospec/operations/`: services/, slas/,
/// sops/, runbooks/, processes/, incidents/, change-requests/,
/// releases/, api_endpoints/, feature-flags/.
fn load_operations(root: &Path) -> Result<OperationsData> {
    Ok(OperationsData {
        services: load_yaml_collection::<ServiceCatalogEntry>(root, "operations/services/*.yaml")?,
        slas: load_yaml_collection::<ServiceLevelAgreement>(root, "operations/slas/*.yaml")?,
        sops: load_yaml_collection::<StandardOperatingProcedure>(root, "operations/sops/*.yaml")?,
        runbooks: load_yaml_collection::<Runbook>(root, "operations/runbooks/*.yaml")?,
        processes: load_yaml_collection::<ProcessMap>(root, "operations/processes/*.yaml")?,
        incidents: load_yaml_collection::<Incident>(root, "operations/incidents/*.yaml")?,
        change_requests: load_yaml_collection::<ChangeRequest>(
            root,
            "operations/change-requests/*.yaml",
        )?,
        releases: load_yaml_collection::<ReleaseRecord>(root, "operations/releases/*.yaml")?,
        api_endpoints: load_yaml_collection::<ApiEndpoint>(
            root,
            "operations/api_endpoints/*.yaml",
        )?,
        feature_flags: load_yaml_collection::<FeatureFlagRecord>(
            root,
            "operations/feature-flags/*.yaml",
        )?,
    })
}

/// Load knowledge pillar. Two collections: `artefacts/` for
/// long-lived institutional documents (architecture, post-mortems,
/// onboarding) and `meetings/` for recorded meeting decisions.
fn load_knowledge(root: &Path) -> Result<KnowledgeData> {
    // Knowledge artefacts in `.corpospec/knowledge/architecture/`
    // — accept any nested layout below `knowledge/` so the report
    // surfaces every artefact regardless of how the company chooses to
    // file them (architecture/, post-mortems/, training/, …).
    let mut artefact_paths = collect_yaml(root, "knowledge/**/*.yaml")?;
    artefact_paths.retain(|p| {
        // Exclude meeting records — they live under knowledge/meetings/
        // but are surfaced via their own field.
        let lossy = p.to_string_lossy();
        !lossy.contains("/meetings/") && !lossy.contains("\\meetings\\")
    });
    let mut artefacts: Vec<KnowledgeArtefact> = Vec::new();
    for path in artefact_paths {
        match load_yaml::<KnowledgeArtefact>(&path) {
            Ok(item) => artefacts.push(item),
            Err(e) => eprintln!("warning: skipping {}: {:#}", path.display(), e),
        }
    }
    Ok(KnowledgeData {
        artefacts,
        meetings: load_yaml_collection::<MeetingRecord>(root, "knowledge/meetings/*.yaml")?,
    })
}

/// Load sustainability pillar. Three collections:
/// emissions inventories (Scope 1/2/3), CSRD/SBTi disclosures, and
/// CSDDD/LkSG supply-chain due-diligence evidence.
fn load_sustainability(root: &Path) -> Result<SustainabilityData> {
    Ok(SustainabilityData {
        emissions_inventories: load_yaml_collection::<EmissionsInventory>(
            root,
            "sustainability/emissions-inventories/*.yaml",
        )?,
        disclosures: load_yaml_collection::<SustainabilityDisclosure>(
            root,
            "sustainability/disclosures/*.yaml",
        )?,
        supply_chain_due_diligence: load_yaml_collection::<SupplyChainDueDiligence>(
            root,
            "sustainability/supply-chain-due-diligence/*.yaml",
        )?,
    })
}

/// Parse a period spec into a date range (inclusive start, inclusive end).
///
/// Supported formats:
/// - `YYYY-QN` — quarter (e.g. `2026-Q1` → 2026-01-01..2026-03-31)
/// - `YYYY-MM` — month (e.g. `2026-03` → 2026-03-01..2026-03-31)
/// - `YYYY` — full year (e.g. `2026` → 2026-01-01..2026-12-31)
pub fn period_to_date_range(spec: &str) -> Result<(NaiveDate, NaiveDate)> {
    let spec = spec.trim();

    // YYYY-QN
    if let Some((year_part, quarter_part)) = spec.split_once("-Q") {
        let year: i32 = year_part
            .parse()
            .map_err(|_| ReportError::msg(format!("invalid year in period '{spec}'")))?;
        let quarter: u32 = quarter_part
            .parse()
            .map_err(|_| ReportError::msg(format!("invalid quarter in period '{spec}'")))?;
        if !(1..=4).contains(&quarter) {
            return bail(format!("quarter must be 1-4, got {quarter}"));
        }
        let start_month = (quarter - 1) * 3 + 1;
        let end_month = quarter * 3;
        let start = NaiveDate::from_ymd_opt(year, start_month, 1)
            .ok_or_else(|| ReportError::msg("invalid start date"))?;
        let end_day = last_day_of_month(year, end_month);
        let end = NaiveDate::from_ymd_opt(year, end_month, end_day)
            .ok_or_else(|| ReportError::msg("invalid end date"))?;
        return Ok((start, end));
    }

    // YYYY-MM
    let dash_parts: Vec<&str> = spec.split('-').collect();
    if dash_parts.len() == 2 {
        let year: i32 = dash_parts[0]
            .parse()
            .map_err(|_| ReportError::msg(format!("invalid year in period '{spec}'")))?;
        let month: u32 = dash_parts[1]
            .parse()
            .map_err(|_| ReportError::msg(format!("invalid month in period '{spec}'")))?;
        if !(1..=12).contains(&month) {
            return bail(format!("month must be 1-12, got {month}"));
        }
        let start = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| ReportError::msg("invalid start date"))?;
        let end_day = last_day_of_month(year, month);
        let end = NaiveDate::from_ymd_opt(year, month, end_day)
            .ok_or_else(|| ReportError::msg("invalid end date"))?;
        return Ok((start, end));
    }

    // YYYY
    if dash_parts.len() == 1 {
        let year: i32 = spec
            .parse()
            .map_err(|_| ReportError::msg(format!("invalid year in period '{spec}'")))?;
        let start = NaiveDate::from_ymd_opt(year, 1, 1)
            .ok_or_else(|| ReportError::msg("invalid start date"))?;
        let end = NaiveDate::from_ymd_opt(year, 12, 31)
            .ok_or_else(|| ReportError::msg("invalid end date"))?;
        return Ok((start, end));
    }

    bail(format!(
        "invalid period format '{spec}'. Expected: YYYY-QN, YYYY-MM, or YYYY"
    ))
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    // The first day of the next month minus one day
    if month == 12 {
        31
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
            .map(|d| d.pred_opt().map(|p| p.day()).unwrap_or(28))
            .unwrap_or(28)
    }
}

/// Filter company data to only include time-scoped entries within the period.
///
/// Non-time-scoped data (entity, people, brand, legal, etc.) passes through unchanged.
pub fn filter_by_period(mut data: CompanyData, period_spec: &str) -> Result<CompanyData> {
    let (range_start, range_end) = period_to_date_range(period_spec)?;

    // Filter financial models: keep those whose period.start falls within range
    data.financials.models.retain(|model| {
        let period = match serde_json::to_value(model) {
            Ok(v) => v,
            Err(_) => return true, // keep on serialization error
        };
        let period_obj = period.get("period");
        let start_str = period_obj
            .and_then(|p| p.get("start"))
            .and_then(|s| s.as_str());

        match start_str {
            Some(s) => match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
                Ok(d) => d >= range_start && d <= range_end,
                Err(_) => true, // keep if date can't be parsed
            },
            None => true, // keep if no start date
        }
    });

    // Filter BDR decisions: keep those whose date falls within range
    data.governance.decisions.retain(|bdr| {
        let date_str = &bdr.frontmatter.date.0;
        match NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
            Ok(d) => d >= range_start && d <= range_end,
            Err(_) => true, // keep if date can't be parsed
        }
    });

    // Filter OKRs: keep those whose period overlaps the range
    data.governance.okrs.retain(|okr| {
        let period = match serde_json::to_value(okr) {
            Ok(v) => v,
            Err(_) => return true,
        };
        let period_obj = period.get("period");
        let start_str = period_obj
            .and_then(|p| p.get("start"))
            .and_then(|s| s.as_str());
        let end_str = period_obj
            .and_then(|p| p.get("end"))
            .and_then(|s| s.as_str());

        let okr_start = start_str.and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        let okr_end = end_str.and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());

        match (okr_start, okr_end) {
            (Some(s), Some(e)) => s <= range_end && e >= range_start,
            (Some(s), None) => s <= range_end,
            (None, Some(e)) => e >= range_start,
            (None, None) => true, // keep if no period at all
        }
    });

    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_frontmatter_valid() {
        let content = "---\nid: test\nstatus: accepted\n---\n# Title\n\nBody text.";
        let (yaml, body) = extract_frontmatter(content).unwrap();
        assert!(yaml.contains("id: test"));
        assert!(yaml.contains("status: accepted"));
        assert!(body.contains("# Title"));
        assert!(body.contains("Body text."));
    }

    #[test]
    fn extract_frontmatter_returns_none_without_opening() {
        assert!(extract_frontmatter("no frontmatter here").is_none());
    }

    #[test]
    fn extract_frontmatter_returns_none_without_closing() {
        assert!(extract_frontmatter("---\nid: test\nno closing").is_none());
    }

    #[test]
    fn extract_frontmatter_handles_leading_whitespace() {
        let content = "  \n---\nid: test\n---\n# Body";
        let result = extract_frontmatter(content);
        assert!(result.is_some());
    }

    #[test]
    fn extract_frontmatter_empty() {
        let content = "---\n---\n# Body";
        let (yaml, body) = extract_frontmatter(content).unwrap();
        assert!(yaml.is_empty());
        assert!(body.contains("# Body"));
    }

    #[test]
    fn extract_title_finds_h1() {
        assert_eq!(extract_title("# My Title\n\nBody."), "My Title");
    }

    #[test]
    fn extract_title_skips_non_h1_lines() {
        assert_eq!(
            extract_title("Some preamble\n## Not H1\n# Actual Title"),
            "Actual Title"
        );
    }

    #[test]
    fn extract_title_returns_empty_when_no_h1() {
        assert_eq!(extract_title("No heading here.\n## Only H2"), "");
    }

    #[test]
    fn extract_title_trims_whitespace() {
        assert_eq!(extract_title("#   Spaced Title  "), "Spaced Title");
    }

    #[test]
    fn load_company_data_from_acme() {
        let dir = crate::testenv::examples_root().join("acme");
        let data = load_company_data(&dir).expect("loading ACME");
        assert_eq!(data.manifest.company_id.as_str(), "acme-corp");
        assert!(data.manifest.pillars.len() >= 10);
        assert!(!data.entities.is_empty());

        // Primary entity (matching manifest.company_id) must be first
        assert_eq!(
            data.entities[0].id.0, "entity/acme-corp",
            "primary entity must be first after prioritization"
        );
        assert!(!data.people.team.is_empty());
        assert!(!data.products.is_empty());
        assert!(!data.metrics.is_empty());
        assert!(!data.governance.decisions.is_empty());
        assert!(!data.governance.okrs.is_empty());
        assert!(data.governance.board.is_some());
        assert!(!data.equity.stock_classes.is_empty());
        assert!(!data.equity.stakeholders.is_empty());
        assert!(!data.financials.models.is_empty());
        assert!(!data.integrations.is_empty());
        assert!(data.brand.foundation.is_some());
        assert!(data.brand.colors.is_some());
        assert!(data.brand.typography.is_some());
        assert!(data.market.sizing.is_some());
        assert!(data.market.gtm_strategy.is_some());
    }

    #[test]
    fn load_company_data_fails_on_missing_dir() {
        let result = load_company_data(std::path::Path::new("/nonexistent/path"));
        assert!(result.is_err());
        let msg = format!("{:#}", result.unwrap_err());
        assert!(
            msg.contains("directory not found"),
            "error should mention missing directory, got: {msg}"
        );
    }

    #[test]
    fn load_company_data_fails_on_missing_manifest() {
        let tmp = tempfile::TempDir::new().unwrap();
        let dir = tmp.path().join(".corpospec");
        std::fs::create_dir_all(&dir).unwrap();
        // No manifest.yaml
        let result = load_company_data(&dir);
        assert!(result.is_err());
        let msg = format!("{:#}", result.unwrap_err());
        assert!(
            msg.contains("manifest.yaml not found"),
            "error should mention missing manifest, got: {msg}"
        );
    }

    #[test]
    fn load_company_data_skips_unparseable_yaml_in_collections() {
        let tmp = tempfile::TempDir::new().unwrap();
        let dir = tmp.path().join(".corpospec");
        std::fs::create_dir_all(dir.join("entity")).unwrap();
        std::fs::create_dir_all(dir.join("people/team")).unwrap();
        std::fs::create_dir_all(dir.join("metrics/definitions")).unwrap();
        std::fs::create_dir_all(dir.join("governance/decisions")).unwrap();
        std::fs::create_dir_all(dir.join("legal/contracts")).unwrap();
        std::fs::create_dir_all(dir.join("integrations/sources")).unwrap();

        // Valid manifest
        std::fs::write(
            dir.join("manifest.yaml"),
            "corpospec_version: \"0.1.0\"\ncompany_id: test\ncreated: \"2026-01-01\"\nschema_version: \"0.1.0\"\npillars: []\n",
        )
        .unwrap();

        // Invalid entity (missing required fields)
        std::fs::write(dir.join("entity/bad.yaml"), "not: valid\n").unwrap();
        // Invalid metric
        std::fs::write(dir.join("metrics/definitions/bad.yaml"), "garbage: true\n").unwrap();
        // Invalid legal
        std::fs::write(dir.join("legal/contracts/bad.yaml"), "garbage: true\n").unwrap();
        // Invalid BDR (bad frontmatter)
        std::fs::write(
            dir.join("governance/decisions/0001-bad.md"),
            "---\nnot_valid: true\n---\n# Bad BDR\n",
        )
        .unwrap();

        // Despite bad files in collections, load_company_data should succeed
        // because the resilient loader skips unparseable files.
        let data = load_company_data(&dir).expect("should succeed despite bad YAML files");
        assert_eq!(data.manifest.company_id.as_str(), "test");
        // All collections should be empty (bad files skipped)
        assert!(data.entities.is_empty());
        assert!(data.metrics.is_empty());
        assert!(data.legal.contracts.is_empty());
        assert!(data.governance.decisions.is_empty());
    }

    #[test]
    fn period_to_date_range_quarter() {
        let (start, end) = period_to_date_range("2026-Q1").unwrap();
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2026, 3, 31).unwrap());
    }

    #[test]
    fn period_to_date_range_quarter_q4() {
        let (start, end) = period_to_date_range("2026-Q4").unwrap();
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 10, 1).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    }

    #[test]
    fn period_to_date_range_month() {
        let (start, end) = period_to_date_range("2026-03").unwrap();
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2026, 3, 31).unwrap());
    }

    #[test]
    fn period_to_date_range_february_leap_year() {
        let (start, end) = period_to_date_range("2024-02").unwrap();
        assert_eq!(start, NaiveDate::from_ymd_opt(2024, 2, 1).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2024, 2, 29).unwrap());
    }

    #[test]
    fn period_to_date_range_year() {
        let (start, end) = period_to_date_range("2026").unwrap();
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    }

    #[test]
    fn period_to_date_range_invalid() {
        assert!(period_to_date_range("invalid").is_err());
        assert!(period_to_date_range("2026-Q5").is_err());
        assert!(period_to_date_range("2026-Q0").is_err());
        assert!(period_to_date_range("2026-13").is_err());
    }

    #[test]
    fn company_data_serializes_to_json() {
        let data = load_company_data(&crate::testenv::company_dir()).unwrap();
        let json = serde_json::to_value(&data).expect("serializing to JSON");
        assert!(json.is_object());
        assert!(json.get("manifest").is_some());
        assert!(json.get("entities").is_some());
        assert!(json.get("generated_at").is_some());
    }

    #[test]
    fn bdr_records_have_bodies_and_decision_makers() {
        let data = load_company_data(&crate::testenv::company_dir()).unwrap();
        for bdr in &data.governance.decisions {
            assert!(
                !bdr.body.is_empty(),
                "BDR {:?} has empty body",
                bdr.frontmatter.id
            );
            assert!(
                !bdr.frontmatter.decision_makers.is_empty(),
                "BDR {:?} has no decision makers",
                bdr.frontmatter.id
            );
        }
    }
}
