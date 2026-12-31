use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};
use glob::glob;

use corpospec_types::aggregate::*;
use corpospec_types::governance::Bdr;
use corpospec_types::market;
use corpospec_types::{IsoDate, Period, PeriodType, financial::FinancialModel};
use corpospec_types::{
    entity, governance, integration, manifest, metrics,
    product::{self, FeatureMatrix, ProductFeature},
    subledger::BankTransaction,
};

use crate::error::{ReportError, ReportResult as Result};

mod collections;
use collections::Collections;
mod projection;
pub(crate) use projection::template_data;
mod metric_report;
pub(crate) use metric_report::metric_readings;
mod operating;
pub(crate) use operating::operating_records;

fn bail<T>(message: impl Into<String>) -> Result<T> {
    Err(ReportError::Message(message.into()))
}

fn collect_yaml(root: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let full = PathBuf::from(glob::Pattern::escape(&root.to_string_lossy())).join(pattern);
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

    let mut files = Collections::scan(corpospec_root)?;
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
    let privacy = load_privacy(&mut files)?;
    let operations = load_operations(&mut files)?;
    let knowledge = load_knowledge(&mut files)?;
    let sustainability = load_sustainability(&mut files)?;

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

/// Prefer the manifest match, then the conventional `entity/company`. The
/// latter sorts after subsidiary files such as `company-branch.yaml`.
/// The cover page and layout header use `entities.first()` as the primary entity.
fn prioritize_primary_entity(entities: &mut [entity::Entity], manifest: &manifest::Manifest) {
    let target = format!("entity/{}", manifest.company_id);
    if let Some(pos) = entities
        .iter()
        .position(|e| e.id.0 == target)
        .or_else(|| entities.iter().position(|e| e.id.0 == "entity/company"))
    {
        entities.swap(0, pos);
    }
}

fn load_equity(root: &Path) -> Result<EquityData> {
    let stock_classes = load_yaml_collection(root, "entity/equity/stock-classes/**/*.yaml")?;
    let stakeholders = load_yaml_collection(root, "entity/equity/stakeholders/**/*.yaml")?;

    Ok(EquityData {
        stock_classes,
        stakeholders,
        shareholders: load_yaml_collection(root, "entity/shareholders/**/*.yaml")?,
        share_registers: load_yaml_collection(root, "entity/equity/share-registers/**/*.yaml")?,
        transactions: load_yaml_collection(root, "entity/equity/transactions/**/*.yaml")?,
    })
}

// Keep duplicate keys and non-finite quantities out of numeric evidence.
// Bound both the file and YAML expansion before converting to typed fields.
fn load_evidence<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let value = load_bounded(path, &mut corpospec_validate::yaml::Budget::default())?;
    serde_json::from_value(value)
        .map_err(|_| ReportError::msg(format!("invalid report evidence at {}", path.display())))
}

fn load_bounded(
    path: &Path,
    budget: &mut corpospec_validate::yaml::Budget,
) -> Result<serde_json::Value> {
    use std::io::Read;
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let invalid = || {
        ReportError::msg(format!(
            "invalid or oversized report evidence at {}",
            path.display()
        ))
    };
    if !path.symlink_metadata()?.is_file() {
        return Err(invalid());
    }
    let mut bytes = vec![];
    std::fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid());
    }
    let value = budget.parse(&bytes).map_err(|_| invalid())?;
    if !value.is_object() {
        return Err(invalid());
    }
    Ok(value)
}

fn load_financials(root: &Path) -> Result<FinancialsData> {
    // Glob drops a leading "./" from matches. Use the same absolute prefix
    // for discovery and ID checks without resolving directory symlinks.
    let base = std::path::absolute(root)?;
    let mut models = Vec::new();

    // Load model, actuals, and forecasts — all conform to financial-model schema
    for pattern in &[
        "financials/model.yaml",
        "financials/actuals/**/*.yaml",
        "financials/forecasts/**/*.yaml",
    ] {
        for path in collect_yaml(&base, pattern)? {
            let model: FinancialModel = load_evidence(&path)?;
            // The source determines whether the statement is an actual or forecast.
            let expected = path
                .strip_prefix(&base)
                .map_err(|_| ReportError::msg("unexpected financial path"))?
                .with_extension("");
            if expected.to_str().map(|p| p.replace('\\', "/")).as_deref() != Some(&model.id.0) {
                return bail(format!(
                    "financial statement ID does not match {}",
                    path.display()
                ));
            }
            bounds(&model.period)?;
            models.push(model);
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
    let team = load_yaml_collection(root, "people/team/**/*.yaml")?;
    let roles = load_yaml_collection(root, "people/roles/**/*.yaml")?;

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
    let base = std::path::absolute(root)?;
    for path in collect_yaml(&base, "product/**/*.yaml")? {
        let relative = path
            .strip_prefix(&base)
            .map_err(|_| ReportError::msg("unexpected product path"))?
            .to_string_lossy()
            .replace('\\', "/");
        if !corpospec_types::root_for_path(&relative).is_some_and(|r| r.slug == "product") {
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
    load_yaml_collection(root, "product/features/**/*.yaml")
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
    for path in collect_yaml(root, "market/campaigns/**/*.yaml")? {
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
    for path in collect_yaml(root, "market/icp/**/*.yaml")? {
        if let Ok(val) = load_yaml::<market::Icp>(&path) {
            icps.push(val);
        }
    }

    // Competitors
    let mut competitors = Vec::new();
    for path in collect_yaml(root, "market/competitors/**/*.yaml")? {
        if let Ok(val) = load_yaml::<market::Competitor>(&path) {
            competitors.push(val);
        }
    }

    // Monetizations
    let mut monetizations = Vec::new();
    for path in collect_yaml(root, "market/monetization/**/*.yaml")? {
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
    load_yaml_collection(root, "metrics/definitions/**/*.yaml")
}

fn load_governance(root: &Path) -> Result<GovernanceData> {
    let decisions = load_bdrs(root)?;
    let okrs = load_yaml_collection(root, "governance/strategy/okrs/**/*.yaml")?;

    let board = collect_yaml(root, "governance/board/members.yaml")?
        .first()
        .and_then(|p| load_yaml(p).ok());

    let resolutions = load_yaml_collection(root, "governance/resolutions/**/*.yaml")?;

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
    let files = collect_yaml(root, "governance/decisions/**/*.md")?;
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

        let title = frontmatter
            .title
            .clone()
            .unwrap_or_else(|| extract_title(body));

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
    let contracts = load_yaml_collection(root, "legal/contracts/**/*.yaml")?;
    let controls = load_yaml_collection(root, "legal/controls/*.yaml")?;
    let policies = load_yaml_collection(root, "legal/policies/**/*.yaml")?;
    let action_items = load_yaml_collection(root, "legal/action-items/**/*.yaml")?;

    Ok(LegalData {
        contracts,
        controls,
        policies,
        action_items,
    })
}

fn load_integrations(root: &Path) -> Result<Vec<integration::Integration>> {
    let mut sources = load_yaml_collection(root, "integrations/sources/**/*.yaml")?;
    let destinations = load_yaml_collection(root, "integrations/destinations/*.yaml")?;
    sources.extend(destinations);
    Ok(sources)
}

fn load_privacy(files: &mut Collections) -> Result<PrivacyData> {
    Ok(PrivacyData {
        processing_records: files.registered("gdpr-processing-record")?,
        dpias: files.registered("gdpr-dpia")?,
        subject_requests: files.registered("gdpr-subject-request")?,
        consents: files.registered("consent-record")?,
        dpas: files.registered("dpa")?,
        subprocessors: files.registered("subprocessor")?,
        retention_schedules: files.registered("retention-schedule")?,
    })
}

fn load_operations(files: &mut Collections) -> Result<OperationsData> {
    Ok(OperationsData {
        services: files.registered("service-catalog-entry")?,
        slas: files.registered("service-level-agreement")?,
        sops: files.registered("sop")?,
        runbooks: files.registered("runbook")?,
        processes: files.registered("process-map")?,
        incidents: files.registered("incident")?,
        change_requests: files.registered("change-request")?,
        releases: files.registered("release-record")?,
        api_endpoints: files.registered("api-endpoint")?,
        feature_flags: files.registered("feature-flag")?,
    })
}

fn load_knowledge(files: &mut Collections) -> Result<KnowledgeData> {
    Ok(KnowledgeData {
        artefacts: files.registered("knowledge-artefact")?,
        meetings: files.registered("meeting-record")?,
    })
}

fn load_sustainability(files: &mut Collections) -> Result<SustainabilityData> {
    Ok(SustainabilityData {
        emissions_inventories: files.registered("emissions-inventory")?,
        disclosures: files.registered("sustainability-disclosure")?,
        supply_chain_due_diligence: files.registered("supply-chain-due-diligence")?,
    })
}

/// Parse a period spec into a date range (inclusive start, inclusive end).
///
/// Supported formats:
/// - `YYYY-QN` — quarter (e.g. `2026-Q1` → 2026-01-01..2026-03-31)
/// - `YYYY-MM` — month (e.g. `2026-03` → 2026-03-01..2026-03-31)
/// - `YYYY` — full year (e.g. `2026` → 2026-01-01..2026-12-31)
pub fn period_to_date_range(spec: &str) -> Result<(NaiveDate, NaiveDate)> {
    let invalid = || {
        ReportError::msg(format!(
            "invalid period '{spec}', expected YYYY-QN, YYYY-MM or YYYY"
        ))
    };
    let Some((year, suffix)) = spec.split_at_checked(4) else {
        return Err(invalid());
    };
    if !year.bytes().all(|b| b.is_ascii_digit()) || year == "0000" {
        return Err(invalid());
    }
    let year = year.parse().map_err(|_| invalid())?;
    let (first, last) = match *suffix.as_bytes() {
        [] => (1, 12),
        [b'-', b'Q', q @ b'1'..=b'4'] => {
            let end = u32::from(q - b'0') * 3;
            (end - 2, end)
        }
        [b'-', b'0'..=b'1', b'0'..=b'9'] => {
            let month = suffix[1..].parse().map_err(|_| invalid())?;
            (month, month)
        }
        _ => return Err(invalid()),
    };
    let start = NaiveDate::from_ymd_opt(year, first, 1).ok_or_else(invalid)?;
    let next = if last == 12 {
        (year + 1, 1)
    } else {
        (year, last + 1)
    };
    let end = NaiveDate::from_ymd_opt(next.0, next.1, 1)
        .and_then(|d| d.pred_opt())
        .ok_or_else(invalid)?;
    Ok((start, end))
}

pub(crate) fn date(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| d.year() > 0 && d.to_string() == raw)
        .ok_or_else(|| ReportError::msg("invalid report date, expected YYYY-MM-DD"))
}

fn bounds(period: &Period) -> Result<(NaiveDate, NaiveDate)> {
    let start = date(&period.start.0)?;
    let end = period.end.as_ref().map(|day| date(&day.0)).transpose()?;
    match (&period.period_type, end) {
        (PeriodType::Duration, Some(end)) if end >= start => Ok((start, end)),
        (PeriodType::Instant, end) if end.is_none_or(|d| d == start) => Ok((start, start)),
        _ => bail("invalid reporting interval"),
    }
}

/// Optional company-local snapshot convention, separate from the metric schema.
/// Only expose a numeric value and the date through which it was observed.
#[derive(serde::Serialize)]
pub struct Reading {
    #[serde(skip_serializing)]
    pub metric: String,
    #[serde(skip_serializing)]
    pub date: String,
    pub as_of: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restated_on: Option<String>,
    pub value: f64,
}

/// Decode either one dated observation or a month with a shared recording
/// date and repeated metric/value entries. Explicit nulls mean unavailable.
/// A month is a reporting bucket, never an inferred month-end observation.
pub fn observations(source: &serde_json::Value) -> Result<Vec<Reading>> {
    snapshot_rows(source, &mut Vec::new())
}

/// Retain the identity of explicit nulls for duplicate checks across
/// aliases and files, without counting them as observed values.
pub fn snapshot_rows(
    source: &serde_json::Value,
    missing: &mut Vec<(String, String)>,
) -> Result<Vec<Reading>> {
    Ok(snapshot_rows_with_units(source, missing)?
        .into_iter()
        .map(|(reading, _)| reading)
        .collect())
}

// Keep a batch unit attached to its own non-null value. A unit can be
// company-specific free text, so never serialize it on a raw Reading.
pub(crate) fn snapshot_rows_with_units<'a>(
    source: &'a serde_json::Value,
    missing: &mut Vec<(String, String)>,
) -> Result<Vec<(Reading, Option<&'a str>)>> {
    let bad = || ReportError::msg("Expected a dated metric observation or a monthly batch.");
    let restated_on = match (&source["restated_on"], &source["restated_reason"]) {
        (serde_json::Value::Null, serde_json::Value::Null) => None,
        (serde_json::Value::String(day), serde_json::Value::String(reason))
            if source.get("values").is_some()
                && !reason.trim().is_empty()
                && date(day)? >= date(source["recorded_at"].as_str().ok_or_else(bad)?)? =>
        {
            Some(day.clone())
        }
        _ => return bail("expected a batch correction date and reason at or after recording"),
    };
    let mut readings = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    let mut add = |row: &'a serde_json::Value, start: &str, end: &str, batch: bool| -> Result<()> {
        let metric = row["metric"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(bad)?;
        if !names.insert(metric.to_owned()) {
            return bail("duplicate metric in the same snapshot");
        }
        let value = row.get("value").ok_or_else(bad)?;
        if batch && value.is_null() {
            missing.push((metric.to_owned(), end.to_owned()));
            return Ok(());
        }
        let value = value.as_f64().filter(|v| v.is_finite()).ok_or_else(bad)?;
        let unit = if batch { row["unit"].as_str() } else { None };
        readings.push((
            Reading {
                metric: metric.to_owned(),
                date: start.to_owned(),
                as_of: end.to_owned(),
                restated_on: restated_on.clone(),
                value,
            },
            unit,
        ));
        Ok(())
    };
    if let Some(rows) = source.get("values") {
        if ["metric", "value", "date", "as_of"]
            .iter()
            .any(|k| source.get(*k).is_some())
        {
            return bail("ambiguous individual and batch metric fields");
        }
        let period = source["period"]
            .as_str()
            .filter(|s| s.len() == 7 && !s.contains('Q'))
            .ok_or_else(bad)?;
        let (lo, hi) = period_to_date_range(period).map_err(|_| bad())?;
        let stamp = source["recorded_at"].as_str().ok_or_else(bad)?;
        if !(lo..=hi).contains(&date(stamp)?) {
            return bail("recording date outside metric month");
        }
        for row in rows.as_array().ok_or_else(bad)? {
            if !row.is_object()
                || [
                    "as_of",
                    "date",
                    "period",
                    "recorded_at",
                    "values",
                    "restated_on",
                    "restated_reason",
                ]
                .iter()
                .any(|k| row.get(*k).is_some())
            {
                return Err(bad());
            }
            add(row, stamp, stamp, true)?;
        }
    } else {
        if ["period", "recorded_at", "restated_on", "restated_reason"]
            .iter()
            .any(|k| source.get(*k).is_some())
        {
            return bail("ambiguous individual and batch metric fields");
        }
        let start = source["date"].as_str().ok_or_else(bad)?;
        let end = match source.get("as_of") {
            None | Some(serde_json::Value::Null) => start,
            Some(v) => v.as_str().ok_or_else(bad)?,
        };
        if date(end)? < date(start)? {
            return bail("reversed metric observation dates");
        }
        add(source, start, end, false)?;
    }
    Ok(readings)
}

/// Counts from recorded bank rows only. Never infer turnover or a closing
/// balance from potentially incomplete statements, or expose counterparties.
#[derive(serde::Serialize)]
pub(crate) struct Postings {
    first: NaiveDate,
    last: NaiveDate,
    count: usize,
    matched: usize,
}

pub(crate) fn postings(
    root: &Path,
    data: &CompanyData,
    period: Option<&str>,
) -> Result<std::collections::BTreeMap<String, Postings>> {
    let mut result = std::collections::BTreeMap::new();
    let Some(registry) = &data.financials.bank_accounts else {
        return Ok(result);
    };
    if registry.id.0 != "financials/bank-accounts"
        || !data
            .entities
            .first()
            .is_some_and(|e| e.id == registry.entity)
    {
        return Ok(result);
    }
    let window = period.map(period_to_date_range).transpose()?;
    let base = std::path::absolute(root)?;
    for path in collect_yaml(&base, "financials/subledger/bank-transactions/**/*.yaml")? {
        let row: BankTransaction = load_evidence(&path)?;
        let day = date(&row.value_date.0)?;
        if window.is_some_and(|(lo, hi)| !(lo..=hi).contains(&day)) {
            continue;
        }
        if row.bank_account != registry.id
            || !registry.accounts.iter().any(|a| a.currency == row.currency)
        {
            continue;
        }
        let stem = path
            .strip_prefix(&base)
            .map_err(|_| ReportError::msg("unexpected bank transaction path"))?
            .with_extension("");
        if stem.to_str().map(|p| p.replace('\\', "/")).as_deref() != Some(&row.id.0)
            || !row.amount.is_finite()
        {
            return bail(format!("invalid bank transaction in {}", path.display()));
        }
        let summary = result.entry(row.currency.0.clone()).or_insert(Postings {
            first: day,
            last: day,
            count: 0,
            matched: 0,
        });
        summary.first = summary.first.min(day);
        summary.last = summary.last.max(day);
        summary.count += 1;
        summary.matched += usize::from(row.is_reconciled());
    }
    Ok(result)
}

fn retain_if<T>(items: &mut Vec<T>, test: impl Fn(&T) -> Result<bool>) -> Result<()> {
    let mut result = Ok(());
    items.retain(|item| match test(item) {
        Ok(include) => include,
        Err(error) => {
            result = Err(error);
            false
        }
    });
    result
}

/// Include only complete financial periods. Objectives describe overlapping
/// work and keep their original dates. Static registers remain current state.
pub fn filter_by_period(mut data: CompanyData, period_spec: &str) -> Result<CompanyData> {
    let (start, end) = period_to_date_range(period_spec)?;
    let within = |day: &IsoDate| Ok((start..=end).contains(&date(&day.0)?));
    retain_if(&mut data.financials.models, |model| {
        let (from, to) = bounds(&model.period)?;
        Ok(start <= from && to <= end)
    })?;
    retain_if(&mut data.governance.okrs, |okr| {
        let (from, to) = bounds(&okr.period)?;
        Ok(from <= end && start <= to)
    })?;
    retain_if(&mut data.governance.decisions, |d| {
        within(&d.frontmatter.date)
    })?;
    retain_if(&mut data.governance.resolutions, |r| within(&r.date))?;
    retain_if(&mut data.knowledge.meetings, |m| within(&m.held_on))?;
    retain_if(&mut data.operations.incidents, |i| within(&i.detected_at))?;
    retain_if(&mut data.operations.change_requests, |r| {
        within(&r.created_at)
    })?;
    retain_if(&mut data.operations.releases, |r| within(&r.released_at))?;
    let complete = |from: &IsoDate, to: &IsoDate| {
        let from = date(&from.0)?;
        let to = date(&to.0)?;
        if from > to {
            return bail("reversed sustainability period");
        }
        Ok(start <= from && to <= end)
    };
    let sustainability = &mut data.sustainability;
    retain_if(&mut sustainability.emissions_inventories, |r| {
        complete(&r.reporting_period_start, &r.reporting_period_end)
    })?;
    retain_if(&mut sustainability.disclosures, |r| {
        complete(&r.reporting_period_start, &r.reporting_period_end)
    })?;
    retain_if(&mut sustainability.supply_chain_due_diligence, |r| {
        complete(&r.reporting_period_start, &r.reporting_period_end)
    })?;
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
    fn month_excludes_cross_period_totals_but_retains_overlapping_objectives() {
        let data = load_company_data(&crate::testenv::examples_root().join("acme")).unwrap();
        let january = filter_by_period(data, "2026-01").unwrap();
        assert_eq!(january.financials.models.len(), 1);
        assert_eq!(
            january.financials.models[0].id.0,
            "financials/actuals/2026-01"
        );
        assert!(!january.governance.okrs.is_empty());
        assert!(
            january.governance.decisions.iter().all(|d| d
                .frontmatter
                .date
                .0
                .starts_with("2026-01-"))
        );
        assert!(
            january
                .knowledge
                .meetings
                .iter()
                .all(|m| m.held_on.0.starts_with("2026-01-"))
        );
    }

    #[test]
    fn statement_ids_are_independent_of_company_root_spelling() {
        let root = crate::testenv::examples_root().join("acme");
        let models = load_financials(&root).unwrap().models;
        assert!(
            models
                .iter()
                .any(|m| m.id.0 == "financials/actuals/2026-03")
        );
        // Cargo runs unit tests from the package directory. Preserve the
        // leading dot that the CLI adds for its default repository root.
        for path in [
            "./../../examples/acme",
            "../../examples/./acme",
            "../../examples/acme/.",
        ] {
            let data = load_company_data(Path::new(path)).unwrap();
            assert_eq!(data.financials.models, models, "{path}");
        }
        let tmp = tempfile::tempdir().unwrap();
        let company = tmp.path().join("Sample [EU]");
        std::fs::create_dir_all(company.join("financials")).unwrap();
        let file = "financials/model.yaml";
        std::fs::copy(root.join(file), company.join(file)).unwrap();
        assert_eq!(load_financials(&company).unwrap().models.len(), 1);
    }

    #[test]
    fn malformed_date_and_mislabelled_financials_are_not_evidence() {
        let mut data = load_company_data(&crate::testenv::examples_root().join("acme")).unwrap();
        data.financials.models[0].period.start.0 = "2026-02-31".into();
        assert!(filter_by_period(data, "2026-02").is_err());
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("financials/actuals");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(
            crate::testenv::examples_root().join("acme/financials/forecasts/2026-upside.yaml"),
            dir.join("2026-03.yaml"),
        )
        .unwrap();
        assert!(load_financials(tmp.path()).is_err());
        let source = std::fs::read_to_string(
            crate::testenv::examples_root().join("acme/financials/actuals/2026-03.yaml"),
        )
        .unwrap();
        for invalid in [
            source.replace("475000", ".nan"),
            format!("{source}\ncurrency: GBP"),
        ] {
            std::fs::write(dir.join("2026-03.yaml"), invalid).unwrap();
            assert!(load_financials(tmp.path()).is_err());
        }
        std::fs::write(dir.join("2026-03.yaml"), "not a model").unwrap();
        assert!(load_financials(tmp.path()).is_err());
    }

    #[test]
    fn single_readings_accept_an_explicitly_absent_end_and_reject_malformed_corrections() {
        let single = serde_json::json!({"metric":"metrics/definitions/count","value":1,"date":"2026-01-01","as_of":null});
        assert_eq!(observations(&single).unwrap()[0].as_of, "2026-01-01");
        let mut batch = serde_json::json!({"period":"2026-03","recorded_at":"2026-03-15","restated_on":"2026-03-14","restated_reason":"revision","values":[{"metric":"metrics/definitions/count","value":2}]});
        assert!(observations(&batch).is_err());
        batch["restated_on"] = serde_json::json!("2026-04-10");
        assert_eq!(
            observations(&batch).unwrap()[0].restated_on.as_deref(),
            Some("2026-04-10")
        );
        batch["restated_reason"] = serde_json::json!(" ");
        assert!(observations(&batch).is_err());
        batch["restated_on"] = serde_json::Value::Null;
        batch["restated_reason"] = serde_json::json!("revision");
        assert!(observations(&batch).is_err());
    }

    #[test]
    fn monthly_batches_preserve_zero_and_skip_unknowns() {
        let mut batch = serde_json::json!({"period":"2026-03","recorded_at":"2026-03-19","values":[
            {"metric":"metrics/definitions/sessions","value":0},
            {"metric":"metrics/definitions/churn","value":null}
        ]});
        let rows = observations(&batch).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].value, 0.);
        assert_eq!(rows[0].as_of, "2026-03-19");
        batch["recorded_at"] = serde_json::json!("2026-04-01");
        assert!(observations(&batch).is_err());
        batch["recorded_at"] = serde_json::json!("2026-03-01");
        batch["values"][1]["metric"] = batch["values"][0]["metric"].clone();
        assert!(observations(&batch).is_err());
        batch["values"][1]["metric"] = serde_json::json!("metrics/definitions/churn");
        batch["metric"] = serde_json::json!("ambiguous");
        assert!(observations(&batch).is_err());
    }

    #[test]
    fn metric_readings_require_dates_and_unambiguous_values() {
        let root = crate::testenv::examples_root().join("acme");
        let metrics = load_metrics(&root).unwrap();
        let readings = metric_readings(&root, &metrics, &[], Some("2026-03"))
            .unwrap()
            .snapshots;
        assert_eq!(readings.len(), 6);
        assert_eq!(readings["metrics/definitions/runway"].reading.value, 20.56);
        assert!(
            metric_readings(&root, &metrics, &[], Some("2025"))
                .unwrap()
                .snapshots
                .is_empty()
        );
        let tmp = tempfile::tempdir().unwrap();
        std::fs::copy(root.join("manifest.yaml"), tmp.path().join("manifest.yaml")).unwrap();
        let definition = "metrics/definitions/runway.yaml";
        std::fs::create_dir_all(tmp.path().join("metrics/definitions")).unwrap();
        std::fs::copy(root.join(definition), tmp.path().join(definition)).unwrap();
        let dir = tmp.path().join("metrics/snapshots");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name, day, value| {
            std::fs::write(dir.join(name), format!("metric: metrics/definitions/runway\ndate: 2026-03-01\nas_of: {day}\nvalue: {value}")).unwrap()
        };
        write("a.yaml", "2026-03-31", "3");
        write("z.yaml", "2026-03-30", "1");
        assert_eq!(
            metric_readings(tmp.path(), &metrics, &[], None)
                .unwrap()
                .snapshots["metrics/definitions/runway"]
                .reading
                .value,
            3.
        );
        for (day, value) in [
            ("2026-03-31", "2"),
            ("2026-02-28", "1"),
            ("2026-03-30", ".nan"),
        ] {
            write("z.yaml", day, value);
            assert!(metric_readings(tmp.path(), &metrics, &[], None).is_err());
        }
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
