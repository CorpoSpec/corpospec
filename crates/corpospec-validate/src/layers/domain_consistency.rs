//! Layer 4: Domain-specific consistency.
//!
//! Checks that span multiple fields within a single parsed value:
//! financial statement integrity (income statement → gross profit,
//! balance sheet → accounting equation, cash flow → net change),
//! cross-statement reconciliation (forecast monthly breakdown vs.
//! income statement / balance sheet), market sizing funnel
//! (TAM ≥ SAM ≥ SOM), OKR confidence ranges, referral tier ordering,
//! GTM/pricing consistency, and brand (palette/contrast/typography)
//! consistency.

use corpospec_types::brand::{WCAG_AA_MIN_RATIO, WCAG_AAA_MIN_RATIO};
use corpospec_types::expected_currency_for_jurisdiction;
use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Floating-point comparison tolerance for financial checks.
const TOLERANCE: f64 = 0.01;

/// Compile-once hex color regex. A constant pattern is guaranteed to
/// compile; the `expect` converts the theoretically-unreachable
/// `regex::Error` into a clear panic message if someone later breaks
/// the pattern during maintenance.
static HEX_COLOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#[0-9A-Fa-f]{3,8}$").expect("hex color regex is valid"));

/// Helper: extract an f64 from a JSON value at a given key, defaulting to 0.0 if absent or null.
fn f64_or_zero(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

/// Helper: extract an f64 from a JSON pointer path, defaulting to 0.0 if absent or null.
fn f64_at_pointer(value: &Value, pointer: &str) -> f64 {
    value
        .pointer(pointer)
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// Helper: check if two f64 values are equal within tolerance.
fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE
}

/// Layer 4: Domain-specific consistency checks.
///
/// Validates financial statement integrity, cross-statement consistency,
/// forecast internal consistency, and market sizing logic.
///
/// Returns (error_messages, warning_messages).
pub fn layer4_domain_consistency(parsed: &[(PathBuf, Value)]) -> (Vec<String>, Vec<String>) {
    layer4_for_root(parsed, Path::new(""))
}

pub(crate) fn layer4_for_root(
    parsed: &[(PathBuf, Value)],
    data_root: &Path,
) -> (Vec<String>, Vec<String>) {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    for (file, value) in parsed {
        let relative = file.to_string_lossy().to_string();

        // Financial model checks
        if let Some(income) = value.get("income_statement") {
            check_income_statement(income, &relative, &mut errors, &mut warnings);
        }
        if let Some(bs) = value.get("balance_sheet") {
            check_balance_sheet(bs, &relative, &mut errors);
        }

        if let Some(cf) = value.get("cash_flow") {
            check_cash_flow(cf, &relative, &mut errors);
        }

        // Cross-statement: monthly breakdown vs income statement / balance sheet
        if value.get("income_statement").is_some() {
            check_forecast_monthly_vs_statements(value, &relative, &mut errors);
            check_forecast_opex_classification(value, &relative, &mut errors);
        }

        // Financing items vs cash_flow.financing (independent of income_statement)
        if value.get("cash_flow").is_some() && value.pointer("/custom/financing").is_some() {
            check_forecast_financing_consistency(value, &relative, &mut errors);
        }

        // Market sizing checks
        if value.get("tam").is_some() && value.get("sam").is_some() && value.get("som").is_some() {
            check_market_sizing_funnel(value, &relative, &mut errors, &mut warnings);
        }

        // GTM / Monetization checks
        check_gtm_b2c_consistency(value, &relative, &mut errors, &mut warnings);

        // Referral tier ordering
        check_referral_tier_ordering(value, &relative, &mut errors);

        // OKR checks
        if let Some(objectives) = value.get("objectives").and_then(|v| v.as_array()) {
            check_okr_confidence(objectives, &relative, &mut warnings);
        }

        // Brand checks
        check_brand_consistency(value, &relative, &mut errors, &mut warnings);
    }

    check_currency_jurisdiction(parsed, &mut warnings);
    check_creator_business_completeness(parsed, data_root, &mut errors);
    check_creator_paid_placement_disclosure(parsed, &mut warnings);
    check_creator_lineage_invariant(parsed, &mut errors);
    check_creator_personal_data_guard(parsed, &mut errors);
    check_manifest_corpospec_version(parsed, &mut errors, &mut warnings);
    check_vendor_risk_assessment_coverage(parsed, &mut warnings);
    check_dpia_processing_record_lineage(parsed, &mut errors);

    (errors, warnings)
}

/// Layer 4 invariant: vendors handling personal data or operating in
/// high-risk categories should have at least one corresponding
/// `VendorRiskAssessment` referencing them via `vendor:`.
///
/// Categories that trigger the requirement: `ai_model`, `processor`,
/// `cloud_infrastructure`, `accountant`, `payroll`, `notary`, `lawyer`,
/// `recruiter`. These touch personal data, financial flows, or
/// regulated workflows — SOC 2 CC9.2 and GDPR Art. 28 expect a
/// documented assessment. Warning-only (rather than error) so tenants
/// can adopt the convention incrementally; sharpen to error once the
/// spec hits 1.0.
fn check_vendor_risk_assessment_coverage(parsed: &[(PathBuf, Value)], warnings: &mut Vec<String>) {
    const RISK_CATEGORIES: &[&str] = &[
        "ai_model",
        "processor",
        "cloud_infrastructure",
        "accountant",
        "payroll",
        "notary",
        "lawyer",
        "recruiter",
    ];

    // Build the set of vendor PathRefs that ARE referenced by at least
    // one risk-assessment file.
    let mut assessed: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (file, value) in parsed {
        let path = file.to_string_lossy();
        if !path.contains("/vendors/risk") {
            continue;
        }
        if let Some(v) = value.get("vendor").and_then(|x| x.as_str()) {
            assessed.insert(v.to_string());
        }
    }

    for (file, value) in parsed {
        let path = file.to_string_lossy();
        // Heuristic: file lives under `vendors/` (canonical) and has a
        // `category:` field (the Vendor type's discriminator). Avoid
        // matching the risk-assessment files themselves which also
        // sit under `vendors/`.
        if !path.contains("/vendors/") || path.contains("/vendors/risk") {
            continue;
        }
        let Some(category) = value.get("category").and_then(|c| c.as_str()) else {
            continue;
        };
        if !RISK_CATEGORIES.contains(&category) {
            continue;
        }
        let Some(id) = value.get("id").and_then(|i| i.as_str()) else {
            continue;
        };
        if !assessed.contains(id) {
            warnings.push(format!(
                "Layer 4: vendor `{}` (category=`{}`) has no `VendorRiskAssessment` referencing it. \
                 Add a `vendors/risk-assessments/<vendor>-<period>.yaml` under SOC 2 CC9.2 / GDPR Art. 28.",
                id, category,
            ));
        }
    }
}

/// Layer 4 invariant: every `GdprDpia.processing_record` must point at
/// a file that is itself a `GdprProcessingRecord` (under
/// `legal/gdpr/ropa/` or `privacy/processing-records/`). Layer 3
/// handles dangling-reference detection; this complement checks the
/// shape-level invariant: the referenced PathRef must actually
/// belong to a processing-record-shaped tree. Surfacing the lineage
/// explicitly helps catch DPIAs pointed at unrelated files.
///
/// GDPR Art. 35(7)(a) requires the DPIA to describe the processing
/// activity. The cross-link to the ROPA entry is how we encode that
/// description as Company-as-Code.
fn check_dpia_processing_record_lineage(parsed: &[(PathBuf, Value)], errors: &mut Vec<String>) {
    let mut valid_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (file, value) in parsed {
        let path = file.to_string_lossy();
        if !(path.contains("/legal/gdpr/ropa/") || path.contains("/privacy/processing-records/")) {
            continue;
        }
        if let Some(id) = value.get("id").and_then(|x| x.as_str()) {
            valid_ids.insert(id.to_string());
        }
    }

    for (file, value) in parsed {
        let path = file.to_string_lossy();
        if !(path.contains("/legal/gdpr/dpia/") || path.contains("/privacy/dpia/")) {
            continue;
        }
        let Some(rec) = value.get("processing_record").and_then(|v| v.as_str()) else {
            continue;
        };
        if !valid_ids.contains(rec) {
            errors.push(format!(
                "Layer 4: DPIA `{}` references `processing_record: {}` which does not match any \
                 known GdprProcessingRecord. Lineage from DPIA to its underlying ROPA entry is \
                 required by GDPR Art. 35(7)(a).",
                path, rec,
            ));
        }
    }
}

/// Layer 4 invariant: `Manifest.corpospec_version` must be compatible with
/// the validator's compiled-in [`CORPOSPEC_VERSION`].
///
/// Compatibility today is loose: tenants on the same or older
/// `MAJOR.MINOR` get a warning if behind, an error if ahead. Once the
/// spec hits 1.0 the policy will harden to "exact MAJOR or a documented
/// supported set". Tracked separately from the schema_validation layer
/// because mismatch is a tenant-level concern (manifest declaration),
/// not a per-file shape failure.
fn check_manifest_corpospec_version(
    parsed: &[(PathBuf, Value)],
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    use crate::schemas::CORPOSPEC_VERSION;

    let generator_version = CORPOSPEC_VERSION;

    for (file, value) in parsed {
        let path_str = file.to_string_lossy();
        // Manifest sits at the repo root as `manifest.yaml`. Avoid the
        // expensive scan by short-circuiting on file name.
        let basename = file
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if basename != "manifest.yaml" && basename != "manifest.yml" {
            continue;
        }

        let Some(declared) = value.get("corpospec_version").and_then(|v| v.as_str()) else {
            errors.push(format!(
                "Layer 4: {} declares no `corpospec_version` — manifest must pin the spec version it conforms to.",
                path_str,
            ));
            continue;
        };

        match compare_semver(declared, generator_version) {
            SemverCmp::Equal => { /* perfect match — nothing to report */ }
            SemverCmp::DeclaredBehindMinor => warnings.push(format!(
                "Layer 4: {} declares corpospec_version `{}` but the validator was built against `{}`. \
                 Run `corpospec-validate generate-schemas` and bump the manifest to stay current.",
                path_str, declared, generator_version,
            )),
            SemverCmp::DeclaredAhead => errors.push(format!(
                "Layer 4: {} declares corpospec_version `{}` which is newer than the validator's `{}`. \
                 Upgrade the validator before validating against this manifest.",
                path_str, declared, generator_version,
            )),
            SemverCmp::DeclaredBehindMajor => errors.push(format!(
                "Layer 4: {} declares corpospec_version `{}` from a MAJOR version older than the validator's `{}`. \
                 The schemas in that release are no longer supported.",
                path_str, declared, generator_version,
            )),
            SemverCmp::Unparseable => warnings.push(format!(
                "Layer 4: {} declares `corpospec_version: {}` which is not a valid semver triple.",
                path_str, declared,
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SemverCmp {
    Equal,
    /// Declared version is older but within the same MAJOR.
    DeclaredBehindMinor,
    /// Declared version is older AND a MAJOR version behind.
    DeclaredBehindMajor,
    /// Declared version is newer than the generator's.
    DeclaredAhead,
    /// One of the inputs did not parse as `MAJOR.MINOR.PATCH`.
    Unparseable,
}

/// Compare two `MAJOR.MINOR.PATCH` strings without pulling in the
/// `semver` crate — for the manifest-vs-validator case we only need
/// equality, MAJOR-diff and lexicographic-tuple comparison.
fn compare_semver(declared: &str, generator: &str) -> SemverCmp {
    let Some(d) = parse_triple(declared) else {
        return SemverCmp::Unparseable;
    };
    let Some(g) = parse_triple(generator) else {
        return SemverCmp::Unparseable;
    };
    if d == g {
        return SemverCmp::Equal;
    }
    if d > g {
        return SemverCmp::DeclaredAhead;
    }
    // d < g
    if d.0 < g.0 {
        SemverCmp::DeclaredBehindMajor
    } else {
        SemverCmp::DeclaredBehindMinor
    }
}

fn parse_triple(s: &str) -> Option<(u64, u64, u64)> {
    // Strip an optional leading `v`.
    let s = s.strip_prefix('v').unwrap_or(s);
    // Drop SemVer pre-release / build metadata before splitting on `.`
    // so `0.15.4-alpha.1` parses as `(0, 15, 4)`.
    let core = s.split(['-', '+']).next().unwrap_or(s);
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Layer 4 advisory: cross-check `Video.has_paid_product_placement`
/// against creator-authored `Sponsorship` records.
///
/// For each `creator/videos/*.yaml` carrying `has_paid_product_placement: true`,
/// require at least one `creator/sponsorships/*.yaml` to declare the
/// video's PathRef in `associated_videos`. The check warns rather than
/// errors because the platform-side disclosure flag and the
/// creator-authored deal record are eventually-consistent: the creator
/// may declare the video paid-placement before they have logged the
/// sponsorship deal record. The advisory keeps the founder in the loop
/// so the missing record gets filed.
///
/// Sponsorship records are creator-authored
/// and own the lineage between platform-disclosed paid placement and
/// the deal that produced it.
fn check_creator_paid_placement_disclosure(
    parsed: &[(PathBuf, Value)],
    warnings: &mut Vec<String>,
) {
    // Gather every video PathRef with the disclosure flag set.
    let mut flagged_videos: Vec<(String, &PathBuf)> = Vec::new();
    for (file, value) in parsed {
        let id = match value.get("id").and_then(|v| v.as_str()) {
            Some(id) if id.starts_with("creator/videos/") => id,
            _ => continue,
        };
        let flagged = value
            .get("has_paid_product_placement")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if flagged {
            flagged_videos.push((id.to_string(), file));
        }
    }
    if flagged_videos.is_empty() {
        return;
    }

    // Index every PathRef referenced from a sponsorship's `associated_videos`.
    let mut associated: HashSet<String> = HashSet::new();
    for (_, value) in parsed {
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if !id.starts_with("creator/sponsorships/") {
            continue;
        }
        if let Some(refs) = value.get("associated_videos").and_then(|v| v.as_array()) {
            for r in refs {
                if let Some(s) = r.as_str() {
                    associated.insert(s.to_string());
                }
            }
        }
    }

    for (video_id, file) in flagged_videos {
        if !associated.contains(&video_id) {
            warnings.push(format!(
                "Layer 4: {} declares has_paid_product_placement=true but no creator/sponsorships/*.yaml lists '{}' in its associated_videos. Log the sponsorship deal record so the disclosure has lineage.",
                file.to_string_lossy(),
                video_id,
            ));
        }
    }
}

/// Layer 4 hard error: every record carrying the
/// `thirty_day_aggregate_with_lineage` retention tier MUST declare a
/// non-empty `provenance.lineage.derived_from` PathRef list.
///
/// The aggregate record stays past the
/// 30-day atomic-retention boundary only because it carries explicit
/// derivation lineage to the atomic records it summarises. An aggregate
/// without lineage is a retention-tier violation: there is no way to
/// audit the data that produced the aggregate, breaking the deletion
/// contract owed to the platform user.
fn check_creator_lineage_invariant(parsed: &[(PathBuf, Value)], errors: &mut Vec<String>) {
    for (file, value) in parsed {
        let Some(provenance) = value.get("provenance") else {
            continue;
        };
        let tier = provenance.get("retention_tier").and_then(|v| v.as_str());
        if tier != Some("thirty_day_aggregate_with_lineage") {
            continue;
        }
        let derived_from = provenance
            .pointer("/lineage/derived_from")
            .and_then(|v| v.as_array());
        let has_lineage = match derived_from {
            Some(arr) => !arr.is_empty(),
            None => false,
        };
        if !has_lineage {
            errors.push(format!(
                "Layer 4: {} declares retention_tier=thirty_day_aggregate_with_lineage but provenance.lineage.derived_from is empty or missing. Aggregate records past the 30-day atomic boundary require explicit derivation lineage.",
                file.to_string_lossy(),
            ));
        }
    }
}

/// Layer 4 hard error: `creator/audience-snapshots/*.yaml` records MUST
/// NOT carry `provenance.data_class == personal_data`.
///
/// The creator pillar explicitly excludes
/// Class 1 personal data. Audience snapshots are channel-aggregate
/// reports (views, watch time, geography breakdown buckets); per-viewer
/// identifiers are out of scope. A snapshot tagged as `personal_data`
/// is a misclassification that breaks the GDPR data-handling contract
/// the creator pillar makes with the founder.
fn check_creator_personal_data_guard(parsed: &[(PathBuf, Value)], errors: &mut Vec<String>) {
    for (file, value) in parsed {
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if !id.starts_with("creator/audience-snapshots/") {
            continue;
        }
        let data_class = value
            .pointer("/provenance/data_class")
            .and_then(|v| v.as_str());
        if data_class == Some("personal_data") {
            errors.push(format!(
                "Layer 4: {} declares provenance.data_class=personal_data but the creator pillar excludes personal data. Keep channel-level aggregates and remove per-viewer fields.",
                file.to_string_lossy(),
            ));
        }
    }
}

/// Check that each entity's `functional_currency` matches the canonical
/// currency for its ISO 3166-1 jurisdiction (DE/eurozone → EUR, US → USD,
/// GB → GBP, CH → CHF). Cross-check that any document-level `currency`
/// declaration (financial-model, market-sizing, etc.) matches the primary
/// entity's `functional_currency`. Emits non-fatal warnings.
fn check_currency_jurisdiction(parsed: &[(PathBuf, Value)], warnings: &mut Vec<String>) {
    let mut primary_entity_currency: Option<&str> = None;
    let mut currencies = std::collections::HashMap::new();

    for (file, value) in parsed {
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let is_entity = id.starts_with("entity/")
            && !id.starts_with("entity/equity/")
            && !id.starts_with("entity/jurisdiction");
        if !is_entity {
            continue;
        }

        let Some(jurisdiction) = value.get("jurisdiction").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(currency) = value.get("functional_currency").and_then(|v| v.as_str()) else {
            continue;
        };

        currencies.insert(id, currency);
        // The canonical company file may use a slug ID (e.g. entity/sample-corp).
        // Prefer it to a subsidiary encountered earlier in directory order.
        if file.ends_with("entity/company.yaml")
            || id == "entity/company"
            || primary_entity_currency.is_none()
        {
            primary_entity_currency = Some(currency);
        }

        if let Some(expected) = expected_currency_for_jurisdiction(jurisdiction)
            && expected != currency
        {
            warnings.push(format!(
                    "Layer 4: {} functional_currency '{}' does not match jurisdiction '{}' (expected '{}'). Override only if this is a deliberate multi-currency choice.",
                    file.to_string_lossy(),
                    currency,
                    jurisdiction,
                    expected
                ));
        }
    }

    let Some(entity_currency) = primary_entity_currency else {
        return;
    };

    for (file, value) in parsed {
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if id.starts_with("entity/") {
            continue;
        }
        let Some(doc_currency) = value.get("currency").and_then(|v| v.as_str()) else {
            continue;
        };
        // Payroll and tax documents can explicitly reference a subsidiary.
        let entity_currency = value
            .get("entity")
            .and_then(Value::as_str)
            .and_then(|id| currencies.get(id))
            .copied()
            .unwrap_or(entity_currency);
        if doc_currency != entity_currency {
            warnings.push(format!(
                "Layer 4: {} currency '{}' differs from entity functional_currency '{}'. Document a rationale in the file if this is intentional (e.g. foreign-currency subsidiary).",
                file.to_string_lossy(),
                doc_currency,
                entity_currency
            ));
        }
    }
}

/// A registered, entity-owned publication outlet can represent a creator
/// before monetisation, or without a video channel. Keep the legacy channel
/// and revenue-stream route for existing creator repositories.
fn check_creator_business_completeness(
    parsed: &[(PathBuf, Value)],
    data_root: &Path,
    errors: &mut Vec<String>,
) {
    let mut creator_entity_files = Vec::new();
    let mut outlet_owners = HashSet::new();
    let mut channel_count = 0_usize;
    let mut revenue_stream_count = 0_usize;

    for (file, value) in parsed {
        let id = value.get("id").and_then(Value::as_str).unwrap_or("");
        let relative = file
            .strip_prefix(data_root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let slug = crate::schemas::schema_for_path(&relative);

        if (slug == Some("entity")
            || (relative.starts_with("entity/")
                && id.starts_with("entity/")
                && !id.starts_with("entity/equity/")
                && !id.starts_with("entity/jurisdiction")))
            && value["business_type"] == "creator_business"
        {
            let key = relative
                .strip_suffix(".yaml")
                .unwrap_or(&relative)
                .to_owned();
            creator_entity_files.push((file, id, key));
        }

        // File registration is essential. Local extension documents can
        // otherwise impersonate these roots with a matching id or suffix.
        match slug {
            Some("publication-outlet") if relative.strip_suffix(".yaml") == Some(id) => {
                if let Some(owner) = value["entity"].as_str() {
                    outlet_owners.insert(owner);
                }
            }
            Some("channel") if id.starts_with("creator/channels/") => channel_count += 1,
            Some("revenue-stream") if id.starts_with("creator/revenue-streams/") => {
                revenue_stream_count += 1
            }
            _ => {}
        }
    }

    // An outlet is local to its operator. File references may use either
    // the declared entity ID or the registered entity file path.
    let creator_entity_files: Vec<_> = creator_entity_files
        .into_iter()
        .filter_map(|(file, id, key)| {
            (!outlet_owners.contains(id) && !outlet_owners.contains(key.as_str())).then_some(file)
        })
        .collect();

    if channel_count == 0 {
        for file in &creator_entity_files {
            errors.push(format!(
                "Layer 4: {} declares business_type=creator_business but the tenant has no creator/channels/*.yaml records. Alternatively declare an owned creator/outlets/ record.",
                file.to_string_lossy()
            ));
        }
    }

    if revenue_stream_count == 0 {
        for file in &creator_entity_files {
            errors.push(format!(
                "Layer 4: {} declares business_type=creator_business but the tenant has no creator/revenue-streams/*.yaml records. An owned creator/outlets/ record also supports pre-revenue publication.",
                file.to_string_lossy()
            ));
        }
    }
}

/// Check 1: Income statement internal consistency.
///
/// - gross_profit = revenue - cost_of_revenue
/// - operating_income = gross_profit - sum(operating_expenses) when opex present
/// - net_income = operating_income when both are present (pre-revenue companies
///   with no other income/expense items should have net_income == operating_income)
fn check_income_statement(
    income: &Value,
    file: &str,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    let revenue = f64_or_zero(income, "revenue");
    let cost = f64_or_zero(income, "cost_of_revenue");
    let gross = f64_or_zero(income, "gross_profit");

    // Check 1a: gross_profit = revenue - cost_of_revenue
    let expected_gross = revenue - cost;
    if !approx_eq(gross, expected_gross) {
        errors.push(format!(
            "Layer 4: {} gross_profit ({}) != revenue ({}) - cost_of_revenue ({}). Expected {}.",
            file, gross, revenue, cost, expected_gross
        ));
    }

    // Check 1b: operating_income = gross_profit - sum(operating_expenses)
    if let Some(opex) = income.get("operating_expenses") {
        let rd = f64_or_zero(opex, "research_and_development");
        let sm = f64_or_zero(opex, "sales_and_marketing");
        let ga = f64_or_zero(opex, "general_and_administrative");
        let total_opex = rd + sm + ga;

        if let Some(oi_val) = income.get("operating_income").and_then(|v| v.as_f64()) {
            let expected_oi = expected_gross - total_opex;
            if !approx_eq(oi_val, expected_oi) {
                errors.push(format!(
                    "Layer 4: {} operating_income ({}) != gross_profit ({}) - operating_expenses (R&D {} + S&M {} + G&A {} = {}). Expected {}.",
                    file,
                    oi_val,
                    expected_gross,
                    rd,
                    sm,
                    ga,
                    total_opex,
                    expected_oi
                ));
            }
        }
    }

    // Check 1c: net_income = operating_income (when no other income/expense items)
    if let (Some(ni_val), Some(oi_val)) = (
        income.get("net_income").and_then(|v| v.as_f64()),
        income.get("operating_income").and_then(|v| v.as_f64()),
    ) && !approx_eq(ni_val, oi_val)
    {
        // This is a warning rather than error because companies may have
        // interest income, taxes, or other non-operating items.
        warnings.push(format!(
                "Layer 4: {} net_income ({}) != operating_income ({}). If no non-operating items exist, these should match.",
                file,
                ni_val,
                oi_val
            ));
    }
}

/// Check 2: Balance sheet accounting equation.
///
/// total_assets = total_liabilities + total_equity
fn check_balance_sheet(bs: &Value, file: &str, errors: &mut Vec<String>) {
    let total_assets = f64_at_pointer(bs, "/assets/total_assets");
    let total_liabilities = f64_at_pointer(bs, "/liabilities/total_liabilities");
    let total_equity = f64_at_pointer(bs, "/equity/total_equity");

    if let Err(reason) =
        corpospec_ontology::check_balance_sheet(total_assets, total_liabilities, total_equity)
    {
        errors.push(format!(
            "Layer 4: {file} {reason} total_assets ({total_assets}), total_liabilities ({total_liabilities}), total_equity ({total_equity})."
        ));
    }
}

/// Check 3: Cash flow statement internal consistency.
///
/// net_change = operating + investing + financing
fn check_cash_flow(cf: &Value, file: &str, errors: &mut Vec<String>) {
    let operating = f64_or_zero(cf, "operating");
    let investing = f64_or_zero(cf, "investing");
    let financing = f64_or_zero(cf, "financing");

    if let Some(net_change) = cf.get("net_change").and_then(|v| v.as_f64()) {
        let expected = operating + investing + financing;
        if !approx_eq(net_change, expected) {
            errors.push(format!(
                "Layer 4: {} cash_flow.net_change ({}) != operating ({}) + investing ({}) + financing ({}). Expected {}.",
                file,
                net_change,
                operating,
                investing,
                financing,
                expected
            ));
        }
    }
}

/// Check 4: Forecast monthly breakdown vs. income statement totals.
///
/// When custom.monthly_breakdown exists:
/// - Sum of monthly expense totals must match total operating expenses in income statement.
/// - Last month ending_cash must match balance_sheet.cash_and_equivalents.
/// - Monthly cash flow (starting_cash + inflows - expenses = ending_cash) must be internally consistent.
fn check_forecast_monthly_vs_statements(value: &Value, file: &str, errors: &mut Vec<String>) {
    let months = match value
        .pointer("/custom/monthly_breakdown")
        .and_then(|v| v.as_array())
    {
        Some(m) if !m.is_empty() => m,
        _ => return,
    };

    // 4a: Sum of monthly expense totals must match income statement total opex
    if let Some(opex) = value.pointer("/income_statement/operating_expenses") {
        let rd = f64_or_zero(opex, "research_and_development");
        let sm = f64_or_zero(opex, "sales_and_marketing");
        let ga = f64_or_zero(opex, "general_and_administrative");
        let statement_total_opex = rd + sm + ga;

        let monthly_total_expenses: f64 = months
            .iter()
            .filter_map(|m| m.pointer("/expenses/total").and_then(|v| v.as_f64()))
            .sum();

        if monthly_total_expenses > 0.0 && !approx_eq(monthly_total_expenses, statement_total_opex)
        {
            errors.push(format!(
                "Layer 4: {} monthly_breakdown expense totals sum ({}) != income_statement operating_expenses (R&D {} + S&M {} + G&A {} = {}).",
                file,
                monthly_total_expenses,
                rd,
                sm,
                ga,
                statement_total_opex
            ));
        }
    }

    // 4b: Last month ending_cash must match balance_sheet.cash_and_equivalents
    if let Some(last_month) = months.last()
        && let Some(ending_cash) = last_month.get("ending_cash").and_then(|v| v.as_f64())
        && let Some(bs_cash) = value
            .pointer("/balance_sheet/assets/cash_and_equivalents")
            .and_then(|v| v.as_f64())
        && !approx_eq(ending_cash, bs_cash)
    {
        errors.push(format!(
                        "Layer 4: {} last month ending_cash ({}) != balance_sheet.cash_and_equivalents ({}). These must match.",
                        file,
                        ending_cash,
                        bs_cash
                    ));
    }

    // 4c: Each month: ending_cash = starting_cash + sum(cash_inflows) - expenses.total - cost_of_revenue
    for (i, month) in months.iter().enumerate() {
        let month_label = month
            .get("month")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let starting = match month.get("starting_cash").and_then(|v| v.as_f64()) {
            Some(v) => v,
            None => continue,
        };
        let expenses = month
            .pointer("/expenses/total")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let ending = match month.get("ending_cash").and_then(|v| v.as_f64()) {
            Some(v) => v,
            None => continue,
        };

        // Sum all cash_inflow values (can be null or a map of named inflows)
        let inflows: f64 = match month.get("cash_inflow") {
            Some(Value::Object(map)) => map.values().filter_map(|v| v.as_f64()).sum(),
            _ => 0.0,
        };

        // Sum all cost_of_revenue values (separate from operating expenses)
        let cogs: f64 = match month.get("cost_of_revenue") {
            Some(Value::Object(map)) => map.values().filter_map(|v| v.as_f64()).sum(),
            _ => 0.0,
        };

        let expected_ending = starting + inflows - expenses - cogs;
        if !approx_eq(ending, expected_ending) {
            errors.push(format!(
                "Layer 4: {} month {} (index {}) ending_cash ({}) != starting_cash ({}) + inflows ({}) - expenses ({}) - cogs ({}). Expected {}.",
                file,
                month_label,
                i,
                ending,
                starting,
                inflows,
                expenses,
                cogs,
                expected_ending
            ));
        }
    }

    // 4d: Monthly cash continuity — each month's starting_cash must equal previous month's ending_cash
    for i in 1..months.len() {
        let prev_ending = months[i - 1].get("ending_cash").and_then(|v| v.as_f64());
        let curr_starting = months[i].get("starting_cash").and_then(|v| v.as_f64());

        if let (Some(prev), Some(curr)) = (prev_ending, curr_starting)
            && !approx_eq(prev, curr)
        {
            let month_label = months[i]
                .get("month")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            errors.push(format!(
                    "Layer 4: {} month {} starting_cash ({}) != previous month ending_cash ({}). Cash must be continuous.",
                    file,
                    month_label,
                    curr,
                    prev
                ));
        }
    }
}

/// Check 5: Forecast opex classification totals vs. income statement.
///
/// When custom.opex_classification exists, each category's stated total must match
/// the corresponding income statement line item.
fn check_forecast_opex_classification(value: &Value, file: &str, errors: &mut Vec<String>) {
    let classification = match value.pointer("/custom/opex_classification") {
        Some(c) => c,
        None => return,
    };

    let checks: &[(&str, &str)] = &[
        (
            "research_and_development",
            "/income_statement/operating_expenses/research_and_development",
        ),
        (
            "general_and_administrative",
            "/income_statement/operating_expenses/general_and_administrative",
        ),
        (
            "sales_and_marketing",
            "/income_statement/operating_expenses/sales_and_marketing",
        ),
    ];

    for (category, income_pointer) in checks {
        let classified_total = classification
            .pointer(&format!("/{}/total", category))
            .and_then(|v| v.as_f64());
        let statement_value = value.pointer(income_pointer).and_then(|v| v.as_f64());

        if let (Some(ct), Some(sv)) = (classified_total, statement_value)
            && !approx_eq(ct, sv)
        {
            errors.push(format!(
                    "Layer 4: {} opex_classification.{}.total ({}) != income_statement.operating_expenses.{} ({}). These must match.",
                    file,
                    category,
                    ct,
                    category,
                    sv
                ));
        }
    }
}

/// Check 6: Forecast financing consistency.
///
/// When custom.financing and cash_flow.financing both exist, the sum of financing
/// items in the custom section must match cash_flow.financing.
fn check_forecast_financing_consistency(value: &Value, file: &str, errors: &mut Vec<String>) {
    let financing = match value.pointer("/custom/financing") {
        Some(f) => f,
        None => return,
    };

    let cf_financing = match value
        .pointer("/cash_flow/financing")
        .and_then(|v| v.as_f64())
    {
        Some(v) => v,
        None => return,
    };

    // Sum known financing items
    let founder_equity = financing
        .get("founder_equity_contribution")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let pre_seed = financing
        .pointer("/pre_seed_safe/amount")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let seed = financing
        .pointer("/seed/amount")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let total_financing = founder_equity + pre_seed + seed;
    if total_financing > 0.0 && !approx_eq(total_financing, cf_financing) {
        errors.push(format!(
            "Layer 4: {} custom.financing items sum ({}) != cash_flow.financing ({}). Founder equity: {}, pre-seed: {}, seed: {}.",
            file,
            total_financing,
            cf_financing,
            founder_equity,
            pre_seed,
            seed
        ));
    }
}

/// Check 7: TAM >= SAM >= SOM, including the outer pair when SAM is unknown.
/// Legacy numeric values are comparable only with other legacy numbers.
fn check_market_sizing_funnel(
    value: &Value,
    file: &str,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    use super::commerce::decimal;
    use corpospec_types::market::MarketUnit;
    use serde::Deserialize;

    fn measure(v: &Value) -> Option<(&Value, Option<MarketUnit>)> {
        if v.is_number() {
            return Some((v, None));
        }
        let amount = v.get("amount").filter(|a| a.is_number())?;
        let unit = MarketUnit::deserialize(v.get("unit")?).ok()?;
        Some((amount, Some(unit)))
    }

    let segments = [
        ("TAM", measure(&value["tam"]["value"])),
        ("SAM", measure(&value["sam"]["value"])),
        ("SOM", measure(&value["som"]["value"])),
    ];
    for (name, segment) in &segments {
        if let Some((amount, unit)) = segment {
            if amount.as_f64().is_some_and(|v| v < 0.0) {
                errors.push(format!(
                    "Layer 4: {file} {name} amount must be nonnegative."
                ));
            }
            match unit {
                Some(MarketUnit::Currency { code })
                    if value["currency"]
                        .as_str()
                        .is_some_and(|currency| currency != code) =>
                {
                    warnings.push(format!(
                        "Layer 4: {file} {name} uses a different currency from the model. No currency conversion was applied."
                    ));
                }
                Some(MarketUnit::Other { label }) if label.trim().is_empty() => {
                    errors.push(format!(
                        "Layer 4: {file} {name} requires a nonblank unit label."
                    ));
                }
                _ => {}
            }
        }
    }
    for (inner, outer) in [(1, 0), (2, 1), (2, 0)] {
        let ((small, Some((a, unit_a))), (large, Some((b, unit_b)))) =
            (&segments[inner], &segments[outer])
        else {
            continue;
        };
        if unit_a != unit_b {
            warnings.push(format!("Layer 4: {file} {small} and {large} use different units. Their amounts could not be compared."));
            continue;
        }
        // Preserve exact integer ordering above 2^53. The schema also permits
        // very large or very small floating-point estimates outside this scale.
        let exceeds = match (decimal(a, 1_000_000_000), decimal(b, 1_000_000_000)) {
            (Some(x), Some(y)) => x > y,
            _ => a.as_f64() > b.as_f64(),
        };
        if exceeds {
            errors.push(format!(
                "Layer 4: {file} {small} ({a}) > {large} ({b}). {small} must be a subset of {large}."
            ));
        }
    }
}

/// Check 8: OKR key result confidence range [0, 1].
fn check_okr_confidence(objectives: &[Value], file: &str, warnings: &mut Vec<String>) {
    for obj in objectives {
        if let Some(krs) = obj.get("key_results").and_then(|v| v.as_array()) {
            for kr in krs {
                if let Some(conf) = kr.get("confidence").and_then(|v| v.as_f64())
                    && !(0.0..=1.0).contains(&conf)
                {
                    warnings.push(format!(
                        "Layer 4: {} OKR key_result confidence ({}) out of range [0, 1].",
                        file, conf
                    ));
                }
            }
        }
    }
}

/// Check 9: GTM B2C consistency checks.
///
/// 1. K-factor target must be > 0 if present.
/// 2. Warn if both pricing and monetization are set on the same GTM strategy.
fn check_gtm_b2c_consistency(
    value: &Value,
    file: &str,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    // K-factor > 0
    if let Some(k) = value
        .pointer("/viral_mechanics/k_factor_target")
        .and_then(|v| v.as_f64())
        && k <= 0.0
    {
        errors.push(format!(
            "Layer 4: {} viral_mechanics.k_factor_target ({}) must be > 0.",
            file, k
        ));
    }

    // Warn if both pricing and monetization are set
    if value.get("pricing").is_some() && value.get("monetization").is_some() {
        warnings.push(format!(
            "Layer 4: {} has both 'pricing' and 'monetization'. Consider using only monetization for clarity.",
            file
        ));
    }
}

/// Check 10: Referral tier ordering — thresholds must be strictly increasing.
fn check_referral_tier_ordering(value: &Value, file: &str, errors: &mut Vec<String>) {
    let tiers = value
        .pointer("/referral_program/tiers")
        .and_then(|v| v.as_array());
    if let Some(tiers) = tiers {
        let mut prev: Option<i64> = None;
        for tier in tiers {
            if let Some(threshold) = tier.get("threshold").and_then(|v| v.as_i64()) {
                if let Some(p) = prev
                    && threshold <= p
                {
                    errors.push(format!(
                            "Layer 4: {} referral_program.tiers threshold {} is not strictly greater than previous {}.",
                            file, threshold, p
                        ));
                }
                prev = Some(threshold);
            }
        }
    }
}

/// Check 11: Brand consistency checks.
///
/// 1. Hex color format validation
/// 2. Contrast ratio vs WCAG claims
/// 3. Palette reference check (semantic tokens should use palette colors)
/// 4. Typography completeness (display requires body)
fn check_brand_consistency(
    value: &Value,
    file: &str,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    // 9a: Validate hex color format in brand color palettes
    for palette_key in &[
        "primary_palette",
        "secondary_palette",
        "neutral_palette",
        "semantic_palette",
    ] {
        if let Some(palette) = value.get(*palette_key).and_then(|v| v.as_array()) {
            for color in palette {
                if let Some(hex) = color.get("hex").and_then(|v| v.as_str())
                    && !HEX_COLOR_RE.is_match(hex)
                {
                    errors.push(format!(
                        "Layer 4: {} {}.hex '{}' is not a valid hex color.",
                        file, palette_key, hex
                    ));
                }
            }
        }
    }

    // 9b: Contrast ratio validation — derive minimum from declared standard
    if let Some(accessibility) = value.get("accessibility") {
        let standard = accessibility
            .get("standard")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let min_ratio = match standard {
            "wcag21-aaa" | "wcag30" => WCAG_AAA_MIN_RATIO,
            _ => WCAG_AA_MIN_RATIO, // wcag21-aa and default
        };

        if let Some(pairs) = accessibility.get("pairs").and_then(|v| v.as_array()) {
            for pair in pairs {
                let ratio = pair
                    .get("contrast_ratio")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);

                if ratio < min_ratio {
                    // A pair may intentionally fail WCAG for a documented
                    // reason (e.g. brand colour retained for non-text
                    // decorative use). `documented_exception`
                    // downgrades the error to a silent pass; Layer 7
                    // surfaces it separately if desired.
                    if pair
                        .get("documented_exception")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .is_some()
                    {
                        continue;
                    }

                    let fg = pair
                        .get("foreground")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?");
                    let bg = pair
                        .get("background")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?");
                    errors.push(format!(
                        "Layer 4: {} contrast pair {}/{} ratio {} < {} required by {}.",
                        file, fg, bg, ratio, min_ratio, standard
                    ));
                }
            }
        }
    }

    // 9c: Semantic token hex values should appear in palettes (warning)
    if let Some(semantic) = value.get("semantic_tokens") {
        let mut palette_hexes: HashSet<String> = HashSet::new();
        for palette_key in &[
            "primary_palette",
            "secondary_palette",
            "neutral_palette",
            "semantic_palette",
        ] {
            if let Some(palette) = value.get(*palette_key).and_then(|v| v.as_array()) {
                for color in palette {
                    if let Some(hex) = color.get("hex").and_then(|v| v.as_str()) {
                        palette_hexes.insert(hex.to_uppercase());
                    }
                }
            }
        }

        if !palette_hexes.is_empty() {
            for token_key in &["success", "warning", "error", "info"] {
                if let Some(token) = semantic.get(*token_key)
                    && let Some(hex) = token.get("default_hex").and_then(|v| v.as_str())
                    && !palette_hexes.contains(&hex.to_uppercase())
                {
                    warnings.push(format!(
                                "Layer 4: {} semantic_tokens.{}.default_hex '{}' not found in any palette. May be a derived color.",
                                file,
                                token_key,
                                hex
                            ));
                }
            }
        }
    }

    // 9d: Typography completeness — display role requires body role
    if let Some(families) = value.get("families").and_then(|v| v.as_array()) {
        let family_has_role = |family: &Value, role: &str| -> bool {
            family
                .get("roles")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().any(|r| r.as_str() == Some(role)))
                .unwrap_or(false)
        };

        let has_display = families.iter().any(|f| family_has_role(f, "display"));
        let has_body = families.iter().any(|f| family_has_role(f, "body"));

        if has_display && !has_body {
            errors.push(format!(
                "Layer 4: {} has a display typeface but no body typeface. Both are required.",
                file
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_company_file_wins_over_subsidiary_regardless_of_order() {
        let doc = |path: &str, body: &str| {
            (
                PathBuf::from(path),
                serde_yaml::from_str::<Value>(body).unwrap(),
            )
        };
        let mut docs = vec![
            doc(
                "entity/sample-eu.yaml",
                "id: entity/sample-eu\njurisdiction: DE\nfunctional_currency: EUR",
            ),
            doc(
                "entity/company.yaml",
                "id: entity/sample-corp\njurisdiction: US\nfunctional_currency: USD",
            ),
            doc(
                "payroll.yaml",
                "id: payroll\nentity: entity/sample-eu\ncurrency: EUR",
            ),
            doc(
                "bad-payroll.yaml",
                "id: bad-payroll\nentity: entity/sample-eu\ncurrency: USD",
            ),
            doc("pricing.yaml", "id: pricing\ncurrency: USD"),
            doc("foreign.yaml", "id: foreign\ncurrency: EUR"),
        ];
        for _ in 0..2 {
            let mut warnings = Vec::new();
            check_currency_jurisdiction(&docs, &mut warnings);
            assert_eq!(warnings.len(), 2);
            assert!(warnings.iter().any(|w| w.contains("foreign.yaml")));
            assert!(warnings.iter().any(|w| w.contains("bad-payroll.yaml")));
            docs.reverse();
        }
    }

    // ---- Income Statement ----

    #[test]
    fn layer4_passes_correct_financials() {
        let file = PathBuf::from("financials/actuals/2026-q1.yaml");
        let yaml = r#"
income_statement:
  revenue: 100000
  cost_of_revenue: 40000
  gross_profit: 60000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_fails_incorrect_gross_profit() {
        let file = PathBuf::from("financials/actuals/2026-q1.yaml");
        let yaml = r#"
income_statement:
  revenue: 100000
  cost_of_revenue: 40000
  gross_profit: 50000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn layer4_fails_incorrect_operating_income() {
        // This is the exact bug we found: G&A was 11279 instead of 6279.
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
  operating_expenses:
    research_and_development: 3300
    sales_and_marketing: 0
    general_and_administrative: 11279
  operating_income: -14579
  net_income: -14579
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // operating_income check passes here (0 - 3300 - 0 - 11279 = -14579, which matches)
        // The real bug was G&A being wrong vs. the itemized breakdown.
        // That's caught by check_forecast_opex_classification.
        assert!(errors.is_empty());
    }

    #[test]
    fn layer4_fails_operating_income_mismatch() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
  operating_expenses:
    research_and_development: 3300
    sales_and_marketing: 0
    general_and_administrative: 6279
  operating_income: -14579
  net_income: -14579
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // gross_profit(0) - opex(9579) = -9579, but stated -14579 => FAIL
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer4_passes_correct_operating_income() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
  operating_expenses:
    research_and_development: 3300
    sales_and_marketing: 0
    general_and_administrative: 6279
  operating_income: -9579
  net_income: -9579
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    // ---- Balance Sheet ----

    #[test]
    fn layer4_uses_the_model_balance_tolerance_before_adding_operands() {
        for (assets, liabilities, equity, valid) in [
            (45_314.01, 0.0, 45_314.0, true),
            (75_385.99, 75_387.0, -1.0, true),
            (0.1 + 0.2, 0.1, 0.2, true),
            (100.010000001, 50.0, 50.0, false),
            (100_000_000.01, 100_000_000.0, -1e-9, false),
            (1e20, 1e20, 0.0, false),
        ] {
            let sheet = serde_json::json!({
                "assets": {"total_assets": assets},
                "liabilities": {"total_liabilities": liabilities},
                "equity": {"total_equity": equity}
            });
            let mut errors = Vec::new();
            check_balance_sheet(&sheet, "financials/model.yaml", &mut errors);
            assert_eq!(errors.is_empty(), valid, "{sheet}: {errors:?}");
        }
    }

    #[test]
    fn layer4_passes_correct_balance_sheet() {
        let file = PathBuf::from("financials/actuals/2026-q1.yaml");
        let yaml = r#"
income_statement:
  revenue: 100000
  cost_of_revenue: 40000
  gross_profit: 60000
balance_sheet:
  assets:
    total_assets: 500000
  liabilities:
    total_liabilities: 200000
  equity:
    total_equity: 300000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_fails_incorrect_balance_sheet() {
        let file = PathBuf::from("financials/actuals/2026-q1.yaml");
        let yaml = r#"
income_statement:
  revenue: 100000
  cost_of_revenue: 40000
  gross_profit: 60000
balance_sheet:
  assets:
    total_assets: 999999
  liabilities:
    total_liabilities: 200000
  equity:
    total_equity: 300000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(!errors.is_empty());
        let mut standalone = parsed;
        standalone[0]
            .1
            .as_object_mut()
            .unwrap()
            .remove("income_statement");
        let (errors, _) = layer4_domain_consistency(&standalone);
        assert!(!errors.is_empty(), "standalone balance sheet must balance");
    }

    // ---- Cash Flow ----

    #[test]
    fn layer4_passes_correct_cash_flow() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
cash_flow:
  operating: -9579
  investing: 0
  financing: 660000
  net_change: 650421
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
    }

    #[test]
    fn layer4_fails_incorrect_cash_flow_net_change() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
cash_flow:
  operating: -9579
  investing: 0
  financing: 660000
  net_change: 645421
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert_eq!(errors.len(), 1);
    }

    // ---- Monthly Breakdown vs. Statements ----

    #[test]
    fn layer4_passes_consistent_monthly_breakdown() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
  operating_expenses:
    research_and_development: 3300
    sales_and_marketing: 0
    general_and_administrative: 6279
  operating_income: -9579
  net_income: -9579
balance_sheet:
  assets:
    cash_and_equivalents: 650421
    total_assets: 650421
  liabilities:
    total_liabilities: 0
  equity:
    total_equity: 650421
cash_flow:
  operating: -9579
  investing: 0
  financing: 660000
  net_change: 650421
custom:
  monthly_breakdown:
    - month: "2026-04"
      expenses:
        total: 4043
      cash_inflow:
        founder_equity: 10000
      starting_cash: 0
      ending_cash: 5957
    - month: "2026-05"
      expenses:
        total: 4018
      cash_inflow:
        pre_seed_safe: 650000
      starting_cash: 5957
      ending_cash: 651939
    - month: "2026-06"
      expenses:
        total: 1518
      starting_cash: 651939
      ending_cash: 650421
  opex_classification:
    research_and_development:
      total: 3300
    general_and_administrative:
      total: 6279
    sales_and_marketing:
      total: 0
  financing:
    founder_equity_contribution: 10000
    pre_seed_safe:
      amount: 650000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(
            errors.is_empty(),
            "Expected 0 errors but got {}",
            errors.len()
        );
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_fails_monthly_expenses_vs_income_statement() {
        // Monthly totals sum to 9579 but income statement opex sums to 14579.
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
  operating_expenses:
    research_and_development: 3300
    sales_and_marketing: 0
    general_and_administrative: 11279
  operating_income: -14579
  net_income: -14579
custom:
  monthly_breakdown:
    - month: "2026-04"
      expenses:
        total: 4043
      starting_cash: 0
      ending_cash: 5957
    - month: "2026-05"
      expenses:
        total: 4018
      starting_cash: 5957
      ending_cash: 651939
    - month: "2026-06"
      expenses:
        total: 1518
      starting_cash: 651939
      ending_cash: 650421
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            !errors.is_empty(),
            "Should catch monthly total (9579) vs income statement opex (14579)"
        );
    }

    #[test]
    fn layer4_fails_last_month_ending_cash_vs_balance_sheet() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
balance_sheet:
  assets:
    cash_and_equivalents: 645421
    total_assets: 645421
  liabilities:
    total_liabilities: 0
  equity:
    total_equity: 645421
custom:
  monthly_breakdown:
    - month: "2026-06"
      expenses:
        total: 1518
      starting_cash: 651939
      ending_cash: 650421
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // ending_cash 650421 != balance_sheet cash 645421
        assert!(
            !errors.is_empty(),
            "Should catch ending cash vs balance sheet mismatch"
        );
    }

    #[test]
    fn layer4_fails_month_cash_arithmetic() {
        // starting_cash(0) + inflows(10000) - expenses(4043) = 5957, but ending says 9999.
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
custom:
  monthly_breakdown:
    - month: "2026-04"
      expenses:
        total: 4043
      cash_inflow:
        founder_equity: 10000
      starting_cash: 0
      ending_cash: 9999
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            !errors.is_empty(),
            "Should catch month cash arithmetic error"
        );
    }

    #[test]
    fn layer4_fails_monthly_cash_continuity() {
        // Month 2 starting_cash (1000) != Month 1 ending_cash (5957).
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
custom:
  monthly_breakdown:
    - month: "2026-04"
      expenses:
        total: 4043
      cash_inflow:
        founder_equity: 10000
      starting_cash: 0
      ending_cash: 5957
    - month: "2026-05"
      expenses:
        total: 4018
      cash_inflow:
        pre_seed_safe: 650000
      starting_cash: 1000
      ending_cash: 646982
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            !errors.is_empty(),
            "Should catch cash continuity break between months"
        );
    }

    // ---- Opex Classification ----

    #[test]
    fn layer4_fails_opex_classification_mismatch() {
        // classification says G&A is 6279 but income statement says 11279.
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
  operating_expenses:
    research_and_development: 3300
    sales_and_marketing: 0
    general_and_administrative: 11279
  operating_income: -14579
  net_income: -14579
custom:
  opex_classification:
    research_and_development:
      total: 3300
    general_and_administrative:
      total: 6279
    sales_and_marketing:
      total: 0
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            !errors.is_empty(),
            "Should catch opex classification G&A mismatch"
        );
    }

    // ---- Financing Consistency ----

    #[test]
    fn layer4_passes_consistent_financing() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
cash_flow:
  operating: -9579
  investing: 0
  financing: 660000
  net_change: 650421
custom:
  financing:
    founder_equity_contribution: 10000
    pre_seed_safe:
      amount: 650000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
    }

    #[test]
    fn layer4_fails_financing_mismatch() {
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
cash_flow:
  operating: -9579
  investing: 0
  financing: 660000
  net_change: 650421
custom:
  financing:
    founder_equity_contribution: 10000
    pre_seed_safe:
      amount: 500000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // 10000 + 500000 = 510000 != 660000
        assert!(
            !errors.is_empty(),
            "Should catch financing items sum vs cash_flow.financing"
        );
    }

    // ---- Market Sizing ----

    #[test]
    fn market_funnel_checks_known_amounts_in_matching_units() {
        use serde_json::json;
        let measure = |amount: Value, unit: Value| json!({"value":{"amount":amount,"unit":unit}});
        let usd = json!({"kind":"currency","code":"USD"});
        let mut model = json!({
            "currency":"USD",
            "tam":measure(json!(10), usd.clone()),
            "sam":measure(Value::Null, usd.clone()),
            "som":measure(json!(11), usd.clone())
        });
        let check = |model: &Value| {
            layer4_domain_consistency(&[(PathBuf::from("market/tam-sam-som.yaml"), model.clone())])
                .0
        };
        let errors = check(&model);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("SOM") && errors[0].contains("TAM"));
        model["tam"]["value"] = Value::Null;
        assert!(check(&model).is_empty());
        model["sam"] = measure(json!(0), usd);
        assert_eq!(check(&model).len(), 1);
        model["sam"]["value"]["unit"] = json!({"kind":"users"});
        assert!(check(&model).is_empty());
        model["som"]["value"]["unit"] = json!({"kind":"other","label":"households"});
        model["sam"]["value"]["unit"] = json!({"kind":"other","label":"depots"});
        assert!(check(&model).is_empty());
        model["som"]["value"]["unit"]["label"] = json!("depots");
        assert_eq!(check(&model).len(), 1);
    }

    #[test]
    fn market_funnel_keeps_integer_precision_above_the_f64_boundary() {
        let model = serde_json::json!({
            "tam":{"value":{"amount":9007199254740992_u64,"unit":{"kind":"users"}}},
            "sam":{"value":{"amount":9007199254740993_u64,"unit":{"kind":"users"}}},
            "som":{"value":null}
        });
        let mut errors = Vec::new();
        check_market_sizing_funnel(
            &model,
            "market/tam-sam-som.yaml",
            &mut errors,
            &mut Vec::new(),
        );
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn market_funnel_reports_noncomparable_currencies_without_inventing_fx() {
        let model = serde_json::json!({
            "currency":"USD",
            "tam":{"value":{"amount":8.5,"unit":{"kind":"currency","code":"USD"}}},
            "sam":{"value":{"amount":900,"unit":{"kind":"currency","code":"JPY"}}},
            "som":{"value":{"amount":8.51,"unit":{"kind":"currency","code":"USD"}}}
        });
        let (errors, warnings) =
            layer4_domain_consistency(&[(PathBuf::from("market/tam-sam-som.yaml"), model)]);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("SOM") && errors[0].contains("TAM"));
        assert!(warnings.iter().any(|w| w.contains("different currency")));
        assert!(warnings.iter().any(|w| w.contains("different units")));
    }

    #[test]
    fn layer4_passes_correct_market_funnel() {
        let file = PathBuf::from("market/tam-sam-som.yaml");
        let yaml = r#"
tam:
  value: 740000000000
sam:
  value: 9000000000
som:
  value: 5500000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
    }

    #[test]
    fn layer4_fails_sam_greater_than_tam() {
        let file = PathBuf::from("market/tam-sam-som.yaml");
        let yaml = r#"
tam:
  value: 1000000
sam:
  value: 9000000000
som:
  value: 5500000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(!errors.is_empty(), "SAM > TAM should fail");
    }

    #[test]
    fn layer4_fails_som_greater_than_sam() {
        let file = PathBuf::from("market/tam-sam-som.yaml");
        let yaml = r#"
tam:
  value: 740000000000
sam:
  value: 1000
som:
  value: 5500000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(!errors.is_empty(), "SOM > SAM should fail");
    }

    // ---- OKR Confidence ----

    #[test]
    fn layer4_warns_on_confidence_out_of_range() {
        let file = PathBuf::from("governance/strategy/okrs/2026-q1.yaml");
        let yaml = r#"
objectives:
  - title: Grow
    key_results:
      - confidence: 1.5
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(!warnings.is_empty());
    }

    #[test]
    fn layer4_passes_confidence_at_boundaries() {
        let file = PathBuf::from("governance/strategy/okrs/2026-q1.yaml");
        let yaml = r#"
objectives:
  - title: Grow
    key_results:
      - confidence: 0.0
      - confidence: 1.0
      - confidence: 0.5
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_warns_on_negative_confidence() {
        let file = PathBuf::from("governance/strategy/okrs/2026-q1.yaml");
        let yaml = r#"
objectives:
  - title: Grow
    key_results:
      - confidence: -0.1
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (_, warnings) = layer4_domain_consistency(&parsed);
        assert!(!warnings.is_empty());
    }

    // ---- Edge Cases ----

    #[test]
    fn layer4_handles_empty_parsed_list() {
        let (errors, warnings) = layer4_domain_consistency(&[]);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_handles_files_without_financial_data() {
        let file = PathBuf::from("people/team/member.yaml");
        let value: Value = serde_yaml::from_str("id: people/team/member\nname: Member").unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_handles_missing_optional_balance_sheet() {
        let file = PathBuf::from("financials/actuals/2026-q1.yaml");
        let yaml = r#"
income_statement:
  revenue: 50000
  cost_of_revenue: 20000
  gross_profit: 30000
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_handles_zero_values() {
        let file = PathBuf::from("financials/actuals/2026-q1.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer4_handles_null_cash_inflow() {
        // Month with cash_inflow: null (no inflows).
        let file = PathBuf::from("financials/forecasts/2026-q2.yaml");
        let yaml = r#"
income_statement:
  revenue: 0
  cost_of_revenue: 0
  gross_profit: 0
custom:
  monthly_breakdown:
    - month: "2026-06"
      expenses:
        total: 1518
      cash_inflow: null
      starting_cash: 651939
      ending_cash: 650421
"#;
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(errors.is_empty());
    }

    // ---- Creator-business completeness ----

    fn entity_yaml(business_type: Option<&str>) -> Value {
        let bt_field = business_type
            .map(|bt| format!("business_type: {bt}\n"))
            .unwrap_or_default();
        let yaml = format!("id: entity/company\n{bt_field}");
        serde_yaml::from_str(&yaml).unwrap()
    }

    fn channel_yaml(slug: &str) -> Value {
        let yaml = format!("id: creator/channels/{slug}\n");
        serde_yaml::from_str(&yaml).unwrap()
    }

    fn revenue_stream_yaml(slug: &str) -> Value {
        let yaml = format!("id: creator/revenue-streams/{slug}\n");
        serde_yaml::from_str(&yaml).unwrap()
    }

    #[test]
    fn publication_outlet_only_qualifies_its_owner_before_monetisation() {
        let mut parsed = vec![
            (
                PathBuf::from("entity/company.yaml"),
                named_entity_yaml("a", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/company-b.yaml"),
                named_entity_yaml("b", Some("creator_business")),
            ),
            (
                PathBuf::from("creator/outlets/radio.yaml"),
                serde_json::json!({
                    "id": "creator/outlets/radio", "entity": "entity/a", "name": "Nightly news", "medium": "radio"
                }),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().all(|e| e.contains("entity/company-b.yaml")));
        parsed[2].1["entity"] = "entity/company-b".into();
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().all(|e| e.contains("entity/company.yaml")));
        parsed[2].0 = PathBuf::from("extensions/radio.yaml");
        assert_eq!(layer4_domain_consistency(&parsed).0.len(), 4);
    }

    #[test]
    fn creator_support_requires_registered_paths_relative_to_the_data_root() {
        let root = Path::new("/tmp/company/records");
        let mut parsed = vec![
            (
                root.join("entity/company.yaml"),
                entity_yaml(Some("creator_business")),
            ),
            (
                root.join("local/creator/outlets/empty.yaml"),
                serde_json::json!({
                    "id": "creator/outlets/empty", "entity": "entity/company"
                }),
            ),
            (root.join("local/ch.yaml"), channel_yaml("ghost")),
            (root.join("local/rev.yaml"), revenue_stream_yaml("ghost")),
        ];
        assert_eq!(layer4_for_root(&parsed, root).0.len(), 2);
        parsed[1].0 = root.join("creator/outlets/empty.yaml");
        assert!(layer4_for_root(&parsed, root).0.is_empty());
    }

    #[test]
    fn layer4_creator_business_passes_with_channel_and_revenue_stream() {
        let parsed = vec![
            (
                PathBuf::from("entity/company.yaml"),
                entity_yaml(Some("creator_business")),
            ),
            (
                PathBuf::from("creator/channels/main.yaml"),
                channel_yaml("main"),
            ),
            (
                PathBuf::from("creator/revenue-streams/ads.yaml"),
                revenue_stream_yaml("ads"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "expected no creator-business errors, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_creator_business_fails_without_channel() {
        let parsed = vec![
            (
                PathBuf::from("entity/company.yaml"),
                entity_yaml(Some("creator_business")),
            ),
            (
                PathBuf::from("creator/revenue-streams/ads.yaml"),
                revenue_stream_yaml("ads"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors
                .iter()
                .any(|e| e.contains("no creator/channels/*.yaml records")),
            "expected channels-missing error, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_creator_business_fails_without_revenue_stream() {
        let parsed = vec![
            (
                PathBuf::from("entity/company.yaml"),
                entity_yaml(Some("creator_business")),
            ),
            (
                PathBuf::from("creator/channels/main.yaml"),
                channel_yaml("main"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors
                .iter()
                .any(|e| e.contains("no creator/revenue-streams/*.yaml records")),
            "expected revenue-streams-missing error, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_creator_business_fails_with_neither() {
        let parsed = vec![(
            PathBuf::from("entity/company.yaml"),
            entity_yaml(Some("creator_business")),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // Both errors emitted (one for channels, one for revenue streams).
        let channel_err = errors
            .iter()
            .any(|e| e.contains("no creator/channels/*.yaml records"));
        let revenue_err = errors
            .iter()
            .any(|e| e.contains("no creator/revenue-streams/*.yaml records"));
        assert!(
            channel_err && revenue_err,
            "expected both errors, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_non_creator_business_does_not_trigger_rule() {
        // b2b_software entity should never trigger the creator-business rule
        // even if no creator/channels or creator/revenue-streams exist.
        let parsed = vec![(
            PathBuf::from("entity/company.yaml"),
            entity_yaml(Some("b2b_software")),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "expected no creator-business errors, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_no_business_type_does_not_trigger_rule() {
        // Entity without a business_type declaration should not trigger.
        let parsed = vec![(PathBuf::from("entity/company.yaml"), entity_yaml(None))];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "expected no creator-business errors, got: {errors:?}"
        );
    }

    // ----- creator-business completeness — extended scenarios

    /// Builder for an `entity/<slug>` with an arbitrary business_type.
    /// Different from `entity_yaml()` above which always emits
    /// `id: entity/company`; some scenarios need multiple distinct
    /// entity files in the parsed list.
    fn named_entity_yaml(slug: &str, business_type: Option<&str>) -> Value {
        let bt_field = business_type
            .map(|bt| format!("business_type: {bt}\n"))
            .unwrap_or_default();
        let yaml = format!("id: entity/{slug}\n{bt_field}");
        serde_yaml::from_str(&yaml).unwrap()
    }

    #[test]
    fn layer4_creator_rule_fires_only_on_creator_entity_when_mixed_with_b2b() {
        // Tenant with a creator-business entity AND a b2b_software entity.
        // The rule fires only against the creator one — it points the
        // founder at the file that needs supporting data.
        let parsed = vec![
            (
                PathBuf::from("entity/creator.yaml"),
                named_entity_yaml("creator", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/saas.yaml"),
                named_entity_yaml("saas", Some("b2b_software")),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // Both errors emitted (channels + revenue-streams missing).
        let creator_errs: Vec<_> = errors
            .iter()
            .filter(|e| e.contains("creator_business"))
            .collect();
        assert!(
            !creator_errs.is_empty(),
            "expected creator-business errors, got: {errors:?}"
        );
        // Errors must reference the creator entity's path, not the B2B one.
        for err in &creator_errs {
            assert!(
                err.contains("entity/creator.yaml"),
                "creator-business error must point at the creator entity file, got: {err}"
            );
            assert!(
                !err.contains("entity/saas.yaml"),
                "creator-business error must not point at the b2b_software entity, got: {err}"
            );
        }
    }

    #[test]
    fn layer4_creator_rule_passes_when_creator_entity_has_supporting_data_alongside_b2b() {
        // Mixed-entity tenant with the creator entity properly backed by
        // a channel + revenue stream. The B2B entity is irrelevant.
        let parsed = vec![
            (
                PathBuf::from("entity/creator.yaml"),
                named_entity_yaml("creator", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/saas.yaml"),
                named_entity_yaml("saas", Some("b2b_software")),
            ),
            (
                PathBuf::from("creator/channels/main.yaml"),
                channel_yaml("main"),
            ),
            (
                PathBuf::from("creator/revenue-streams/ads.yaml"),
                revenue_stream_yaml("ads"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "expected no creator-business errors, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_multiple_creator_entities_share_a_single_channel_and_revenue_stream() {
        // Two creator-business entities under one tenant (rare but
        // permissible — e.g. a holding company that operates two
        // creator businesses through subsidiaries). A single channel
        // and a single revenue stream is enough for the rule to pass
        // — the rule operates on the global presence of the supporting
        // pillars, not per-entity attribution. This pins the current
        // shape; tightening to per-entity attribution in a future PR
        // would require a superseding BDR.
        let parsed = vec![
            (
                PathBuf::from("entity/creator-a.yaml"),
                named_entity_yaml("creator-a", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/creator-b.yaml"),
                named_entity_yaml("creator-b", Some("creator_business")),
            ),
            (
                PathBuf::from("creator/channels/shared.yaml"),
                channel_yaml("shared"),
            ),
            (
                PathBuf::from("creator/revenue-streams/shared.yaml"),
                revenue_stream_yaml("shared"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "expected no creator-business errors when supporting data exists, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_multiple_creator_entities_with_supporting_data_pass() {
        // Two creator-business entities, each with their own channel
        // and revenue stream. Same expectation as the shared case —
        // multiple entities × supporting data = no errors.
        let parsed = vec![
            (
                PathBuf::from("entity/creator-a.yaml"),
                named_entity_yaml("creator-a", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/creator-b.yaml"),
                named_entity_yaml("creator-b", Some("creator_business")),
            ),
            (
                PathBuf::from("creator/channels/yt.yaml"),
                channel_yaml("yt"),
            ),
            (
                PathBuf::from("creator/channels/twitch.yaml"),
                channel_yaml("twitch"),
            ),
            (
                PathBuf::from("creator/revenue-streams/yt-ads.yaml"),
                revenue_stream_yaml("yt-ads"),
            ),
            (
                PathBuf::from("creator/revenue-streams/twitch-subs.yaml"),
                revenue_stream_yaml("twitch-subs"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "expected no errors, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_multiple_creator_entities_each_get_an_error_when_no_supporting_data() {
        // Two creator-business entities, no channel, no revenue
        // stream. Each entity gets BOTH errors — the rule emits a
        // pointer per entity so the founder sees which file to fix.
        let parsed = vec![
            (
                PathBuf::from("entity/creator-a.yaml"),
                named_entity_yaml("creator-a", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/creator-b.yaml"),
                named_entity_yaml("creator-b", Some("creator_business")),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        let mut entity_a_count = 0;
        let mut entity_b_count = 0;
        for e in &errors {
            if e.contains("entity/creator-a.yaml") {
                entity_a_count += 1;
            }
            if e.contains("entity/creator-b.yaml") {
                entity_b_count += 1;
            }
        }
        // Two errors per entity (channels + revenue-streams) = 4 total.
        assert_eq!(entity_a_count, 2, "expected 2 errors for entity-a");
        assert_eq!(entity_b_count, 2, "expected 2 errors for entity-b");
        assert_eq!(errors.len(), 4);
    }

    #[test]
    fn layer4_rule_global_aggregation_documented_as_deferred_tightening() {
        // GLOBAL aggregation: the rule sees `channel_count == 1` and
        // `revenue_stream_count == 1` regardless of which creator
        // entity owns them. A future tightening could attribute
        // channel.entity_id to a specific entity and require per-entity
        // supporting data; documenting that as a deferred-tightening
        // contract here so any change to the per-entity shape is a
        // surfaced behaviour change.
        //
        // Scenario: two creator-business entities, but only the FIRST
        // entity is referenced by the only channel. The current rule
        // passes both — it does not check `entity_id` linkage.
        let parsed = vec![
            (
                PathBuf::from("entity/creator-a.yaml"),
                named_entity_yaml("creator-a", Some("creator_business")),
            ),
            (
                PathBuf::from("entity/creator-b.yaml"),
                named_entity_yaml("creator-b", Some("creator_business")),
            ),
            (
                // Channel YAML carries an entity_id pointing at creator-a.
                // The current rule ignores entity_id; this test pins
                // that behaviour. Tightening would add an attribution
                // check that fires on creator-b.
                PathBuf::from("creator/channels/main.yaml"),
                serde_yaml::from_str("id: creator/channels/main\nentity_id: entity/creator-a\n")
                    .unwrap(),
            ),
            (
                PathBuf::from("creator/revenue-streams/ads.yaml"),
                revenue_stream_yaml("ads"),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "current rule is global, not per-entity — expected no errors, got: {errors:?}",
        );
    }

    #[test]
    fn layer4_creator_records_in_subdirectories_satisfy_the_rule() {
        // Registered channel and revenue collections permit nested files.
        // Existing records must still carry the corresponding ID prefix.
        let parsed = vec![
            (
                PathBuf::from("entity/company.yaml"),
                entity_yaml(Some("creator_business")),
            ),
            (
                // Filed under a non-standard subdirectory — the file
                // path uses a deeper hierarchy ("creator/channels/foo/main").
                PathBuf::from("creator/channels/foo/main.yaml"),
                serde_yaml::from_str("id: creator/channels/foo/main\n").unwrap(),
            ),
            (
                PathBuf::from("creator/revenue-streams/foo/ads.yaml"),
                serde_yaml::from_str("id: creator/revenue-streams/foo/ads\n").unwrap(),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "deeply-nested creator records must satisfy the rule via id prefix, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_records_with_misaligned_path_do_not_satisfy_the_rule() {
        // Negative case for the previous: a record filed under
        // `creator/channels/...` but whose `id` is not prefixed with
        // `creator/channels/` does not satisfy the rule. The check
        // requires both the registered path and the expected ID prefix.
        let parsed = vec![
            (
                PathBuf::from("entity/company.yaml"),
                entity_yaml(Some("creator_business")),
            ),
            (
                PathBuf::from("creator/channels/main.yaml"),
                serde_yaml::from_str("id: not_a_channel/main\n").unwrap(),
            ),
            (
                PathBuf::from("creator/revenue-streams/ads.yaml"),
                serde_yaml::from_str("id: not_a_revenue_stream/ads\n").unwrap(),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        // Both "channels missing" and "revenue-streams missing" errors fire.
        assert!(
            errors
                .iter()
                .any(|e| e.contains("no creator/channels/*.yaml records")),
            "expected channels-missing error, got: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("no creator/revenue-streams/*.yaml records")),
            "expected revenue-streams-missing error, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_creator_rule_skipped_for_equity_and_jurisdiction_entity_paths() {
        // The rule explicitly excludes `entity/equity/` and
        // `entity/jurisdiction` paths from its scan. A creator-business
        // declared on those legacy compatibility paths does not trigger.
        let parsed = vec![
            (
                PathBuf::from("entity/equity/founder-shares.yaml"),
                serde_yaml::from_str(
                    "id: entity/equity/founder-shares\nbusiness_type: creator_business\n",
                )
                .unwrap(),
            ),
            (
                PathBuf::from("entity/jurisdiction/de.yaml"),
                serde_yaml::from_str(
                    "id: entity/jurisdiction/de\nbusiness_type: creator_business\n",
                )
                .unwrap(),
            ),
        ];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("creator_business")),
            "equity / jurisdiction paths must not trigger the rule, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_creator_rule_message_is_actionable() {
        // The error message has to explain WHAT to do — pin the
        // wording so future copy edits don't break the BDR contract.
        let parsed = vec![(
            PathBuf::from("entity/company.yaml"),
            entity_yaml(Some("creator_business")),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        for err in &errors {
            // Every error must point at the file that mis-declared.
            assert!(
                err.contains("entity/company.yaml"),
                "error must reference the entity file: {err}"
            );
            // Every error must explain WHICH supporting record is missing.
            assert!(
                err.contains("creator/channels") || err.contains("creator/revenue-streams"),
                "error must mention the missing record path: {err}"
            );
            // Every error must mention business_type=creator_business.
            assert!(
                err.contains("creator_business"),
                "error must mention the triggering business_type: {err}"
            );
        }
    }

    // ---- creator paid-placement disclosure cross-check (Layer 4 advisory)

    fn video_with_paid_placement(slug: &str, paid: bool) -> Value {
        let yaml = format!("id: creator/videos/{slug}\nhas_paid_product_placement: {paid}\n",);
        serde_yaml::from_str(&yaml).unwrap()
    }

    fn sponsorship_with_associations(slug: &str, associated: &[&str]) -> Value {
        let mut yaml = format!("id: creator/sponsorships/{slug}\nassociated_videos:\n");
        for v in associated {
            yaml.push_str(&format!("  - {v}\n"));
        }
        serde_yaml::from_str(&yaml).unwrap()
    }

    #[test]
    fn layer4_paid_placement_warns_when_sponsorship_missing() {
        // Video flagged paid_placement, no sponsorship references it.
        let parsed = vec![(
            PathBuf::from("creator/videos/abc.yaml"),
            video_with_paid_placement("abc", true),
        )];
        let (errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(
            errors
                .iter()
                .all(|e| !e.contains("has_paid_product_placement")),
            "must be advisory not error, got errors: {errors:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("has_paid_product_placement")
                    && w.contains("creator/videos/abc")),
            "expected paid-placement advisory, got: {warnings:?}"
        );
    }

    #[test]
    fn layer4_paid_placement_passes_when_sponsorship_links_video() {
        // Video flagged paid_placement, sponsorship lists it.
        let parsed = vec![
            (
                PathBuf::from("creator/videos/abc.yaml"),
                video_with_paid_placement("abc", true),
            ),
            (
                PathBuf::from("creator/sponsorships/q2-sample.yaml"),
                sponsorship_with_associations("q2-sample", &["creator/videos/abc"]),
            ),
        ];
        let (_errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(
            warnings
                .iter()
                .all(|w| !w.contains("has_paid_product_placement")),
            "no advisory expected when sponsorship links the video, got: {warnings:?}"
        );
    }

    #[test]
    fn layer4_paid_placement_no_warning_when_flag_is_false() {
        // Disclosure flag false; rule must not fire.
        let parsed = vec![(
            PathBuf::from("creator/videos/abc.yaml"),
            video_with_paid_placement("abc", false),
        )];
        let (_errors, warnings) = layer4_domain_consistency(&parsed);
        assert!(
            warnings
                .iter()
                .all(|w| !w.contains("has_paid_product_placement")),
            "no advisory expected for unflagged videos, got: {warnings:?}"
        );
    }

    #[test]
    fn layer4_paid_placement_warns_per_video_when_only_some_have_associated_sponsorships() {
        // Two flagged videos; one is in a sponsorship's associated_videos,
        // the other is not. The advisory fires only on the unmatched one.
        let parsed = vec![
            (
                PathBuf::from("creator/videos/abc.yaml"),
                video_with_paid_placement("abc", true),
            ),
            (
                PathBuf::from("creator/videos/def.yaml"),
                video_with_paid_placement("def", true),
            ),
            (
                PathBuf::from("creator/sponsorships/q2-sample.yaml"),
                sponsorship_with_associations("q2-sample", &["creator/videos/abc"]),
            ),
        ];
        let (_errors, warnings) = layer4_domain_consistency(&parsed);
        let def_warned = warnings.iter().any(|w| w.contains("creator/videos/def"));
        // The advisory must fire on def (no sponsorship lists it),
        // but not on abc (sponsorship lists it).
        assert!(def_warned, "def is unmatched, must warn: {warnings:?}");
        let abc_warned = warnings
            .iter()
            .any(|w| w.contains("has_paid_product_placement") && w.contains("creator/videos/abc"));
        assert!(!abc_warned, "abc is sponsored, must not warn: {warnings:?}");
    }

    // ---- creator lineage invariant (Layer 4 hard error) ----

    fn record_with_provenance(id: &str, retention_tier: &str, derived_from: &[&str]) -> Value {
        let mut yaml = format!(
            "id: {id}\nprovenance:\n  retention_tier: {retention_tier}\n  lineage:\n    derived_from:\n",
        );
        for r in derived_from {
            yaml.push_str(&format!("      - {r}\n"));
        }
        serde_yaml::from_str(&yaml).unwrap()
    }

    fn record_with_provenance_no_lineage(id: &str, retention_tier: &str) -> Value {
        let yaml = format!("id: {id}\nprovenance:\n  retention_tier: {retention_tier}\n");
        serde_yaml::from_str(&yaml).unwrap()
    }

    #[test]
    fn layer4_lineage_invariant_passes_with_non_empty_derived_from() {
        let parsed = vec![(
            PathBuf::from("creator/audience-snapshots/2026-05-01-main.yaml"),
            record_with_provenance(
                "creator/audience-snapshots/2026-05-01-main",
                "thirty_day_aggregate_with_lineage",
                &["creator/audience-snapshots/2026-04-01-main"],
            ),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().all(|e| !e.contains("derived_from")),
            "no lineage error expected when derived_from is populated, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_lineage_invariant_fails_when_derived_from_empty() {
        let parsed = vec![(
            PathBuf::from("creator/audience-snapshots/2026-05-01-main.yaml"),
            record_with_provenance(
                "creator/audience-snapshots/2026-05-01-main",
                "thirty_day_aggregate_with_lineage",
                &[], // empty
            ),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().any(|e| e.contains("derived_from")),
            "expected lineage error, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_lineage_invariant_fails_when_lineage_field_missing() {
        let parsed = vec![(
            PathBuf::from("creator/audience-snapshots/2026-05-01-main.yaml"),
            record_with_provenance_no_lineage(
                "creator/audience-snapshots/2026-05-01-main",
                "thirty_day_aggregate_with_lineage",
            ),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors.iter().any(|e| e.contains("derived_from")),
            "expected lineage error, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_lineage_invariant_does_not_fire_for_other_retention_tiers() {
        for tier in [
            "thirty_day_strict",
            "auth_lifetime",
            "creator_authored",
            "metadata_indefinite",
        ] {
            let parsed = vec![(
                PathBuf::from(format!("creator/audience-snapshots/x-{tier}.yaml")),
                record_with_provenance_no_lineage(
                    &format!("creator/audience-snapshots/x-{tier}"),
                    tier,
                ),
            )];
            let (errors, _) = layer4_domain_consistency(&parsed);
            assert!(
                errors.iter().all(|e| !e.contains("derived_from")),
                "no lineage error expected for tier {tier}, got: {errors:?}",
            );
        }
    }

    // ---- creator personal_data guard (Layer 4 hard error) ----

    fn audience_snapshot_with_class(slug: &str, data_class: &str) -> Value {
        let yaml = format!(
            "id: creator/audience-snapshots/{slug}\nprovenance:\n  data_class: {data_class}\n",
        );
        serde_yaml::from_str(&yaml).unwrap()
    }

    #[test]
    fn layer4_personal_data_guard_fails_for_personal_data_audience_snapshot() {
        let parsed = vec![(
            PathBuf::from("creator/audience-snapshots/2026-05-01-main.yaml"),
            audience_snapshot_with_class("2026-05-01-main", "personal_data"),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors
                .iter()
                .any(|e| e.contains("personal_data") && e.contains("channel-level aggregates")),
            "expected personal_data guard error, got: {errors:?}"
        );
    }

    #[test]
    fn layer4_personal_data_guard_passes_for_aggregate_class() {
        for class in ["aggregate", "pseudonymous", "metadata"] {
            let parsed = vec![(
                PathBuf::from(format!("creator/audience-snapshots/x-{class}.yaml")),
                audience_snapshot_with_class(&format!("x-{class}"), class),
            )];
            let (errors, _) = layer4_domain_consistency(&parsed);
            assert!(
                errors
                    .iter()
                    .all(|e| !e.contains("channel-level aggregates")),
                "no error expected for data_class={class}, got: {errors:?}",
            );
        }
    }

    #[test]
    fn layer4_personal_data_guard_only_fires_for_audience_snapshots() {
        // A sponsorship record with data_class=personal_data must NOT
        // trigger the rule — the channel-level aggregates exclusion is scoped
        // to audience snapshots.
        let parsed = vec![(
            PathBuf::from("creator/sponsorships/q2-sample.yaml"),
            serde_yaml::from_str::<Value>(
                "id: creator/sponsorships/q2-sample\nprovenance:\n  data_class: personal_data\n",
            )
            .unwrap(),
        )];
        let (errors, _) = layer4_domain_consistency(&parsed);
        assert!(
            errors
                .iter()
                .all(|e| !e.contains("channel-level aggregates")),
            "personal_data guard must not fire on non-audience-snapshot records, got: {errors:?}"
        );
    }

    // corpospec_version compatibility

    #[test]
    fn semver_parse_handles_plain_triple() {
        assert_eq!(parse_triple("0.15.4"), Some((0, 15, 4)));
        assert_eq!(parse_triple("1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse_triple("v2.7.1"), Some((2, 7, 1)));
    }

    #[test]
    fn semver_parse_handles_prerelease_suffix() {
        assert_eq!(parse_triple("0.15.4-alpha.1"), Some((0, 15, 4)));
    }

    #[test]
    fn semver_parse_rejects_garbage() {
        assert_eq!(parse_triple("0.15"), None);
        assert_eq!(parse_triple("not-a-version"), None);
        assert_eq!(parse_triple(""), None);
    }

    #[test]
    fn semver_compare_equal() {
        assert_eq!(compare_semver("0.15.4", "0.15.4"), SemverCmp::Equal);
    }

    #[test]
    fn semver_compare_declared_behind_minor() {
        assert_eq!(
            compare_semver("0.15.3", "0.15.4"),
            SemverCmp::DeclaredBehindMinor
        );
        assert_eq!(
            compare_semver("0.14.0", "0.15.4"),
            SemverCmp::DeclaredBehindMinor
        );
    }

    #[test]
    fn semver_compare_declared_behind_major() {
        assert_eq!(
            compare_semver("0.15.4", "1.0.0"),
            SemverCmp::DeclaredBehindMajor
        );
    }

    #[test]
    fn semver_compare_declared_ahead() {
        assert_eq!(compare_semver("0.15.5", "0.15.4"), SemverCmp::DeclaredAhead);
        assert_eq!(compare_semver("0.16.0", "0.15.4"), SemverCmp::DeclaredAhead);
    }

    #[test]
    fn semver_compare_unparseable() {
        assert_eq!(compare_semver("garbage", "0.15.4"), SemverCmp::Unparseable);
    }

    #[test]
    fn manifest_missing_corpospec_version_is_error() {
        use std::path::PathBuf;
        let yaml = "company_id: test\ncreated: '2026-01-01'\nschema_version: '0.1.0'";
        let value: serde_json::Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(PathBuf::from("manifest.yaml"), value)];
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        check_manifest_corpospec_version(&parsed, &mut errors, &mut warnings);
        assert!(
            errors
                .iter()
                .any(|e| e.contains("declares no `corpospec_version`")),
            "expected missing-version error, got errors={errors:?}, warnings={warnings:?}"
        );
    }

    #[test]
    fn manifest_version_check_skips_non_manifest_files() {
        use std::path::PathBuf;
        let yaml = "id: people/team/member";
        let value: serde_json::Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(PathBuf::from("people/team/member.yaml"), value)];
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        check_manifest_corpospec_version(&parsed, &mut errors, &mut warnings);
        assert!(errors.is_empty() && warnings.is_empty());
    }
}
