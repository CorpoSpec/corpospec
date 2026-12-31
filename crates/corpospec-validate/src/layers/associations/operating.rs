//! Optional, explicit evidence for register entries and direct consolidation stakes.
//! No links are inferred from company names, dates or matching percentages.
use super::{BTreeMap, Record, Value, meaningful, rows};
use crate::layers::commerce::decimal;

// Historical references elsewhere can name a different repository. These
// relationships require one unambiguous record here, even at the entity end.
struct Local<'a>(BTreeMap<&'a str, Option<Record<'a>>>);
impl<'a> Local<'a> {
    fn new(records: &[Record<'a>]) -> Self {
        let mut names = BTreeMap::new();
        for r in records {
            let path = r.path.rsplit_once('.').map(|(stem, _)| stem);
            let id = r.value["id"].as_str().filter(|s| Some(*s) != path);
            for name in path.into_iter().chain(id) {
                names
                    .entry(name)
                    .and_modify(|r| *r = None)
                    .or_insert(Some(*r));
            }
        }
        Self(names)
    }
    fn target(&self, reference: &Value, slug: &str) -> Option<&'a Value> {
        let key = reference.as_str().filter(|s| !s.contains(':'))?;
        let r = self.0.get(key).copied().flatten()?;
        (r.slug == slug).then_some(r.value)
    }

    fn incorporation(&self, profile: &Value) -> bool {
        let register = &profile["handelsregister"];
        let Some(filing) = self.target(&register["incorporation_filing"], "regulatory-filing")
        else {
            return false;
        };
        let Some(entity) = self.target(&profile["entity"], "entity") else {
            return false;
        };
        self.target(&filing["entity"], "entity")
            .is_some_and(|other| std::ptr::eq(entity, other))
            && entity["jurisdiction"] == "DE"
            && filing["jurisdiction"] == "DE"
            && filing["registry"] == "de_handelsregister"
            && filing["kind"] == "incorporation"
            && filing["status"] == "approved"
            && meaningful(&filing["artefact_ref"])
            && meaningful(&register["number"])
            && register["number"] == filing["accession_number"]
            && (entity["registration_number"].is_null()
                || register["number"] == entity["registration_number"])
            && register["first_registration"].is_string()
            && register["first_registration"] == filing["effective_on"]
    }

    fn direct(&self, parent: &Value, member: &Value, subsidiary: &Value) -> bool {
        let Some(link) = self.target(&member["direct_ownership"], "ownership-link") else {
            return false;
        };
        let Some(first) = member["inclusion_date"].as_str() else {
            return false;
        };
        let Some(bps) = link["economic_bps"].as_u64().filter(|n| *n <= 10_000) else {
            return false;
        };
        !std::ptr::eq(parent, subsidiary)
            && self
                .target(&link["entity"], "entity")
                .is_some_and(|e| std::ptr::eq(e, subsidiary))
            && self
                .target(&link["holder"], "entity")
                .is_some_and(|e| std::ptr::eq(e, parent))
            && link["effective_from"]
                .as_str()
                .is_some_and(|start| start <= first)
            && link["effective_through"]
                .as_str()
                .is_none_or(|end| first <= end)
            && (member["minority_interest_pct"].is_null()
                || decimal(&member["minority_interest_pct"], 100) == Some(i128::from(10_000 - bps)))
    }

    fn scope(&self, group: &Value) -> bool {
        let Some(parent) = self.target(&group["parent"], "entity") else {
            return false;
        };
        let mut periods = Vec::new();
        for member in rows(&group["members"]) {
            let linked = !member["direct_ownership"].is_null();
            let Some(subsidiary) = self.target(&member["entity"], "entity") else {
                if linked {
                    return false;
                }
                continue; // Leave unrelated external members alone.
            };
            let Some(start) = member["inclusion_date"].as_str() else {
                return false;
            };
            // An open interval extends past every ISO calendar date.
            let end = member["exclusion_date"].as_str().unwrap_or("~");
            if linked && (end <= start || !self.direct(parent, member, subsidiary)) {
                return false;
            }
            periods.push((subsidiary["id"].as_str(), start, end, linked));
        }
        // Exclusion is the first day outside this scope. Reject a simultaneous
        // second membership (even by alias) if either interval cites a stake.
        periods.sort_unstable();
        let mut previous = None;
        let (mut last, mut linked_until) = ("", "");
        for (entity, start, end, linked) in periods {
            if previous != entity {
                (last, linked_until) = ("", "");
                previous = entity;
            }
            if start < linked_until || (linked && start < last) {
                return false;
            }
            last = last.max(end);
            if linked {
                linked_until = end;
            }
        }
        true
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let mut local = None;
    for r in records {
        let issue = match r.slug {
            "jurisdiction-de" if !r.value["handelsregister"]["incorporation_filing"].is_null() => {
                let index = local.get_or_insert_with(|| Local::new(records));
                (!index.incorporation(r.value)).then_some(
                    "link the same German entity's approved incorporation filing, register number and effective date",
                )
            }
            "consolidation"
                if rows(&r.value["members"])
                    .iter()
                    .any(|m| !m["direct_ownership"].is_null()) =>
            {
                let index = local.get_or_insert_with(|| Local::new(records));
                (!index.scope(r.value)).then_some(
                    "check direct ownership at inclusion, the parent and member, minority percentage and overlapping memberships",
                )
            }
            _ => None,
        };
        if let Some(message) = issue {
            errors.push(format!("Layer 4: {} {message}.", r.path));
        }
    }
}
