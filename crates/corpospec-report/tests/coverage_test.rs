use std::path::PathBuf;

use corpospec_report::coverage;

fn schemas_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace/crates/corpospec-report")
        .join("schemas")
}

fn template_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("template")
}

#[test]
fn binary_version_matches_workspace() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_corpospec-report"))
        .arg("--version")
        .output()
        .expect("run installed command");
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        concat!("corpospec-report ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

/// Every field in every canonical JSON schema must be present in the Rust model type.
/// This test fails when a new field is added to a CorpoSpec schema but the Rust model
/// has not been updated.
#[test]
fn model_covers_all_schema_fields() {
    let schemas_dir = schemas_dir();

    coverage::run_coverage_report(&schemas_dir).expect("canonical schemas match the model");
}

/// Every schema's section must be referenced in the Typst templates.
/// This ensures the template actually renders data for each CorpoSpec pillar.
#[test]
fn templates_reference_all_data_sections() {
    let template_dir = template_dir();

    let accessed =
        coverage::scan_template_coverage(&template_dir).expect("scanning template coverage");

    // Each top-level data section must be accessed somewhere in the templates
    let required_sections = [
        "entities",
        "equity",
        "financials",
        "people",
        "products",
        "feature_matrix",
        "product_features",
        "market",
        "metrics",
        "governance",
        "brand",
        "legal",
        "integrations",
        "jurisdiction",
        "manifest",
        "generated_at",
    ];

    let mut missing = Vec::new();
    for section in &required_sections {
        let has = accessed
            .iter()
            .any(|a| a == *section || a.starts_with(&format!("{}.", section)));
        if !has {
            missing.push(*section);
        }
    }

    if !missing.is_empty() {
        panic!(
            "Template does not reference data sections: {}",
            missing.join(", ")
        );
    }
}

/// Verify that the schema path extraction works correctly.
#[test]
fn schema_path_extraction_is_deterministic() {
    let schema_json = r#"{
        "type": "object",
        "properties": {
            "id": { "type": "string" },
            "nested": {
                "type": "object",
                "properties": {
                    "inner": { "type": "number" }
                }
            },
            "list": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "item_field": { "type": "string" }
                    }
                }
            }
        }
    }"#;

    let schema: serde_json::Value = serde_json::from_str(schema_json).unwrap();
    let paths = coverage::extract_schema_paths(&schema);

    assert!(paths.contains("id"), "missing 'id'");
    assert!(paths.contains("nested.inner"), "missing 'nested.inner'");
    assert!(
        paths.contains("list.item_field"),
        "missing 'list.item_field'"
    );
}

/// Verify the model_schemas function returns schemas for all expected types.
#[test]
fn model_schemas_are_complete() {
    let model = coverage::model_schemas();

    let expected = [
        "manifest",
        "entity",
        "person",
        "role",
        "org-structure",
        "product",
        "feature-matrix",
        "product-feature",
        "market-sizing",
        "gtm-strategy",
        "financial-model",
        "bank-account",
        "metric",
        "cohort",
        "okr",
        "bdr",
        "board",
        "stakeholder",
        "stock-class",
        "integration",
        "contract",
        "control",
        "brand-foundation",
        "brand-colors",
        "brand-typography",
        "brand-logo",
        "brand-voice",
        "brand-architecture",
        "jurisdiction-de",
    ];

    for slug in &expected {
        assert!(model.contains_key(*slug), "model_schemas missing: {}", slug);
    }
}

/// Shared leaf names cannot substitute for per-type decisions. This gate
/// includes every canonical path even if no example uses it.
#[test]
fn every_schema_field_has_an_explicit_register_treatment() {
    let canonical =
        coverage::load_canonical_schemas(&schemas_dir()).expect("loading canonical schemas");
    corpospec_report::register::verify_paths(&canonical).unwrap();
    let typed_custom = canonical
        .values()
        .flatten()
        .filter(|k| k.starts_with("custom."))
        .count();
    assert_eq!(typed_custom, 319, "Review the typed extension inventory.");
    for (record, path) in [
        ("entity", "custom.relationship_to_operating_entity"),
        ("role", "custom.ip_boundaries.employer_work"),
    ] {
        assert!(canonical[record].contains(path), "Review {record}.{path}");
    }
}

/// Keep the older static checks for the original sections as an additional
/// regression signal. These checks do not establish printed values.
#[test]
fn legacy_sections_still_mention_their_selected_fields() {
    let schemas_dir = schemas_dir();
    let template_dir = template_dir();

    let canonical =
        coverage::load_canonical_schemas(&schemas_dir).expect("loading canonical schemas");
    let template_fields =
        coverage::scan_template_field_paths(&template_dir).expect("scanning template fields");

    // Common fields present in many schemas — verified by top-level section test.
    let common_fields: std::collections::HashSet<&str> = [
        "id",
        "name",
        "description",
        "status",
        "type",
        "date",
        "notes",
        "custom",
        "as_of",
        "entity",
        "sources",
    ]
    .into_iter()
    .collect();

    // Path prefixes whose descendants are excluded by design. `custom` is a
    // typed extension bucket — its sub-fields are jurisdiction- or company-
    // specific and not rendered by the shared report templates.
    // Connected repositories are validation metadata.
    let excluded_prefixes: &[&str] = &["custom.", "connected_repos."];
    // Explicit leaf exclusions with justification.
    let excluded: std::collections::HashSet<&str> = [
        // `custom` at the top level is covered by the section-level test.
        "custom",
        // `config` on integrations is a connector-specific key-value bag —
        // its contents vary per integration and aren't rendered generically.
        "config",
        // `percentile` on integration field mappings is internal aggregation
        // config (the parameter for percentile-family aggregations); not part
        // of the rendered data surface.
        "percentile",
        // `entity_class` is an onboarding-only discriminator that
        // gates Layer 7 insights — it does not alter rendered entity
        // sections (a brand vs a legal-entity renders with the same shape).
        "entity_class",
        // `connected_repos` is the cross-repo PathRef registry at the
        // manifest level. Used by the validator's in-memory cache
        // only; not a rendered data surface.
        "connected_repos",
    ]
    .into_iter()
    .collect();

    // Schemas without full field-level coverage in the report templates.
    // Remove entries when the corresponding section covers every field.
    let deferred_render_slugs: std::collections::HashSet<&str> = [
        // Creator
        "channel",
        "audience-snapshot",
        "content-series",
        "video",
        "sponsorship",
        "revenue-stream",
        "digital-product",
        // privacy pillar
        "gdpr-dpia",
        "gdpr-processing-record",
        "gdpr-subject-request",
        "consent-record",
        "dpa",
        "subprocessor",
        "retention-schedule",
        // operations pillar
        "service-catalog-entry",
        "service-level-agreement",
        "sop",
        "runbook",
        "process-map",
        "incident",
        "change-request",
        "release-record",
        "api-endpoint",
        "feature-flag",
        // knowledge pillar
        "knowledge-artefact",
        "meeting-record",
        // sustainability pillar
        "emissions-inventory",
        "sustainability-disclosure",
        "supply-chain-due-diligence",
        // vendor management (under Operations)
        "vendor-risk-assessment",
        "vendor",
        // security / IT GRC (under Legal)
        "security-incident",
        "vulnerability",
        "penetration-test",
        "access-review",
        "audit-evidence",
        "software-bill-of-materials",
        "asset-inventory",
        // resilience (under Operations)
        "business-continuity-plan",
        "disaster-recovery-plan",
        // financials depth
        "accounting-period",
        "accrual-schedule",
        "cash-forecast",
        "cash-position",
        "coa",
        "consolidation",
        "intercompany",
        "journal",
        "operating-segment",
        "reconciliation",
        "scenario",
        "trial-balance",
        "year-end-form",
        // tax
        "tax-liability",
        "tax-profile",
        "tax-return",
        "statutory-contribution",
        // equity / funding depth
        "cap-table",
        "share-register",
        "round",
        "term-sheet",
        "ubo",
        "use-of-funds",
        "dividend-distribution",
        "equity-transaction",
        "option-plan",
        "convertible-instrument-doc",
        "investor-update",
        "investment-vehicle",
        // HR core
        "employment-contract",
        "payslip",
        "leave",
        "performance-review",
        "performance-review-cycle",
        "onboarding-plan",
        "workforce-entry",
        "compensation-history",
        "termination",
        // commercial
        "customer",
        "pricing-plan",
        // career / MCP
        "career-ladder",
        "mcp-server",
        "mcp-tool",
        // commercial / CRM
        "lead",
        "opportunity",
        "customer-health",
        "partnership-agreement",
        "content-asset",
        "ab-experiment",
        // legal extensions
        "compliance-obligation",
        "regulatory-filing",
        "intellectual-property",
        "insurance-policy",
        "litigation",
        "whistleblower-report",
        "policy-doc",
        "security-control",
        // HR extensions
        "benefit-plan",
        "engagement-survey",
        "job-requisition",
        "pay-equity-audit",
        "training-module",
        "training-completion",
        "works-council",
        // governance / entity
        "board-committee",
        "entity-lifecycle",
        // product depth
        "product-family",
        "product-identifier",
        "roadmap-initiative",
        // brand / metrics
        "brand-portfolio",
        "kpi-definition",
        // shareholder
        "shareholder",
        // finance extension
        "debt",
        "fixed-asset",
        // multi-document files
        "fx-rate-table",
        "fx-policy",
        "fx-exposure",
        "invoice-issued",
        "invoice-received",
        "bank-transaction",
        "skill",
        "skill-profile",
    ]
    .into_iter()
    .collect();

    let mut failures = Vec::new();

    for (slug, canonical_paths) in &canonical {
        if deferred_render_slugs.contains(slug.as_str()) {
            continue;
        }
        for field_path in canonical_paths {
            // The data-room register carries only connector family and binding
            // count. Raw settings and credential locations never reach Typst.
            if slug == "integration"
                && ["typed_config", "secret_bindings"]
                    .iter()
                    .any(|key| field_path == key || field_path.starts_with(&format!("{key}.")))
            {
                continue;
            }
            if excluded_prefixes
                .iter()
                .any(|p| field_path.starts_with(p) || field_path == &p[..p.len() - 1])
            {
                continue;
            }

            // Extract the leaf field name (last component after the last dot)
            let leaf = field_path.rsplit('.').next().unwrap_or(field_path);

            if excluded.contains(leaf) {
                continue;
            }
            if common_fields.contains(leaf) {
                continue;
            }

            if !template_fields.contains(leaf) {
                failures.push(format!("  {}: {} (leaf: {})", slug, field_path, leaf));
            }
        }
    }

    if !failures.is_empty() {
        panic!(
            "Schema fields not rendered in templates ({} fields):\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}

/// Verify extract_schema_paths handles $ref correctly.
#[test]
fn schema_ref_resolution() {
    let schema: serde_json::Value = {
        let mut root = serde_json::Map::new();
        root.insert("type".into(), "object".into());

        let mut addr_ref = serde_json::Map::new();
        addr_ref.insert("$ref".into(), "#/$defs/PostalAddress".into());

        let mut props = serde_json::Map::new();
        props.insert("address".into(), serde_json::Value::Object(addr_ref));
        root.insert("properties".into(), serde_json::Value::Object(props));

        let mut city = serde_json::Map::new();
        city.insert("type".into(), "string".into());
        let mut country = serde_json::Map::new();
        country.insert("type".into(), "string".into());

        let mut addr_props = serde_json::Map::new();
        addr_props.insert("city".into(), serde_json::Value::Object(city));
        addr_props.insert("country".into(), serde_json::Value::Object(country));

        let mut postal = serde_json::Map::new();
        postal.insert("type".into(), "object".into());
        postal.insert("properties".into(), serde_json::Value::Object(addr_props));

        let mut defs = serde_json::Map::new();
        defs.insert("PostalAddress".into(), serde_json::Value::Object(postal));
        root.insert("$defs".into(), serde_json::Value::Object(defs));

        serde_json::Value::Object(root)
    };
    let paths = coverage::extract_schema_paths(&schema);

    assert!(paths.contains("address.city"), "missing 'address.city'");
    assert!(
        paths.contains("address.country"),
        "missing 'address.country'"
    );
}
