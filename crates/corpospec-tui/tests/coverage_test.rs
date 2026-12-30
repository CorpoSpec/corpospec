use corpospec_types::aggregate::CompanyData;

/// The TUI DataBrowser serializes CompanyData to JSON and renders every field
/// as a navigable tree. This test verifies that CompanyData round-trips through
/// JSON with all expected top-level sections present.
#[test]
fn data_browser_serializes_all_sections() {
    // Minimal valid CompanyData JSON covering all required top-level keys.
    let json_str = r#"{
        "generated_at": "2024-01-01T00:00:00Z",
        "manifest": {
            "corpospec_version": "1.0.0",
            "company_id": "test-co",
            "created": "2024-01-01",
            "schema_version": "1.0.0",
            "pillars": []
        },
        "entities": [],
        "jurisdiction": {},
        "equity": { "stock_classes": [], "stakeholders": [] },
        "financials": { "models": [] },
        "people": { "team": [], "roles": [] },
        "products": [],
        "market": {},
        "metrics": [],
        "governance": { "decisions": [], "okrs": [] },
        "brand": {},
        "legal": { "contracts": [], "controls": [] },
        "integrations": []
    }"#;

    // Deserialize to verify the type accepts this shape.
    let data: CompanyData =
        serde_json::from_str(json_str).expect("CompanyData must deserialize from minimal JSON");

    // Re-serialize — this is exactly what the DataBrowser does.
    let json = serde_json::to_value(&data).expect("CompanyData must serialize to JSON");
    let map = json
        .as_object()
        .expect("CompanyData JSON must be an object");

    // These sections must always appear in the serialized output.
    let always_present = [
        "generated_at",
        "manifest",
        "entities",
        "jurisdiction",
        "equity",
        "financials",
        "people",
        "products",
        "market",
        "metrics",
        "governance",
        "brand",
        "legal",
        "integrations",
    ];

    let mut missing: Vec<&str> = Vec::new();
    for section in &always_present {
        if !map.contains_key(*section) {
            missing.push(section);
        }
    }

    if !missing.is_empty() {
        panic!(
            "CompanyData JSON missing top-level sections: {}.\n\
             The TUI DataBrowser renders all JSON keys, so any missing section \
             means incomplete TUI coverage.",
            missing.join(", ")
        );
    }
}
