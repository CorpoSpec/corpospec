//! Evidence links on records predating the operating model.
//! Legacy references retain their external-repository semantics.
use super::{foundation::Record, organization::Index};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod operating;

pub(super) fn local_link(slug: &str, path: &str) -> bool {
    if matches!(slug, "jurisdiction-de" | "consolidation") {
        return matches!(
            (slug, path.rsplit('.').next()),
            ("jurisdiction-de", Some("incorporation_filing"))
                | ("consolidation", Some("direct_ownership"))
        );
    }
    let field = path.split(['[', '.']).next().unwrap_or_default();
    matches!(
        (slug, field),
        ("manifest", "operating_model")
            | ("entity-lifecycle", "entity" | "corrects" | "counterparty")
            | ("option-plan", "pool_decision")
            | (
                "brand-foundation",
                "colors_ref" | "typography_ref" | "logo_ref" | "iconography_ref" | "voice_ref"
            )
            | (
                "legal-action-item",
                "entity" | "owner" | "filing" | "depends_on"
            )
            | ("tax-profile", "contribution_schedules")
            | ("market-sizing", "icps")
            | ("gtm-strategy", "market_sizing" | "competitive_landscape")
            | ("lead", "converted_opportunity")
            | ("customer-health", "trend_snapshots")
            | ("cohort", "product")
            | ("training-completion", "person" | "module")
            | ("financial-model", "revenue_breakdown")
            | (
                "sustainability-disclosure",
                "entity" | "emission_inventory_refs"
            )
            | ("emissions-inventory", "entity")
    )
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn meaningful(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.chars().any(char::is_alphanumeric) && !s.chars().any(char::is_control))
}

// Validate the splits described in the register. No payroll liability or
// legal applicability follows from a rate being available to an employer.
fn coherent_rate(v: &Value) -> bool {
    let Some(rate) = v["rate_pct"].as_f64() else {
        return false;
    };
    let floor = v["lower_threshold"].as_f64().unwrap_or_default();
    let share = v["employer_share_pct"].as_f64();
    (0.0..=100.0).contains(&rate)
        && floor >= 0.0
        && v["annual_cap"].as_f64().is_none_or(|cap| cap >= floor)
        && meaningful(&v["statutory_basis"])
        && match v["bearer"].as_str() {
            Some("employer") => share.is_none_or(|s| s == rate),
            Some("employee") => share.is_none_or(|s| s == 0.0),
            Some("shared") => share.is_none_or(|s| (0.0..=rate).contains(&s)),
            _ => false,
        }
}

fn regional_scope(v: &Value) -> bool {
    let Some(country) = v["jurisdiction"].as_str() else {
        return false;
    };
    let Some(kind) = v["kind"].as_str() else {
        return false;
    };
    let origin = match kind.split_once('_').map(|(prefix, _)| prefix) {
        Some("de") => "DE",
        Some("us") => "US",
        Some("uk") => "GB",
        _ => return false,
    };
    country == origin
        && (v["subdivision"].is_null()
            || v["subdivision"]
                .as_str()
                .and_then(|code| code.split_once('-'))
                .is_some_and(|(prefix, sub)| {
                    prefix == country
                        && (1..=3).contains(&sub.len())
                        && sub
                            .bytes()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                }))
}

fn schedule_error<'a>(s: &'a Value, index: &Index<'a>) -> Option<&'static str> {
    let rules = rows(&s["rules"]);
    if index.target(s, "employer", "entity").is_none()
        || !s["effective_year"]
            .as_i64()
            .is_some_and(|year| (1..=9999).contains(&year))
        || rules.is_empty()
    {
        return Some("supply a local employer, calendar year and at least one rule");
    }
    let mut ids = BTreeSet::new();
    let mut scopes: BTreeMap<&str, BTreeSet<Option<&str>>> = BTreeMap::new();
    for rule in rules {
        let Some(rate) = index.by_ref(rule, "statutory-contribution") else {
            return Some("list only local statutory contribution rules");
        };
        if !ids.insert(index.identity(rule)) {
            return Some("list each contribution rule once, including aliases");
        }
        if ["jurisdiction", "assessment_currency", "effective_year"]
            .iter()
            .any(|k| rate[*k] != s[*k])
        {
            return Some(
                "match the jurisdiction, assessment currency and year of every listed rule",
            );
        }
        if !regional_scope(rate) {
            return Some("match the statutory kind and any subdivision to the jurisdiction");
        }
        let group = scopes
            .entry(rate["kind"].as_str().unwrap_or_default())
            .or_default();
        let region = rate["subdivision"].as_str();
        if group.contains(&None) || (region.is_none() && !group.is_empty()) || !group.insert(region)
        {
            return Some("use one rule per kind or distinguish non-overlapping subdivisions");
        }
        if !coherent_rate(rate) {
            return Some(
                "check the contribution share, bearer, assessment limits and stated basis",
            );
        }
    }
    None
}

// Build the graph from the declared identity of each prerequisite, never
// its spelling in a particular dependency list.
fn action<'a>(v: &'a Value, index: &Index<'a>, fail: &mut impl FnMut(&str)) -> BTreeSet<&'a str> {
    let mut dependencies = BTreeSet::new();
    let done = v["status"] == "done";
    let related = !v["filing"].is_null() || !rows(&v["depends_on"]).is_empty();
    if (related || !v["entity"].is_null()) && index.target(v, "entity", "entity").is_none() {
        fail("identify the local entity before attaching a filing or prerequisite");
    }
    if !v["entity"].is_null()
        && !v["custom"]["entity"].is_null()
        && !index.same_entity(v, &v["custom"])
    {
        fail("resolve conflicting entity assignments in the action and its extensions");
    }
    if !v["owner"].is_null() && index.target(v, "owner", "person").is_none() {
        fail("assign the action to a local person");
    }
    if !v["filing"].is_null() {
        match index.target(v, "filing", "regulatory-filing") {
            Some(filing) if index.same_entity(v, filing) => {
                if done
                    && !(matches!(filing["status"].as_str(), Some("acknowledged" | "approved"))
                        && meaningful(&filing["artefact_ref"])
                        && (meaningful(&filing["acknowledgement_ref"])
                            || meaningful(&filing["accession_number"])))
                {
                    fail(
                        "a completed filing action needs an acknowledged or approved filing with a receipt or accession number",
                    );
                }
            }
            _ => fail("link a filing from the same entity"),
        }
    }
    for key in rows(&v["depends_on"]) {
        let Some(prior) = index.by_ref(key, "legal-action-item") else {
            fail("link local prerequisite actions");
            continue;
        };
        if !index.same_entity(v, prior) {
            fail("prerequisites must belong to the same entity");
        }
        if done && prior["status"] != "done" {
            fail("finish the prerequisites before closing this action");
        }
        if !dependencies.insert(index.identity(key)) {
            fail("list each prerequisite only once, including aliases");
        }
    }
    dependencies
}

// Iterative elimination lets even a very long chain be checked without
// recursion. Only a cycle can leave a nonempty graph with no source.
fn cycle(graph: &BTreeMap<&str, BTreeSet<&str>>) -> bool {
    let mut degree: BTreeMap<_, usize> = graph.keys().map(|&id| (id, 0)).collect();
    for &target in graph.values().flatten() {
        if let Some(n) = degree.get_mut(target) {
            *n += 1;
        }
    }
    let mut pending: Vec<_> = degree
        .iter()
        .filter_map(|(&k, &n)| (n == 0).then_some(k))
        .collect();
    let mut visited = 0;
    while let Some(node) = pending.pop() {
        visited += 1;
        for &target in &graph[node] {
            if let Some(n) = degree.get_mut(target) {
                *n -= 1;
                if *n == 0 {
                    pending.push(target);
                }
            }
        }
    }
    visited != graph.len()
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    operating::validate(records, errors);
    let mut graph = BTreeMap::new();
    let mut schedules = BTreeSet::new();
    for r in records {
        let v = r.value;
        let mut fail = |why: &str| errors.push(format!("Layer 4: {} {why}.", r.path));
        match r.slug {
            "statutory-contribution" if !v["subdivision"].is_null() && !regional_scope(v) => {
                fail("the subdivision must belong to the contribution jurisdiction");
            }
            "legal-action-item" => {
                let edges = action(v, &index, &mut fail);
                if let Some(id) = v["id"].as_str() {
                    graph.insert(id, edges);
                }
            }
            "tax-profile" => {
                for (i, s) in rows(&v["contribution_schedules"]).iter().enumerate() {
                    if let Some(why) = schedule_error(s, &index) {
                        fail(&format!("contribution_schedules[{i}] {why}"));
                    } else if !schedules.insert((
                        index.canonical(s, "employer"),
                        s["jurisdiction"].as_str(),
                        s["assessment_currency"].as_str(),
                        s["effective_year"].as_i64(),
                    )) {
                        fail(
                            "declare one contribution schedule per employer, jurisdiction, currency and year",
                        );
                    }
                }
            }
            "brand-portfolio" => {
                if let Some(foundation) = index.target(v, "foundation_ref", "brand-foundation")
                    && !v["voice_ref"].is_null()
                    && !foundation["voice_ref"].is_null()
                    && index.canonical(v, "voice_ref") != index.canonical(foundation, "voice_ref")
                {
                    fail("the brand portfolio and its foundation select different voices");
                }
            }
            _ => {}
        }
    }
    if cycle(&graph) {
        errors.push("Layer 4: legal/action-items contains a dependency cycle. Remove any self-dependency or circular chain.".into());
    }
}

#[cfg(test)]
mod tests {
    mod operating;
    use super::*;
    use crate::layers::layer3_cross_references;
    use serde_json::json;
    use std::path::Path;

    type Row = (&'static str, &'static str, Value);
    fn issues(rows: &[Row]) -> Vec<String> {
        let records = rows
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect::<Vec<_>>();
        let mut errors = vec![];
        validate(&records, &mut errors);
        errors
    }

    fn mutate(rows: &[Row], i: usize, key: &str, value: Value, needle: &str) {
        let mut docs = rows.to_vec();
        let pointer = docs[i].2.pointer_mut(key).unwrap();
        *pointer = value;
        let errors = issues(&docs);
        assert!(
            errors.iter().any(|e| e.contains(needle)),
            "{key}: {errors:?}"
        );
    }

    #[test]
    fn closing_an_action_requires_same_entity_proof_and_completed_prerequisites() {
        let docs = [
            (
                "entity",
                "entity/company.yaml",
                json!({"id":"entity/parent"}),
            ),
            ("entity", "entity/other.yaml", json!({"id":"entity/other"})),
            (
                "person",
                "people/team/owner.yaml",
                json!({"id":"people/team/owner"}),
            ),
            (
                "regulatory-filing",
                "legal/regulatory-filings/registration.yaml",
                json!({
                    "id":"legal/regulatory-filings/entry","entity":"entity/parent","status":"approved",
                    "artefact_ref":"files/form","accession_number":"REF-26"
                }),
            ),
            (
                "legal-action-item",
                "legal/action-items/create.yaml",
                json!({
                    "id":"legal/action-items/form","status":"done",
                    "entity":"entity/company","owner":"people/team/owner","filing":"legal/regulatory-filings/entry",
                    "depends_on":[],"custom":{"entity":"entity/parent"}
                }),
            ),
            (
                "legal-action-item",
                "legal/action-items/start.yaml",
                json!({
                    "id":"legal/action-items/start","status":"done","entity":"entity/parent",
                    "depends_on":["legal/action-items/create"]
                }),
            ),
        ];
        assert!(issues(&docs).is_empty());
        for (i, key, v, why) in [
            (3, "/entity", json!("entity/other"), "same entity"),
            (3, "/status", json!("submitted"), "acknowledged"),
            (3, "/accession_number", json!("  "), "receipt"),
            (3, "/artefact_ref", json!(""), "receipt"),
            (
                4,
                "/depends_on",
                json!(["legal/action-items/start"]),
                "cycle",
            ),
            (
                4,
                "/depends_on",
                json!(["legal/action-items/create"]),
                "cycle",
            ),
            (4, "/status", json!("deferred"), "finish"),
            (4, "/custom/entity", json!("entity/other"), "conflicting"),
            (4, "/owner", json!("entity/company"), "person"),
            (5, "/entity", Value::Null, "entity"),
            (5, "/entity", json!("entity/other"), "same entity"),
            (
                5,
                "/depends_on",
                json!(["legal/action-items/form", "legal/action-items/create"]),
                "once",
            ),
        ] {
            mutate(&docs, i, key, v, why);
        }
        let mut receipt = docs.clone();
        receipt[3].2["status"] = json!("acknowledged");
        receipt[3].2["accession_number"] = Value::Null;
        receipt[3].2["acknowledgement_ref"] = json!("files/receipt");
        assert!(issues(&receipt).is_empty());
    }

    #[test]
    fn long_dependency_chains_are_iterative() {
        let names: Vec<_> = (0..10000).map(|i| i.to_string()).collect();
        let mut graph: BTreeMap<_, _> = names
            .windows(2)
            .map(|pair| (pair[0].as_str(), BTreeSet::from([pair[1].as_str()])))
            .collect();
        let end = names.last().unwrap().as_str();
        graph.insert(end, BTreeSet::new());
        assert!(!cycle(&graph));
        graph.insert(end, BTreeSet::from(["2"]));
        assert!(cycle(&graph));
    }

    #[test]
    fn rate_libraries_are_scoped_and_do_not_apply_twice_through_aliases() {
        let s = json!({"employer":"entity/company","jurisdiction":"US","assessment_currency":"USD","effective_year":2026,"rules":["financials/tax/statutory/fica"]});
        let docs = [
            ("entity", "entity/company.yaml", json!({"id":"entity/main"})),
            (
                "statutory-contribution",
                "financials/tax/statutory/fica.yaml",
                json!({
                    "id":"financials/tax/statutory/us","kind":"us_suta","effective_year":2026,"jurisdiction":"US","assessment_currency":"USD",
                    "annual_cap":10000,"lower_threshold":100,"statutory_basis":"demo","rate_pct":6,"employer_share_pct":3,"bearer":"shared"
                }),
            ),
            (
                "tax-profile",
                "financials/tax/profile.yaml",
                json!({"contribution_schedules":[s]}),
            ),
        ];
        assert!(issues(&docs).is_empty());
        let mut split = docs.to_vec();
        let mut second = docs[1].2.clone();
        second["id"] = json!("financials/tax/statutory/second");
        second["rate_pct"] = json!(7);
        split.push((
            "statutory-contribution",
            "financials/tax/statutory/second.yaml",
            second,
        ));
        split[2].2["contribution_schedules"][0]["rules"] = json!([
            "financials/tax/statutory/us",
            "financials/tax/statutory/second"
        ]);
        assert!(
            issues(&split)
                .iter()
                .any(|e| e.contains("one rule per kind"))
        );
        split[1].2["subdivision"] = json!("US-CA");
        assert!(!issues(&split).is_empty());
        split[3].2["subdivision"] = json!("US-NV");
        assert!(issues(&split).is_empty());
        mutate(
            &split,
            3,
            "/subdivision",
            json!("US-CA"),
            "one rule per kind",
        );
        mutate(&split, 1, "/subdivision", json!("DE-BE"), "subdivision");
        mutate(&split, 1, "/kind", json!("de_rv"), "statutory kind");
        let mut alias = s.clone();
        alias["employer"] = json!("entity/main");
        for (i, key, v, why) in [
            (1, "/assessment_currency", json!("CAD"), "match"),
            (1, "/jurisdiction", json!("DE"), "match"),
            (1, "/effective_year", json!(2025), "match"),
            (1, "/employer_share_pct", json!(6.01), "share"),
            (1, "/rate_pct", json!(101), "share"),
            (1, "/lower_threshold", json!(-1), "limits"),
            (1, "/annual_cap", json!(90), "limits"),
            (1, "/bearer", json!("employee"), "bearer"),
            (1, "/bearer", json!("employer"), "bearer"),
            (
                2,
                "/contribution_schedules/0/employer",
                json!("entity/hidden"),
                "local",
            ),
            (2, "/contribution_schedules/0/rules", json!([]), "at least"),
            (
                2,
                "/contribution_schedules/0/rules",
                json!(["entity/main"]),
                "statutory",
            ),
            (
                2,
                "/contribution_schedules/0/rules",
                json!([
                    "financials/tax/statutory/us",
                    "financials/tax/statutory/fica"
                ]),
                "once",
            ),
            (
                2,
                "/contribution_schedules",
                json!([s, alias]),
                "one contribution",
            ),
        ] {
            mutate(&docs, i, key, v, why);
        }
        for (bearer, share) in [
            ("shared", Value::Null),
            ("employee", json!(0)),
            ("employer", json!(6)),
        ] {
            let mut ok = docs.clone();
            ok[1].2["bearer"] = json!(bearer);
            ok[1].2["employer_share_pct"] = share;
            assert!(issues(&ok).is_empty());
        }
    }

    #[test]
    fn a_brand_cannot_select_two_different_default_voices() {
        let docs = [
            (
                "brand-foundation",
                "brand/foundation.yaml",
                json!({"id":"brand/foundation","voice_ref":"brand/voice"}),
            ),
            (
                "brand-voice",
                "brand/voice.yaml",
                json!({"id":"brand/voices/main"}),
            ),
            (
                "brand-portfolio",
                "brand/portfolio/main.yaml",
                json!({"foundation_ref":"brand/foundation","voice_ref":"brand/voices/main"}),
            ),
        ];
        assert!(issues(&docs).is_empty());
        mutate(
            &docs,
            2,
            "/voice_ref",
            json!("brand/voices/other"),
            "different voices",
        );
    }

    #[test]
    fn new_evidence_links_are_local_and_unambiguous_without_restricting_extensions() {
        let root = Path::new("examples");
        let records = [
            (
                "manifest.yaml",
                json!({"operating_model":"governance/model"}),
            ),
            ("governance/model.yaml", json!({"id":"governance/model"})),
            (
                "brand/foundation.yaml",
                json!({"colors_ref":"brand/colors"}),
            ),
            ("brand/colors.yaml", json!({"id":"brand/colors"})),
            (
                "financials/tax/profile.yaml",
                json!({"contribution_schedules":[{"rules":["financials/tax/statutory/us"]}]}),
            ),
            (
                "financials/tax/statutory/us.yaml",
                json!({"id":"financials/tax/statutory/us"}),
            ),
            (
                "legal/action-items/one.yaml",
                json!({"depends_on":["legal/action-items/two"]}),
            ),
            (
                "legal/action-items/two.yaml",
                json!({"id":"legal/action-items/two"}),
            ),
            (
                "commercial/leads/enquiry.yaml",
                json!({"converted_opportunity":"commercial/opportunities/hall"}),
            ),
            (
                "commercial/opportunities/hall.yaml",
                json!({"id":"commercial/opportunities/hall","account":"partner:market/buyer"}),
            ),
            (
                "commercial/health/latest.yaml",
                json!({"customer":"partner:market/buyer", "trend_snapshots":["commercial/health/first"]}),
            ),
            (
                "commercial/health/first.yaml",
                json!({"id":"commercial/health/first","customer":"partner:market/buyer"}),
            ),
        ]
        .into_iter()
        .map(|(p, v)| (root.join(p), v))
        .collect::<Vec<_>>();
        let (errors, _) = layer3_cross_references(&records, root);
        assert!(errors.is_empty(), "{errors:?}");
        for (i, key) in [
            (0, "/operating_model"),
            (2, "/colors_ref"),
            (4, "/contribution_schedules/0/rules/0"),
            (6, "/depends_on/0"),
            (8, "/converted_opportunity"),
            (10, "/trend_snapshots/0"),
        ] {
            let mut changed = records.clone();
            *changed[i].1.pointer_mut(key).unwrap() = json!("other:entity/company");
            let (errors, _) = layer3_cross_references(&changed, root);
            assert!(
                errors
                    .iter()
                    .any(|e| e.contains("unambiguous local record")),
                "{key} {errors:?}"
            );
            changed = records.clone();
            changed[i + 1].1["id"] = json!("company/alias");
            changed.push((
                root.join("notes/local.yaml"),
                json!({"id":records[i+1].1["id"]}),
            ));
            let (errors, _) = layer3_cross_references(&changed, root);
            assert!(
                errors
                    .iter()
                    .any(|e| e.contains("unambiguous local record")),
                "{key} {errors:?}"
            );
        }
        let legacy = [
            (
                "legal-action-item",
                "legal/action-items/legacy.yaml",
                json!({"status":"done","custom":{"entity":"external"}}),
            ),
            ("tax-profile", "financials/tax/profile.yaml", json!({})),
        ];
        assert!(issues(&legacy).is_empty());
    }
}
