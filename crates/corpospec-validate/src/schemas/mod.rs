pub mod fields;
mod input;
use corpospec_types::{
    RootSpec, RootStatus, published_roots, root_for_path as registry_root_for_path,
    roots::published_schemas,
};
pub use input::InputLayout;

use schemars::generate::SchemaSettings;
use serde_json::Value;
use std::collections::HashMap;

/// Validate an executable input against its compiled-in type independently
/// of the published document registry. Serde alone also accepts positional
/// arrays for structs. Discard validation details that may contain input data.
pub fn validate_profile<T: schemars::JsonSchema>(input: &Value) -> Result<(), &'static str> {
    let schema = schemars::schema_for!(T);
    let validator = jsonschema::draft202012::new(schema.as_value())
        .map_err(|_| "Cannot compile the executable profile schema.")?;
    validator
        .validate(input)
        .map_err(|_| "Input does not match the executable profile schema.")
}

/// CorpoSpec version used to stamp `$id` URLs on generated schemas.
/// Resolves to the workspace version at compile time.
pub const CORPOSPEC_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Canonical public base URL for versioned CorpoSpec schemas.
///
pub const SCHEMA_BASE_URL: &str = "https://corpospec.com/schemas";

/// Custom JSON Schema keyword stamped on every published schema. Carries the
/// canonical pillar id (e.g. `"brand"`, `"financials"`, `"root"`) so that
/// downstream consumers — the spec site, dashboards, agents — can group and
/// route schemas without re-deriving the mapping. Custom keywords are
/// permitted by JSON Schema Draft 2020-12 (§3.4) and are ignored by validators
/// that don't understand them.
pub const SCHEMA_PILLAR_KEYWORD: &str = "x-corpospec-pillar";

/// Custom JSON Schema keyword stamped on schemas backed by an
/// `Experimental` root. Carries the boolean `true` when the schema's
/// shape may change without a corpospec major version bump.
pub const SCHEMA_EXPERIMENTAL_KEYWORD: &str = "x-corpospec-experimental";

/// Custom JSON Schema keyword declaring the relationship target of a
/// `PathRef`-typed property. Carries a non-empty array of target entity
/// slugs (e.g. `["person"]`, `["vendor", "customer"]`) so that downstream
/// consumers — the spec site graph, agents, graph databases — can traverse
/// the company as a typed graph without re-deriving targets from prose.
///
/// The value lives at the property level (sibling to `$ref`/`anyOf`/`items`)
/// regardless of cardinality: single (`PathRef`), optional (`Option<PathRef>`),
/// or many (`Vec<PathRef>`). Cardinality is read from the property shape, the
/// target from this keyword. A property may declare more than one slug when the
/// reference is polymorphic (e.g. a counterparty that is a vendor *or* a
/// customer). Two slugs are reserved:
///
/// - [`SCHEMA_REF_SELF`] — the entity's own identity field (`id`). Excluded
///   from the relationship graph; a self-loop carries no information.
/// - [`SCHEMA_REF_ARTEFACT`] — a reference to an opaque file/blob (PDF,
///   Markdown, signed document, XML) that is not a CorpoSpec entity. Excluded
///   from the graph but kept explicit so the completeness invariant stays total.
///
/// Stamped declaratively per field in `corpospec-types` via
/// `#[schemars(extend("x-corpospec-ref" = [..]))]`; flows through schemars
/// into the generated JSON. The `every_path_ref_property_declares_a_target`
/// test enforces that no `PathRef` property is left undeclared.
pub const SCHEMA_REF_KEYWORD: &str = "x-corpospec-ref";

/// Reserved [`SCHEMA_REF_KEYWORD`] slug for an entity's own identity field.
pub const SCHEMA_REF_SELF: &str = "self";

/// Reserved [`SCHEMA_REF_KEYWORD`] slug for references to opaque artefacts
/// (files/blobs) that are not CorpoSpec entities.
pub const SCHEMA_REF_ARTEFACT: &str = "artefact";

/// Return `true` when `prop` is a property whose value is a `PathRef`
/// cross-reference — directly (`{"$ref": ".../PathRef"}`), wrapped in an
/// `anyOf`/`oneOf` (`Option<PathRef>`), or as the items of an array
/// (`Vec<PathRef>`, `Vec<Option<PathRef>>`) or the values of a map
/// (`HashMap<_, PathRef>`).
///
/// It deliberately does **not** recurse into `properties`: a struct that
/// merely *contains* a `PathRef` field is not itself a reference property —
/// that field is classified on its own when its parent's `properties` are
/// walked. This is the predicate the completeness test uses to decide which
/// properties must carry [`SCHEMA_REF_KEYWORD`].
pub fn property_is_path_ref(prop: &Value) -> bool {
    let Value::Object(map) = prop else {
        return false;
    };
    if let Some(Value::String(reference)) = map.get("$ref")
        && reference.rsplit('/').next() == Some("PathRef")
    {
        return true;
    }
    for key in ["anyOf", "oneOf", "allOf"] {
        if let Some(Value::Array(branches)) = map.get(key)
            && branches.iter().any(property_is_path_ref)
        {
            return true;
        }
    }
    map.get("items").is_some_and(property_is_path_ref)
        || map
            .get("additionalProperties")
            .is_some_and(property_is_path_ref)
}

/// Build the canonical `$id` URL for a given slug at the current CorpoSpec version.
pub fn schema_id_for(slug: &str) -> String {
    format!("{SCHEMA_BASE_URL}/v{CORPOSPEC_VERSION}/{slug}.schema.json")
}

/// Return the canonical pillar id for a given schema slug.
///
/// The mapping reads from the [`corpospec_types::ROOTS`] registry — the
/// single source of truth shared by every CorpoSpec tool. `Some("root")`
/// is reserved for repository-level metadata (currently only the
/// manifest). Returns `None` for unknown slugs — callers must surface
/// that as an error, never silently default to a pillar.
pub fn pillar_for_slug(slug: &str) -> Option<&'static str> {
    published_roots()
        .find(|r| r.slug == slug)
        .map(schema_pillar)
}

fn schema_pillar(root: &RootSpec) -> &'static str {
    if root.slug == "manifest" {
        "root"
    } else {
        root.pillar.directory()
    }
}

/// Return all schema names and their generated JSON Schema as `serde_json::Value`.
///
/// Keys are the schema "slug" (e.g. "entity", "manifest", "bank-account").
/// The set is derived from [`corpospec_types::ROOTS`] — every published
/// root produces exactly one entry, stamped with:
///   - `$id` set to `https://corpospec.com/schemas/v{CORPOSPEC_VERSION}/{slug}.schema.json`
///   - `x-corpospec-pillar` set to the canonical pillar id
///   - `x-corpospec-experimental` set to `true` for `RootStatus::Experimental`
pub fn all_schemas() -> HashMap<String, Value> {
    published_schemas(SchemaSettings::draft2020_12())
        .map(|(root, schema)| {
            let mut value = schema.to_value();
            stamp_metadata(&mut value, root);
            (root.slug.to_owned(), value)
        })
        .collect()
}

/// Set the canonical `$id`, `x-corpospec-pillar` and (when applicable)
/// `x-corpospec-experimental` keywords on a generated schema.
fn stamp_metadata(schema: &mut Value, root: &RootSpec) {
    if let Value::Object(obj) = schema {
        obj.insert("$id".to_string(), Value::String(schema_id_for(root.slug)));
        obj.insert(
            SCHEMA_PILLAR_KEYWORD.to_string(),
            Value::String(schema_pillar(root).to_string()),
        );
        if matches!(root.status, RootStatus::Experimental) {
            obj.insert(SCHEMA_EXPERIMENTAL_KEYWORD.to_string(), Value::Bool(true));
        }
    }
}

/// Resolve which schema slug validates the given relative path.
///
/// Delegates to [`corpospec_types::root_for_path`] so the mapping is
/// guaranteed in lockstep with the central registry. Returns `None` when
/// no published root claims the path — callers must surface that as a
/// hint, never silently fall through.
pub fn schema_for_path(relative_path: &str) -> Option<&'static str> {
    registry_root_for_path(relative_path).map(|r| r.slug)
}

#[cfg(test)]
mod tests {
    #[test]
    fn executable_profiles_require_the_declared_wire_shape() {
        #[derive(schemars::JsonSchema)]
        #[allow(dead_code)]
        struct Example {
            quantity: u64,
        }
        assert!(super::validate_profile::<Example>(&serde_json::json!({"quantity": 0})).is_ok());
        assert!(super::validate_profile::<Example>(&serde_json::json!([0])).is_err());
    }

    use super::*;

    #[test]
    fn two_spellings_do_not_create_a_second_fact() {
        use serde_json::json;
        let schemas = all_schemas();
        for (root, definition, current) in [
            ("entity", "EntityCustom", "relationship_to_operating_entity"),
            ("role", "IpBoundaries", "employer_work"),
        ] {
            let schema = &schemas[root]["$defs"][definition];
            let keys = schema["properties"].as_object().unwrap();
            let legacy: Vec<_> = keys
                .iter()
                .filter(|(_, s)| s["deprecated"] == true)
                .collect();
            assert_eq!(legacy.len(), 1);
            let old = legacy[0].0.as_str();
            let compiled = jsonschema::draft202012::new(&json!({
                "$defs": schemas[root]["$defs"],
                "$ref": format!("#/$defs/{definition}"),
            }))
            .unwrap();
            for doc in [
                json!({}),
                json!({(current): "new"}),
                json!({(old): "legacy"}),
                json!({(current): null, (old): "legacy"}),
                json!({(current): "new", (old): null}),
            ] {
                assert!(compiled.is_valid(&doc));
            }
            for other in ["one", "two", ""] {
                assert!(!compiled.is_valid(&json!({(current): "one", (old): other})));
            }
        }
    }

    /// Update this count when the published schema set changes.
    const SCHEMA_COUNT: usize = 198;

    #[test]
    fn all_schemas_returns_expected_count() {
        let schemas = all_schemas();
        assert_eq!(schemas.len(), SCHEMA_COUNT);
    }

    /// Walk every published schema and return, for each property that
    /// [`property_is_path_ref`] classifies as a `PathRef` cross-reference,
    /// any violation of the `x-corpospec-ref` contract:
    /// `undeclared` — the property carries no (or an empty) `x-corpospec-ref`;
    /// `bad_target` — a declared target is neither a published slug nor a
    /// reserved sentinel (`self` / `artefact`).
    fn collect_ref_violations() -> (Vec<String>, Vec<String>) {
        let schemas = all_schemas();
        let valid: std::collections::HashSet<&str> = schemas.keys().map(String::as_str).collect();
        let mut undeclared = Vec::new();
        let mut bad_target = Vec::new();

        let mut inspect = |slug: &str, owner: &str, props: &Value| {
            let Some(map) = props.get("properties").and_then(Value::as_object) else {
                return;
            };
            for (name, prop) in map {
                if !property_is_path_ref(prop) {
                    continue;
                }
                match prop.get(SCHEMA_REF_KEYWORD) {
                    Some(Value::Array(items)) if !items.is_empty() => {
                        for it in items {
                            let ok = it.as_str().is_some_and(|s| {
                                s == SCHEMA_REF_SELF
                                    || s == SCHEMA_REF_ARTEFACT
                                    || valid.contains(s)
                            });
                            if !ok {
                                bad_target.push(format!("{slug} · {owner}.{name} → {it}"));
                            }
                        }
                    }
                    _ => undeclared.push(format!("{slug} · {owner}.{name}")),
                }
            }
        };

        for (slug, schema) in &schemas {
            inspect(slug, "<root>", schema);
            if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
                for (def_name, def) in defs {
                    inspect(slug, def_name, def);
                }
            }
        }
        (undeclared, bad_target)
    }

    /// Every `PathRef` property in every published schema must declare its
    /// relationship target via `x-corpospec-ref`. This is the completeness
    /// gate that keeps the company graph derivable from the schemas alone —
    /// no hand-curated edge list. A failure lists exactly which properties
    /// are missing a target, so it doubles as the rollout to-do list.
    #[test]
    fn every_path_ref_property_declares_a_target() {
        let (undeclared, _) = collect_ref_violations();
        assert!(
            undeclared.is_empty(),
            "{} PathRef properties are missing an `x-corpospec-ref` target:\n{}",
            undeclared.len(),
            undeclared.join("\n")
        );
    }

    /// Every declared `x-corpospec-ref` target must be a real published slug
    /// or a reserved sentinel — a typo would silently drop or misroute an
    /// edge in the derived graph.
    #[test]
    fn ref_targets_reference_known_slugs_or_sentinels() {
        let (_, bad_target) = collect_ref_violations();
        assert!(
            bad_target.is_empty(),
            "{} `x-corpospec-ref` targets are neither a published slug nor a sentinel:\n{}",
            bad_target.len(),
            bad_target.join("\n")
        );
    }

    #[test]
    fn published_slugs_match_schema_set() {
        let schemas = all_schemas();
        assert_eq!(schemas.len(), published_roots().count());
        for root in published_roots() {
            assert!(
                schemas.contains_key(root.slug),
                "missing schema for {}",
                root.slug
            );
        }
    }

    #[test]
    fn all_schemas_have_schema_keyword() {
        let schemas = all_schemas();
        for (slug, schema) in &schemas {
            assert!(
                schema.get("$schema").is_some(),
                "schema '{}' missing $schema keyword",
                slug
            );
        }
    }

    #[test]
    fn all_schemas_are_draft_2020_12() {
        let schemas = all_schemas();
        for (slug, schema) in &schemas {
            let meta = schema["$schema"].as_str().unwrap();
            assert!(
                meta.contains("2020-12"),
                "schema '{}' has wrong draft: {}",
                slug,
                meta
            );
        }
    }

    #[test]
    fn all_schemas_have_versioned_id() {
        let schemas = all_schemas();
        for (slug, schema) in &schemas {
            let id = schema
                .get("$id")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("schema '{slug}' missing $id"));
            let expected =
                format!("https://corpospec.com/schemas/v{CORPOSPEC_VERSION}/{slug}.schema.json");
            assert_eq!(id, expected, "schema '{slug}' has wrong $id");
        }
    }

    #[test]
    fn all_schemas_have_pillar_metadata() {
        let schemas = all_schemas();
        for (slug, schema) in &schemas {
            let pillar = schema
                .get(SCHEMA_PILLAR_KEYWORD)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("schema '{slug}' missing {SCHEMA_PILLAR_KEYWORD}"));
            assert_eq!(
                Some(pillar),
                pillar_for_slug(slug),
                "schema '{slug}' has '{}' = {pillar}, but pillar_for_slug returns {:?}",
                SCHEMA_PILLAR_KEYWORD,
                pillar_for_slug(slug),
            );
        }
    }

    #[test]
    fn pillar_for_slug_covers_every_published_schema() {
        let schemas = all_schemas();
        for slug in schemas.keys() {
            assert!(
                pillar_for_slug(slug).is_some(),
                "slug '{slug}' has no pillar mapping — every published schema must have one",
            );
        }
    }

    #[test]
    fn pillar_for_slug_returns_none_for_unknown() {
        assert_eq!(pillar_for_slug("does-not-exist"), None);
    }

    #[test]
    fn pillar_for_slug_uses_plural_financials() {
        // The Pillar enum, on-disk directory, and manifest all use "financials"
        // (plural). Anything that pulls from this function must align.
        assert_eq!(pillar_for_slug("financial-model"), Some("financials"));
        assert_eq!(pillar_for_slug("bank-account"), Some("financials"));
    }

    #[test]
    fn manifest_pillar_is_root() {
        // The manifest is a singleton at the repo root; it scopes the whole
        // tenant rather than belonging to any one pillar. The pillar
        // routing table must continue to surface it as `"root"` so the
        // spec site groups it correctly.
        assert_eq!(pillar_for_slug("manifest"), Some("root"));
    }

    #[test]
    fn schema_for_path_covers_every_published_schema() {
        // Every published schema must have at least one directory prefix that
        // resolves to it; otherwise files of that type are silently unvalidated.
        // Manifest is the only exception (it's a single file at the repo root).
        let schemas = all_schemas();
        let mut covered = std::collections::HashSet::new();
        let mappings: &[(&str, &str)] = &[
            ("entity/equity/stakeholders/x.yaml", "stakeholder"),
            ("entity/equity/stock-classes/x.yaml", "stock-class"),
            ("entity/jurisdiction/de.yaml", "jurisdiction-de"),
            ("entity/company.yaml", "entity"),
            ("financials/model.yaml", "financial-model"),
            ("financials/bank-accounts.yaml", "bank-account"),
            ("financials/bank-accounts/europe.yaml", "bank-account"),
            ("metrics/definitions/x.yaml", "metric"),
            ("metrics/cohorts/x.yaml", "cohort"),
            ("people/team/x.yaml", "person"),
            ("people/roles/x.yaml", "role"),
            ("people/org.yaml", "org-structure"),
            ("product/feature-matrix.yaml", "feature-matrix"),
            ("product/features/x.yaml", "product-feature"),
            ("product/feature-flags.yaml", "product-feature-flags"),
            ("product/lifecycle.yaml", "product-lifecycle"),
            ("product/aso.yaml", "product-aso"),
            ("product/localization.yaml", "product-localization"),
            ("product/platform-config.yaml", "product-platform-config"),
            ("product/overview.yaml", "product"),
            ("market/monetization/x.yaml", "monetization"),
            ("market/tam-sam-som.yaml", "market-sizing"),
            ("market/gtm-strategy.yaml", "gtm-strategy"),
            ("market/campaigns/x.yaml", "campaign"),
            ("market/competitors/x.yaml", "competitor"),
            ("market/icp/x.yaml", "icp"),
            ("market/services-pricing.yaml", "services-pricing"),
            ("governance/risk/register.yaml", "risk-register"),
            ("governance/board/members.yaml", "board"),
            ("governance/strategy/okrs/x.yaml", "okr"),
            ("governance/resolutions/x.yaml", "resolution"),
            ("governance/decisions/x.md", "bdr"),
            ("integrations/sources/x.yaml", "integration"),
            ("legal/contracts/agreements/x.yaml", "contract"),
            (
                "legal/privacy-classification.yaml",
                "privacy-classification",
            ),
            ("legal/policies/x.yaml", "policy"),
            ("legal/action-items/x.yaml", "legal-action-item"),
            ("legal/compliance/x.yaml", "control"),
            ("brand/foundation.yaml", "brand-foundation"),
            ("brand/logo.yaml", "brand-logo"),
            ("brand/colors.yaml", "brand-colors"),
            ("brand/typography.yaml", "brand-typography"),
            ("brand/voice.yaml", "brand-voice"),
            ("brand/architecture.yaml", "brand-architecture"),
            ("brand/asset-catalog.yaml", "brand-asset-catalog"),
            ("brand/iconography.yaml", "brand-iconography"),
            ("brand/photography.yaml", "brand-photography"),
            ("creator/channels/demo-yt.yaml", "channel"),
            (
                "creator/audience-snapshots/2026-05-05-demo-yt.yaml",
                "audience-snapshot",
            ),
            (
                "creator/content-series/weekly-deepdive.yaml",
                "content-series",
            ),
            ("creator/videos/abc123.yaml", "video"),
            ("creator/sponsorships/2026-q2-sample.yaml", "sponsorship"),
            ("creator/revenue-streams/youtube-ads.yaml", "revenue-stream"),
            (
                "creator/digital-products/agentic-os-course.yaml",
                "digital-product",
            ),
            ("manifest.yaml", "manifest"),
            // privacy pillar
            ("privacy/dpia/audio-service.yaml", "gdpr-dpia"),
            (
                "privacy/processing-records/portal-users.yaml",
                "gdpr-processing-record",
            ),
            (
                "legal/gdpr/ropa/portal-users.yaml",
                "gdpr-processing-record",
            ),
            ("legal/gdpr/dpia/audio-service.yaml", "gdpr-dpia"),
            (
                "privacy/subject-requests/2026-04-01-erasure.yaml",
                "gdpr-subject-request",
            ),
            ("privacy/consents/marketing-2026.yaml", "consent-record"),
            ("privacy/dpas/datastore-2026.yaml", "dpa"),
            ("privacy/subprocessors/cloud-host.yaml", "subprocessor"),
            ("privacy/retention/demo-files-2y.yaml", "retention-schedule"),
            (
                "legal/retention/sample-records-2y.yaml",
                "retention-schedule",
            ),
            // operations pillar
            ("operations/services/portal.yaml", "service-catalog-entry"),
            (
                "operations/slas/portal-annual-2026.yaml",
                "service-level-agreement",
            ),
            ("operations/sops/review-supplier.yaml", "sop"),
            ("operations/runbooks/portal-5xx.yaml", "runbook"),
            ("operations/processes/create-decision.yaml", "process-map"),
            ("operations/incidents/2026-05-15-portal.yaml", "incident"),
            (
                "operations/change-requests/release-0.15.4.yaml",
                "change-request",
            ),
            (
                "operations/release-records/2026-05-15-portal.yaml",
                "release-record",
            ),
            ("operations/api-endpoints/list-items.yaml", "api-endpoint"),
            ("operations/api-endpoints/list-items.yaml", "api-endpoint"),
            (
                "operations/feature-flags/audio-service-killswitch.yaml",
                "feature-flag",
            ),
            // knowledge pillar
            (
                "knowledge/artefacts/design-overview.yaml",
                "knowledge-artefact",
            ),
            (
                "knowledge/architecture/design-overview.yaml",
                "knowledge-artefact",
            ),
            (
                "knowledge/meetings/2026-05-10-product-sync.yaml",
                "meeting-record",
            ),
            // sustainability pillar
            (
                "sustainability/emissions/2026-q1.yaml",
                "emissions-inventory",
            ),
            (
                "sustainability/disclosures/csrd-2026.yaml",
                "sustainability-disclosure",
            ),
            (
                "sustainability/supply-chain/provider-a-2026.yaml",
                "supply-chain-due-diligence",
            ),
            // vendor management
            (
                "vendors/risk-assessments/provider-a-2026.yaml",
                "vendor-risk-assessment",
            ),
            (
                "vendors/risk-assessments/provider-a-2026.yaml",
                "vendor-risk-assessment",
            ),
            ("vendors/provider-a.yaml", "vendor"),
            // security / IT GRC
            (
                "legal/security/incidents/2026-05-15.yaml",
                "security-incident",
            ),
            (
                "legal/security/vulnerabilities/CVE-2026-12345.yaml",
                "vulnerability",
            ),
            ("legal/security/pen-tests/2026-q2.yaml", "penetration-test"),
            (
                "legal/security/access-reviews/2026-q1.yaml",
                "access-review",
            ),
            (
                "legal/security/audit-evidence/cc6-1-2026-04.yaml",
                "audit-evidence",
            ),
            (
                "legal/security/sbom/portal-0.15.4.yaml",
                "software-bill-of-materials",
            ),
            ("legal/security/assets/portal-prod.yaml", "asset-inventory"),
            // resilience (under Operations)
            (
                "operations/bcp/customer-facing-2026.yaml",
                "business-continuity-plan",
            ),
            (
                "operations/dr/customer-facing-2026.yaml",
                "disaster-recovery-plan",
            ),
            // financials depth
            (
                "financials/accounting-periods/2026-q1.yaml",
                "accounting-period",
            ),
            ("financials/accruals/saas-revenue.yaml", "accrual-schedule"),
            ("financials/cash-forecasts/2026-q2.yaml", "cash-forecast"),
            ("financials/cash-positions/2026-05-01.yaml", "cash-position"),
            ("financials/chart-of-accounts.yaml", "coa"),
            ("financials/chart-of-accounts/europe.yaml", "coa"),
            ("financials/consolidations/group-2026.yaml", "consolidation"),
            ("financials/intercompany/parent-sub.yaml", "intercompany"),
            ("financials/journal/2026-04.yaml", "journal"),
            ("financials/segments/portal-saas.yaml", "operating-segment"),
            (
                "financials/reconciliations/cash-2026-04.yaml",
                "reconciliation",
            ),
            ("financials/scenario-runs/2026-base.yaml", "scenario"),
            ("financials/trial-balances/2026-q1.yaml", "trial-balance"),
            (
                "financials/year-end-forms/2025-payroll.yaml",
                "year-end-form",
            ),
            // tax
            ("financials/tax/liabilities/de-2026.yaml", "tax-liability"),
            ("financials/tax/profile.yaml", "tax-profile"),
            ("financials/tax/returns/de-2025.yaml", "tax-return"),
            (
                "financials/tax/statutory/de-employer.yaml",
                "statutory-contribution",
            ),
            // equity / funding
            ("entity/equity/cap-tables/2026-05.yaml", "cap-table"),
            (
                "entity/equity/cap-tables/2026-05-snapshot.yaml",
                "cap-table",
            ),
            (
                "entity/equity/share-registers/2026-05.yaml",
                "share-register",
            ),
            ("entity/equity/rounds/2026-seed.yaml", "round"),
            ("entity/equity/term-sheets/2026-seed.yaml", "term-sheet"),
            ("entity/ubo/member.yaml", "ubo"),
            ("entity/equity/use-of-funds/2026-seed.yaml", "use-of-funds"),
            (
                "entity/equity/dividends/2026-final.yaml",
                "dividend-distribution",
            ),
            (
                "entity/equity/transactions/2026-04-issuance.yaml",
                "equity-transaction",
            ),
            ("entity/equity/option-plans/2026-esop.yaml", "option-plan"),
            ("entity/equity/option-plans/vsop.yaml", "option-plan"),
            (
                "entity/equity/convertibles/wandeldarlehen-2026.yaml",
                "convertible-instrument-doc",
            ),
            (
                "governance/investor-updates/2026-q1.yaml",
                "investor-update",
            ),
            (
                "entity/equity/investment-vehicles/spv-2026.yaml",
                "investment-vehicle",
            ),
            // HR core
            ("people/contracts/member-2026.yaml", "employment-contract"),
            ("people/payroll/payslips/member-2026-04.yaml", "payslip"),
            ("people/leave/member-2026.yaml", "leave"),
            ("people/reviews/member-2026-q2.yaml", "performance-review"),
            (
                "people/review-cycles/q1-2026.yaml",
                "performance-review-cycle",
            ),
            ("people/onboarding/eng-new-hire.yaml", "onboarding-plan"),
            ("people/compensation/member.yaml", "compensation-history"),
            ("people/terminations/2026-04-x.yaml", "termination"),
            // commercial / pricing
            ("commercial/customers/sample.yaml", "customer"),
            ("commercial/subscriptions/quarterly.yaml", "subscription"),
            ("commercial/plans/annual-2026.yaml", "pricing-plan"),
            // career / MCP
            ("people/ladders/design.yaml", "career-ladder"),
            ("mcp/servers/operations.yaml", "mcp-server"),
            ("product/lifecycle/mobile.yaml", "product-lifecycle"),
            ("mcp/tools/create-decision.yaml", "mcp-tool"),
            // commercial / CRM
            ("commercial/leads/sample.yaml", "lead"),
            ("commercial/opportunities/sample.yaml", "opportunity"),
            ("commercial/health/sample.yaml", "customer-health"),
            ("legal/partnerships/sample.yaml", "partnership-agreement"),
            ("knowledge/content/blog-launch.yaml", "content-asset"),
            ("operations/experiments/onboarding-v2.yaml", "ab-experiment"),
            // legal extensions
            ("legal/obligations/eu-ai-act.yaml", "compliance-obligation"),
            (
                "legal/regulatory-filings/2025-handelsregister.yaml",
                "regulatory-filing",
            ),
            ("legal/ip/trademark-demo.yaml", "intellectual-property"),
            ("legal/insurance/d-and-o-2026.yaml", "insurance-policy"),
            ("legal/litigation/2026-01-foo.yaml", "litigation"),
            (
                "legal/whistleblower/2026-04-anon.yaml",
                "whistleblower-report",
            ),
            ("legal/policy-docs/code-of-conduct.yaml", "policy-doc"),
            ("legal/security/controls/cc6-1.yaml", "security-control"),
            // HR extensions
            ("people/benefits/health-insurance.yaml", "benefit-plan"),
            ("people/engagement/2026-q1.yaml", "engagement-survey"),
            ("people/hiring/reqs/qa-2026.yaml", "job-requisition"),
            ("people/hiring/entries/qa-2026.yaml", "workforce-entry"),
            ("people/pay-equity/2026-q1.yaml", "pay-equity-audit"),
            ("people/training/gdpr-onboarding.yaml", "training-module"),
            (
                "people/training-completions/course.yaml",
                "training-completion",
            ),
            (
                "people/works-council/betriebsrat-2026.yaml",
                "works-council",
            ),
            // governance / entity
            ("governance/board/committees/audit.yaml", "board-committee"),
            (
                "entity/lifecycle/2026-01-incorporation.yaml",
                "entity-lifecycle",
            ),
            // product depth
            ("product/families/portal.yaml", "product-family"),
            ("product/identifiers/portal-pro.yaml", "product-identifier"),
            ("product/roadmap/2026-q2-alpha.yaml", "roadmap-initiative"),
            // brand / metrics
            ("brand/portfolio/portal.yaml", "brand-portfolio"),
            ("metrics/kpis/arr.yaml", "kpi-definition"),
            // shareholder
            ("entity/shareholders/sample-entity.yaml", "shareholder"),
            // financials extension
            ("financials/debt/2026-loan.yaml", "debt"),
            ("financials/fixed-assets/2026-laptops.yaml", "fixed-asset"),
            // multi-document files
            ("financials/fx/rate-tables/2026-05.yaml", "fx-rate-table"),
            ("financials/fx/policies/global.yaml", "fx-policy"),
            (
                "financials/fx/exposures/2026-05-eur-usd.yaml",
                "fx-exposure",
            ),
            (
                "financials/subledger/invoices-issued/2026-04-001.yaml",
                "invoice-issued",
            ),
            (
                "financials/subledger/invoices-received/2026-04-007.yaml",
                "invoice-received",
            ),
            (
                "financials/subledger/bank-transactions/2026-04-15.yaml",
                "bank-transaction",
            ),
            ("people/skills/design.yaml", "skill"),
            ("people/skill-profiles/member-2026-q2.yaml", "skill-profile"),
            ("operations/locations/sample.yaml", "location"),
            ("product/revisions/sample.yaml", "item-revision"),
            ("market/offers/sample.yaml", "offer"),
            ("market/orders/sample.yaml", "trade-order"),
            ("operations/executions/sample.yaml", "execution"),
            ("operations/service-series/sample.yaml", "service-series"),
            ("operations/stock-movements/sample.yaml", "stock-movement"),
            ("operations/returns/sample.yaml", "customer-return"),
            ("integrations/bindings/sample.yaml", "integration-binding"),
            ("integrations/runs/sample.yaml", "integration-run"),
            ("metrics/observations/sample.yaml", "metric-observation"),
            ("metrics/snapshots/sample.yaml", "metric-snapshot"),
            ("entity/ownership/sample.yaml", "ownership-link"),
            ("people/assignments/sample.yaml", "work-assignment"),
            ("people/payroll/batches/sample.yaml", "payroll-batch"),
            ("people/leave/policies/sample.yaml", "leave-policy"),
            ("governance/delegations/sample.yaml", "delegation"),
            ("governance/approvals/sample.yaml", "approval-decision"),
            ("financials/cash-accounts/sample.yaml", "cash-account"),
            ("financials/settlements/sample.yaml", "settlement"),
            (
                "legal/agreements/obligations/sample.yaml",
                "agreement-obligation",
            ),
            ("brand/uses/sample.yaml", "brand-use"),
            ("creator/outlets/sample.yaml", "publication-outlet"),
            ("creator/publications/sample.yaml", "publication"),
            ("knowledge/terms/sample.yaml", "knowledge-term"),
            ("privacy/retention-actions/sample.yaml", "retention-action"),
            (
                "sustainability/observations/sample.yaml",
                "impact-observation",
            ),
            ("governance/model.yaml", "company-model"),
        ];
        for (path, expected_slug) in mappings {
            assert_eq!(
                schema_for_path(path),
                Some(*expected_slug),
                "schema_for_path({path:?}) did not resolve to {expected_slug:?}",
            );
            covered.insert(expected_slug.to_string());
        }
        for slug in schemas.keys() {
            assert!(
                covered.contains(slug),
                "slug '{slug}' has no schema_for_path coverage — files of this type would be unvalidated",
            );
        }
    }

    #[test]
    fn corpospec_version_matches_cargo_pkg_version() {
        assert_eq!(CORPOSPEC_VERSION, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn schema_for_path_resolves_entity() {
        assert_eq!(schema_for_path("entity/company.yaml"), Some("entity"));
    }

    #[test]
    fn schema_for_path_resolves_stakeholder() {
        assert_eq!(
            schema_for_path("entity/equity/stakeholders/member.yaml"),
            Some("stakeholder")
        );
    }

    #[test]
    fn schema_for_path_resolves_stock_class() {
        assert_eq!(
            schema_for_path("entity/equity/stock-classes/common-a.yaml"),
            Some("stock-class")
        );
    }

    #[test]
    fn schema_for_path_resolves_financial_model() {
        assert_eq!(
            schema_for_path("financials/actuals/2026-q1.yaml"),
            Some("financial-model")
        );
    }

    #[test]
    fn schema_for_path_resolves_financial_model_root() {
        assert_eq!(
            schema_for_path("financials/model.yaml"),
            Some("financial-model")
        );
    }

    #[test]
    fn schema_for_path_resolves_bank_account() {
        assert_eq!(
            schema_for_path("financials/bank-accounts.yaml"),
            Some("bank-account")
        );
    }

    #[test]
    fn schema_for_path_resolves_metric() {
        assert_eq!(
            schema_for_path("metrics/definitions/arr.yaml"),
            Some("metric")
        );
    }

    #[test]
    fn schema_for_path_resolves_cohort() {
        assert_eq!(
            schema_for_path("metrics/cohorts/early-adopters.yaml"),
            Some("cohort")
        );
    }

    #[test]
    fn schema_for_path_resolves_person() {
        assert_eq!(schema_for_path("people/team/member.yaml"), Some("person"));
    }

    #[test]
    fn schema_for_path_resolves_role() {
        assert_eq!(schema_for_path("people/roles/ceo.yaml"), Some("role"));
    }

    #[test]
    fn schema_for_path_resolves_org_structure() {
        assert_eq!(schema_for_path("people/org.yaml"), Some("org-structure"));
    }

    #[test]
    fn schema_for_path_resolves_product() {
        assert_eq!(schema_for_path("product/overview.yaml"), Some("product"));
    }

    #[test]
    fn schema_for_path_resolves_market_sizing() {
        assert_eq!(
            schema_for_path("market/tam-sam-som.yaml"),
            Some("market-sizing")
        );
    }

    #[test]
    fn schema_for_path_resolves_gtm_strategy() {
        assert_eq!(
            schema_for_path("market/gtm-strategy.yaml"),
            Some("gtm-strategy")
        );
    }

    #[test]
    fn schema_for_path_resolves_campaign() {
        assert_eq!(
            schema_for_path("market/campaigns/trial-period.yaml"),
            Some("campaign")
        );
    }

    #[test]
    fn schema_for_path_resolves_competitor() {
        assert_eq!(
            schema_for_path("market/competitors/sample-rival.yaml"),
            Some("competitor")
        );
    }

    #[test]
    fn schema_for_path_resolves_icp() {
        assert_eq!(
            schema_for_path("market/icp/small-business.yaml"),
            Some("icp")
        );
    }

    #[test]
    fn schema_for_path_resolves_services_pricing() {
        assert_eq!(
            schema_for_path("market/services-pricing.yaml"),
            Some("services-pricing")
        );
    }

    #[test]
    fn schema_for_path_resolves_board() {
        assert_eq!(
            schema_for_path("governance/board/members.yaml"),
            Some("board")
        );
    }

    #[test]
    fn schema_for_path_resolves_okr() {
        assert_eq!(
            schema_for_path("governance/strategy/okrs/2026-q1.yaml"),
            Some("okr")
        );
    }

    #[test]
    fn schema_for_path_resolves_bdr() {
        assert_eq!(
            schema_for_path("governance/decisions/0001-sample.md"),
            Some("bdr")
        );
    }

    #[test]
    fn schema_for_path_resolves_integration() {
        assert_eq!(
            schema_for_path("integrations/sources/git.yaml"),
            Some("integration")
        );
    }

    #[test]
    fn schema_for_path_resolves_manifest() {
        assert_eq!(schema_for_path("manifest.yaml"), Some("manifest"));
    }

    #[test]
    fn schema_for_path_returns_none_for_unknown() {
        assert_eq!(schema_for_path("unknown/file.yaml"), None);
    }

    #[test]
    fn schema_for_path_resolves_contract() {
        assert_eq!(
            schema_for_path("legal/contracts/agreements/nda.yaml"),
            Some("contract")
        );
    }

    #[test]
    fn schema_for_path_resolves_contract_template() {
        assert_eq!(
            schema_for_path("legal/contracts/templates/arbeitsvertrag.yaml"),
            Some("contract")
        );
    }

    #[test]
    fn schema_for_path_resolves_policy() {
        assert_eq!(
            schema_for_path("legal/policies/data-protection.yaml"),
            Some("policy")
        );
    }

    #[test]
    fn schema_for_path_resolves_legal_action_item() {
        assert_eq!(
            schema_for_path("legal/action-items/annual-filing.yaml"),
            Some("legal-action-item")
        );
    }

    #[test]
    fn schema_for_path_resolves_compliance_control() {
        assert_eq!(
            schema_for_path("legal/compliance/gdpr.yaml"),
            Some("control")
        );
    }

    #[test]
    fn schema_for_path_resolves_brand_foundation() {
        assert_eq!(
            schema_for_path("brand/foundation.yaml"),
            Some("brand-foundation")
        );
    }

    #[test]
    fn schema_for_path_resolves_brand_logo() {
        assert_eq!(schema_for_path("brand/logo.yaml"), Some("brand-logo"));
    }

    #[test]
    fn schema_for_path_resolves_brand_colors() {
        assert_eq!(schema_for_path("brand/colors.yaml"), Some("brand-colors"));
    }

    #[test]
    fn schema_for_path_resolves_brand_typography() {
        assert_eq!(
            schema_for_path("brand/typography.yaml"),
            Some("brand-typography")
        );
    }

    #[test]
    fn schema_for_path_resolves_brand_voice() {
        assert_eq!(schema_for_path("brand/voice.yaml"), Some("brand-voice"));
    }

    #[test]
    fn schema_for_path_resolves_brand_architecture() {
        assert_eq!(
            schema_for_path("brand/architecture.yaml"),
            Some("brand-architecture")
        );
    }

    #[test]
    fn schema_for_path_resolves_resolution() {
        assert_eq!(
            schema_for_path("governance/resolutions/2026-01-01-appointment.yaml"),
            Some("resolution")
        );
    }

    #[test]
    fn schema_for_path_resolves_jurisdiction_de() {
        assert_eq!(
            schema_for_path("entity/jurisdiction/de.yaml"),
            Some("jurisdiction-de")
        );
    }

    #[test]
    fn schema_for_path_resolves_monetization() {
        assert_eq!(
            schema_for_path("market/monetization/ad-based.yaml"),
            Some("monetization")
        );
    }

    #[test]
    fn schema_for_path_resolves_risk_register() {
        assert_eq!(
            schema_for_path("governance/risk/register.yaml"),
            Some("risk-register")
        );
    }

    #[test]
    fn schema_for_path_resolves_product_subpath() {
        assert_eq!(
            schema_for_path("product/sample-product.yaml"),
            Some("product")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_channel() {
        assert_eq!(
            schema_for_path("creator/channels/demo-yt.yaml"),
            Some("channel")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_audience_snapshot() {
        assert_eq!(
            schema_for_path("creator/audience-snapshots/2026-05-05-demo-yt.yaml"),
            Some("audience-snapshot")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_content_series() {
        assert_eq!(
            schema_for_path("creator/content-series/weekly-deepdive.yaml"),
            Some("content-series")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_video() {
        assert_eq!(
            schema_for_path("creator/videos/abc123def45.yaml"),
            Some("video")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_sponsorship() {
        assert_eq!(
            schema_for_path("creator/sponsorships/2026-q2-sample.yaml"),
            Some("sponsorship")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_revenue_stream() {
        assert_eq!(
            schema_for_path("creator/revenue-streams/youtube-ads.yaml"),
            Some("revenue-stream")
        );
    }

    #[test]
    fn schema_for_path_resolves_creator_digital_product() {
        assert_eq!(
            schema_for_path("creator/digital-products/agentic-os-course.yaml"),
            Some("digital-product")
        );
    }

    #[test]
    fn pillar_for_slug_resolves_creator_schemas() {
        assert_eq!(pillar_for_slug("channel"), Some("creator"));
        assert_eq!(pillar_for_slug("audience-snapshot"), Some("creator"));
        assert_eq!(pillar_for_slug("content-series"), Some("creator"));
        assert_eq!(pillar_for_slug("video"), Some("creator"));
        assert_eq!(pillar_for_slug("sponsorship"), Some("creator"));
        assert_eq!(pillar_for_slug("revenue-stream"), Some("creator"));
        assert_eq!(pillar_for_slug("digital-product"), Some("creator"));
    }
}
