//! Bounded return edges on an otherwise acyclic, fully checked process.

use super::{
    BTreeMap, BTreeSet, Enabled, History, Kind, ProcessMap, ReplayError, Step, Transition, parallel,
};
use ReplayError::Map;
use corpospec_types::process_map::ProcessFlow;

/// Number of traversals of a return edge across the entire history.
#[derive(Debug, PartialEq, Eq)]
pub struct Rework<'a> {
    pub flow: &'a str,
    pub limit: u8,
    pub used: u8,
}

/// Version 3 returns the complete ordered trace and counters sorted by flow ID.
#[derive(Debug, PartialEq, Eq)]
pub struct ReplayV3<'a> {
    pub trace: Vec<Transition<'a>>,
    pub next: Vec<Enabled<'a>>,
    pub end: Option<&'a str>,
    pub rework: Vec<Rework<'a>>,
}

/// Check bounded, evidence-backed returns in version 3. Limits come from the
/// approved map. A history cannot raise them or reuse evidence.
pub fn replay_v3<'a>(
    map: &'a ProcessMap,
    history: &History<'a>,
) -> Result<ReplayV3<'a>, ReplayError> {
    if !super::valid_ref(&map.owner) || !map.owner.0.starts_with("people/team/") {
        return Err(Map(
            "Assign the process to a local person under people/team/.",
        ));
    }
    if map.nodes.len() > 2048 || map.flows.len() > 8192 {
        return Err(Map("Version 3 allows up to 2,048 nodes and 8,192 flows."));
    }
    if history.events.len() > 8192 {
        return Err(ReplayError::Event {
            ordinal: 8193,
            reason: "Version 3 allows up to 8,192 events.",
        });
    }
    parallel::evaluate(map, history, 3)
}

// Retain each return separately until the ordinary forward graph has passed
// the reachability, cycle and branch checks.
#[derive(Default)]
pub(super) struct Returns<'a>(BTreeMap<&'a str, (&'a ProcessFlow, u8)>);

impl<'a> Returns<'a> {
    pub(super) fn take(&mut self, edge: &'a ProcessFlow) -> Result<bool, ReplayError> {
        let Some(condition) = edge
            .condition
            .as_deref()
            .filter(|s| s.starts_with("corpospec.rework"))
        else {
            return Ok(false);
        };
        let limit = condition
            .strip_prefix("corpospec.rework/v1:")
            .filter(|s| {
                !s.starts_with('0') && s.len() <= 2 && s.bytes().all(|c| c.is_ascii_digit())
            })
            .and_then(|s| s.parse::<u8>().ok())
            .filter(|n| (1..=16).contains(n))
            .ok_or(Map("Use corpospec.rework/v1:N with N between 1 and 16."))?;
        if self.0.len() >= 32 || self.0.insert(&edge.from, (edge, limit)).is_some() {
            return Err(Map("Use at most 32 returns and one per exclusive gateway."));
        }
        Ok(true)
    }

    pub(super) fn contains(&self, node: &str) -> bool {
        self.0.contains_key(node)
    }

    pub(super) fn attach(
        self,
        start: &str,
        steps: &mut BTreeMap<&'a str, Step<'a>>,
        branches: &BTreeMap<&str, parallel::Scope<'_>>,
    ) -> Result<BTreeMap<&'a str, Rework<'a>>, ReplayError> {
        // Test every edge before installing any. An earlier return must never
        // change the reachability proof for a later one.
        for (&source, &(edge, _)) in &self.0 {
            let target = edge.to.as_str();
            let step = steps.get(target).ok_or(Map("Unknown return target."))?;
            if !matches!(
                step.kind,
                Kind::ManualTask | Kind::UserTask | Kind::ServiceTask | Kind::BusinessRuleTask
            ) || branches.get(source) != branches.get(target)
            {
                return Err(Map("Return to a task in the same parallel branch."));
            }
            // Removing the target must disconnect the gateway from the start.
            // This excludes sideways jumps into optional or unvisited work.
            let mut queue = vec![start];
            let mut seen = BTreeSet::new();
            while let Some(node) = queue.pop() {
                if node == target || !seen.insert(node) {
                    continue;
                }
                if node == source {
                    return Err(Map(
                        "Every route to the gateway must pass its return target.",
                    ));
                }
                queue.extend(steps[node].outgoing.values().copied());
            }
        }
        let mut counters = BTreeMap::new();
        for (source, (edge, limit)) in self.0 {
            steps
                .get_mut(source)
                .ok_or(Map("Unknown return source."))?
                .outgoing
                .insert(&edge.id, &edge.to);
            let flow = edge.id.as_str();
            counters.insert(
                flow,
                Rework {
                    flow,
                    limit,
                    used: 0,
                },
            );
        }
        Ok(counters)
    }
}
