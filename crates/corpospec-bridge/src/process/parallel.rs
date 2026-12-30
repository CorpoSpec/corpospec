//! Pair forks and joins on forward paths, then replay each visit.

use super::{
    BTreeMap, BTreeSet, History, Kind, PathRef, ProcessMap, ReplayError, ReplayV3, Step,
    Transition, graph, valid_ref,
};
use ReplayError::Map;

/// One enabled observation, with sorted choices at exclusive gateways.
#[derive(Debug, PartialEq, Eq)]
pub struct Enabled<'a> {
    pub node: &'a str,
    pub role: &'a PathRef,
    pub flows: Vec<&'a str>,
}

/// Version 2 exposes the entire set of enabled observations in node ID order.
#[derive(Debug, PartialEq, Eq)]
pub struct ReplayV2<'a> {
    pub trace: Vec<Transition<'a>>,
    pub next: Vec<Enabled<'a>>,
    pub end: Option<&'a str>,
}

/// Replay version 2 observations. Parallel gateways activate automatically.
/// A partial history can expose several next steps but cannot cross a join.
pub fn replay_v2<'a>(
    map: &'a ProcessMap,
    history: &History<'a>,
) -> Result<ReplayV2<'a>, ReplayError> {
    let ReplayV3 {
        trace, next, end, ..
    } = evaluate(map, history, 2)?;
    Ok(ReplayV2 { trace, next, end })
}

// A branch belongs to its innermost open fork, identified by fork and
// outgoing flow IDs. The fork stores its parent's scope once. This keeps
// memory linear even for deeply nested graphs and avoids path enumeration.
pub(super) type Scope<'a> = Option<(&'a str, &'a str)>;

#[derive(Default)]
pub(super) struct Layout<'a> {
    pub joins: BTreeMap<&'a str, usize>,
    pub branches: BTreeMap<&'a str, Scope<'a>>,
}

pub(super) fn validate<'a>(
    steps: &BTreeMap<&'a str, Step<'a>>,
    order: &[&'a str],
) -> Result<Layout<'a>, ReplayError> {
    let mut incoming = BTreeMap::<&str, Vec<Scope<'a>>>::new();
    let mut parents = BTreeMap::new();
    let mut layout = Layout::default();
    for &id in order {
        let step = &steps[id];
        let scopes = incoming.remove(id).unwrap_or_default();
        let parallel = step.kind == Kind::ParallelGateway;
        let fork = parallel && step.outgoing.len() > 1;
        let scope = if parallel && !fork {
            // A join consumes every sibling exactly once. Exclusive alternatives
            // inside a branch must merge before reaching this point.
            let (origin, _) = scopes
                .first()
                .copied()
                .flatten()
                .ok_or(Map("A join needs a corresponding fork."))?;
            let distinct: BTreeSet<_> = scopes.iter().collect();
            if scopes
                .iter()
                .any(|s| s.is_none_or(|(owner, _)| owner != origin))
                || distinct.len() != scopes.len()
                || steps[origin].outgoing.len() != scopes.len()
            {
                return Err(Map("Join every branch of a single fork exactly once."));
            }
            layout.joins.insert(id, scopes.len());
            parents
                .remove(origin)
                .ok_or(Map("Each fork must have a single join."))?
        } else {
            let scope = scopes.first().copied().flatten();
            if scopes.iter().any(|&s| s != scope) {
                return Err(Map("Parallel branches can meet only at a matching join."));
            }
            if step.kind == Kind::EndEvent && scope.is_some() {
                return Err(Map("Close every fork before ending the process."));
            }
            scope
        };
        layout.branches.insert(id, scope);
        if fork {
            parents.insert(id, scope);
        }
        for (&flow, &to) in &step.outgoing {
            if fork && steps[to].kind == Kind::ParallelGateway && steps[to].outgoing.len() == 1 {
                return Err(Map(
                    "Record at least one observation in each parallel branch.",
                ));
            }
            let branch = if fork { Some((id, flow)) } else { scope };
            incoming.entry(to).or_default().push(branch);
        }
    }
    if !parents.is_empty() {
        return Err(Map("Close every fork with a matching join."));
    }
    Ok(layout)
}

pub(super) fn evaluate<'a>(
    map: &'a ProcessMap,
    history: &History<'a>,
    version: u8,
) -> Result<ReplayV3<'a>, ReplayError> {
    if history.version != version || history.process != &map.id || history.revision != &map.version
    {
        return Err(ReplayError::History);
    }
    let mut graph = graph(map, version)?;
    let mut arrivals = BTreeMap::new();
    let mut evidence = BTreeSet::new();
    let mut trace = Vec::new();
    let mut ready = BTreeSet::new();
    let mut end = None;
    let mut automatic = vec![graph.first];
    let mut events = history.events.iter().enumerate();
    loop {
        // Drain automatic transitions before considering the next observation.
        // Only a recorded exclusive choice can return to an earlier step.
        while let Some(node) = automatic.pop() {
            let step = &graph.steps[node];
            match step.kind {
                Kind::ParallelGateway => {
                    if let Some(&required) = graph.joins.get(node) {
                        let count = arrivals.entry(node).or_insert(0usize);
                        *count += 1;
                        if *count < required {
                            continue;
                        }
                        // Rework after a join must wait for every sibling again.
                        arrivals.remove(node);
                    }
                    automatic.extend(step.outgoing.values().copied());
                }
                Kind::EndEvent => end = Some(node),
                _ => {
                    if !ready.insert(node) {
                        return Err(Map("The same node cannot run twice concurrently."));
                    }
                }
            }
        }
        let Some((index, event)) = events.next() else {
            break;
        };
        let invalid = |reason| ReplayError::Event {
            ordinal: index + 1,
            reason,
        };
        if end.is_some() {
            return Err(invalid("The process has already ended."));
        }
        let node = ready
            .take(event.node)
            .ok_or_else(|| invalid("Record an enabled node in sequence."))?;
        let step = &graph.steps[node];
        if event.role != step.role {
            return Err(invalid("The role must match the node's lane."));
        }
        if !valid_ref(event.evidence) {
            return Err(invalid("Supply a local evidence PathRef."));
        }
        if version == 3
            && (event.evidence.0.len() > 256 || !evidence.insert(event.evidence.0.as_str()))
        {
            return Err(invalid(
                "Use a distinct evidence PathRef up to 256 bytes for each observation.",
            ));
        }
        let (&flow, &target) = match (step.kind, event.flow) {
            (Kind::ExclusiveGateway, Some(id)) => step.outgoing.get_key_value(id),
            (Kind::ExclusiveGateway, None) | (_, Some(_)) => None,
            (_, None) => step.outgoing.first_key_value(),
        }
        .ok_or_else(|| invalid("Select a declared outgoing flow only at an exclusive gateway."))?;
        if let Some(counter) = graph.rework.get_mut(flow) {
            if counter.used >= counter.limit {
                return Err(invalid("Rework limit reached. Record a forward decision."));
            }
            counter.used += 1;
        }
        trace.push(Transition {
            node,
            role: step.role,
            evidence: event.evidence,
            flow,
        });
        automatic.push(target);
    }
    if ready.is_empty() != end.is_some() || (end.is_some() && !arrivals.is_empty()) {
        return Err(Map(
            "The process must reach an enabled node or a terminal state.",
        ));
    }
    let next = ready
        .into_iter()
        .map(|node| {
            let step = &graph.steps[node];
            let flows = if step.kind == Kind::ExclusiveGateway {
                step.outgoing
                    .keys()
                    .copied()
                    .filter(|flow| graph.rework.get(flow).is_none_or(|r| r.used < r.limit))
                    .collect()
            } else {
                vec![]
            };
            Enabled {
                node,
                role: step.role,
                flows,
            }
        })
        .collect();
    Ok(ReplayV3 {
        trace,
        next,
        end,
        rework: graph.rework.into_values().collect(),
    })
}
