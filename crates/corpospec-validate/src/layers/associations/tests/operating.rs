use super::*;

fn parties() -> Vec<Row> {
    vec![
        (
            "entity",
            "entity/company.yaml",
            json!({"id":"entity/parent","jurisdiction":"US"}),
        ),
        (
            "entity",
            "entity/company-de.yaml",
            json!({"id":"entity/member","jurisdiction":"DE","registration_number":"HRB EXAMPLE"}),
        ),
    ]
}

#[test]
fn incorporation_links_use_the_approved_entry_not_an_application_or_other_company() {
    let mut docs = parties();
    docs.extend([
        ("regulatory-filing","legal/regulatory-filings/registration.yaml",json!({
            "id":"legal/regulatory-filings/berlin","entity":"entity/company-de",
            "jurisdiction":"DE","registry":"de_handelsregister","kind":"incorporation",
            "filed_on":"2025-08-21","effective_on":"2025-09-18","status":"approved",
            "artefact_ref":"files/form","accession_number":"HRB EXAMPLE"
        })),
        ("jurisdiction-de","entity/jurisdiction/de.yaml",json!({
            "id":"entity/jurisdiction/de","entity":"entity/member",
            "handelsregister":{"court":"Example Court","number":"HRB EXAMPLE","first_registration":"2025-09-18",
            "incorporation_filing":"legal/regulatory-filings/registration"}
        })),
    ]);
    assert!(issues(&docs).is_empty());
    for (i, key, value) in [
        (2, "/entity", json!("entity/company")),
        (2, "/jurisdiction", json!("US")),
        (2, "/registry", json!("other")),
        (2, "/kind", json!("annual_return")),
        (2, "/status", json!("submitted")),
        (2, "/accession_number", json!("HRB DIFFERENT")),
        (2, "/effective_on", json!("2025-08-21")),
        (2, "/effective_on", Value::Null),
        (3, "/handelsregister/first_registration", Value::Null),
        (
            3,
            "/handelsregister/incorporation_filing",
            json!("entity/member"),
        ),
        (
            3,
            "/handelsregister/incorporation_filing",
            json!("remote:legal/regulatory-filings/entry"),
        ),
        (1, "/registration_number", json!("HRB OTHER")),
    ] {
        mutate(&docs, i, key, value, "incorporation");
    }
    let mut shadow = docs.clone();
    let mut second = docs[2].2.clone();
    second["id"] = json!("legal/regulatory-filings/registration");
    shadow.push((
        "regulatory-filing",
        "legal/regulatory-filings/second.yaml",
        second,
    ));
    assert!(
        !issues(&shadow).is_empty(),
        "reject a second filing shadowing a filename"
    );
    docs[3].2["handelsregister"]
        .as_object_mut()
        .unwrap()
        .remove("incorporation_filing");
    docs.remove(2);
    assert!(issues(&docs).is_empty());
}

#[test]
fn consolidation_links_aggregate_direct_rights_on_the_inclusion_day() {
    let mut docs = parties();
    docs.extend([
        ("ownership-link","entity/ownership/holding.yaml",json!({
            "id":"entity/ownership/holding","entity":"entity/member","holder":"entity/company",
            "economic_bps":6250,"voting_bps":8000,"effective_from":"2025-09-18","effective_through":"2026-03-31"
        })),
        ("consolidation","financials/consolidations/group.yaml",json!({
            "parent":"entity/parent","members":[{"entity":"entity/company-de","inclusion_date":"2025-09-18",
            "method":"full","minority_interest_pct":37.5,"direct_ownership":"entity/ownership/holding"}]
        })),
    ]);
    assert!(issues(&docs).is_empty());
    for (i, key, value) in [
        (2, "/entity", json!("entity/parent")),
        (2, "/holder", json!("entity/company-de")),
        (2, "/economic_bps", json!(6249)),
        (2, "/effective_from", json!("2025-09-19")),
        (3, "/members/0/inclusion_date", json!("2026-04-01")),
        (3, "/members/0/direct_ownership", json!("entity/parent")),
        (
            3,
            "/members/0/direct_ownership",
            json!("remote:entity/ownership/holding"),
        ),
        (3, "/members/0/minority_interest_pct", json!(20)),
        (3, "/members/0/minority_interest_pct", json!(37.501)),
        (3, "/parent", json!("entity/member")),
    ] {
        mutate(&docs, i, key, value, "ownership");
    }
    docs[3].2["members"][0]["inclusion_date"] = json!("2026-03-31");
    assert!(
        issues(&docs).is_empty(),
        "last day of the interest is inclusive"
    );
    let mut other = docs[3].2["members"][0].clone();
    other["entity"] = json!("entity/member");
    other.as_object_mut().unwrap().remove("direct_ownership");
    docs[3].2["members"].as_array_mut().unwrap().push(other);
    assert!(!issues(&docs).is_empty(), "overlapping aliases");
    docs[3].2["members"][0]["exclusion_date"] = json!("2026-04-01");
    docs[3].2["members"][1]["inclusion_date"] = json!("2026-04-01");
    assert!(
        issues(&docs).is_empty(),
        "a new interval may follow the removal day"
    );
    docs[3].2["members"][0]
        .as_object_mut()
        .unwrap()
        .remove("direct_ownership");
    docs.remove(2);
    assert!(
        issues(&docs).is_empty(),
        "the old unlinked scope remains readable"
    );
}
