//! Replay an ordered history against an approved process map.
//!
//! The engine checks recorded claims. It cannot authenticate an actor, issue
//! an approval, resolve evidence or perform an action. See PROCESS.md.

use std::collections::{BTreeMap, BTreeSet};

use corpospec_types::common::{PathRef, Semver};
use corpospec_types::process_map::{BpmnNodeKind as Kind, ProcessMap, ProcessMapStatus};
use thiserror::Error;

mod parallel;
mod rework;
pub use parallel::{Enabled, ReplayV2, replay_v2};
pub use rework::{ReplayV3, Rework, replay_v3};

/// A history binds every observation to one revision of one process.
#[derive(Clone, Debug)]
pub struct History<'a> {
    pub version: u8,
    pub process: &'a PathRef,
    pub revision: &'a Semver,
    pub events: Vec<Event<'a>>,
}

/// A recorded task or decision. Only exclusive gateways accept a flow ID.
#[derive(Clone, Copy, Debug)]
pub struct Event<'a> {
    pub node: &'a str,
    pub role: &'a PathRef,
    pub evidence: &'a PathRef,
    pub flow: Option<&'a str>,
}

/// The observed node and the outgoing flow selected during replay.
#[derive(Debug, PartialEq, Eq)]
pub struct Transition<'a> {
    pub node: &'a str,
    pub role: &'a PathRef,
    pub evidence: &'a PathRef,
    pub flow: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum State<'a> {
    /// Flows are sorted outgoing choices. Ordinary tasks have no choices.
    Pending {
        node: &'a str,
        role: &'a PathRef,
        flows: Vec<&'a str>,
    },
    Complete {
        end: &'a str,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Replay<'a> {
    pub trace: Vec<Transition<'a>>,
    pub state: State<'a>,
}

#[derive(Debug, Error)]
pub enum ReplayError {
    #[error("Invalid process map. {0}")]
    Map(&'static str),
    #[error("Check the history version, process ID and revision.")]
    History,
    #[error("Invalid event {ordinal}. {reason}")]
    Event {
        ordinal: usize,
        reason: &'static str,
    },
}

struct Step<'a> {
    kind: Kind,
    role: &'a PathRef,
    outgoing: BTreeMap<&'a str, &'a str>,
}

struct Graph<'a> {
    first: &'a str,
    steps: BTreeMap<&'a str, Step<'a>>,
    joins: BTreeMap<&'a str, usize>,
    rework: BTreeMap<&'a str, Rework<'a>>,
}

fn valid_ref(path: &PathRef) -> bool {
    path.0.contains('/')
        && path.0.split('/').all(|segment| {
            !segment.is_empty()
                && !segment.starts_with('-')
                && segment
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

fn has_id_syntax(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}

fn valid_revision(version: &Semver) -> bool {
    let mut parts = version.0.split('.');
    parts.clone().count() == 3
        && parts.all(|part| {
            !part.is_empty()
                && (part.len() == 1 || !part.starts_with('0'))
                && part.bytes().all(|c| c.is_ascii_digit())
        })
}

fn recorded_task(kind: Kind, version: u8) -> bool {
    match kind {
        Kind::ManualTask | Kind::UserTask | Kind::ServiceTask | Kind::BusinessRuleTask => true,
        Kind::SendTask | Kind::ReceiveTask | Kind::CallActivity => version == 3,
        _ => false,
    }
}

fn graph(map: &ProcessMap, version: u8) -> Result<Graph<'_>, ReplayError> {
    use ReplayError::Map;
    let allow_parallel = version >= 2;
    let valid_id = |id: &str| has_id_syntax(id) && (version != 3 || id.len() <= 128);
    if map.status != ProcessMapStatus::Approved {
        return Err(Map("Supply an approved map."));
    }
    if !valid_ref(&map.id)
        || !map.id.0.starts_with("operations/processes/")
        || !valid_revision(&map.version)
    {
        return Err(Map("Check the process PathRef and revision."));
    }
    if !valid_ref(&map.entity) || !map.entity.0.starts_with("entity/") {
        return Err(Map("Expected a local entity PathRef."));
    }
    let mut lanes = BTreeMap::new();
    for lane in &map.lanes {
        if !valid_id(&lane.id) || lanes.insert(lane.id.as_str(), &lane.role).is_some() {
            return Err(Map("Use distinct lane IDs."));
        }
        // A pending parallel report repeats the lane role for every enabled node.
        if allow_parallel && lane.role.0.len() > 256 {
            return Err(Map("Limit each parallel lane role to 256 bytes."));
        }
        if !valid_ref(&lane.role)
            || !(lane.role.0.starts_with("people/roles/")
                || lane.role.0.starts_with("people/team/"))
        {
            return Err(Map("Assign each lane a local role or person PathRef."));
        }
    }

    let mut steps = BTreeMap::new();
    let mut incoming = BTreeMap::new();
    let mut start = None;
    for node in &map.nodes {
        let id = node.id.as_str();
        if !valid_id(id) || incoming.insert(id, 0usize).is_some() {
            return Err(Map("Use distinct node IDs."));
        }
        if node.kind == Kind::StartEvent && start.replace(id).is_some() {
            return Err(Map("Use exactly one start event."));
        }
        // A call is a single recorded observation. Validate its reference
        // without ever following it or invoking the referenced procedure.
        if version == 3
            && node.kind == Kind::CallActivity
            && !node
                .procedure_ref
                .as_ref()
                .is_some_and(|path| valid_ref(path) && path.0.starts_with("operations/sops/"))
        {
            return Err(Map(
                "Give each call activity a local procedure_ref under operations/sops/.",
            ));
        }
        let role = lanes
            .get(node.lane.as_str())
            .ok_or(Map("Assign each node to a declared lane."))?;
        steps.insert(
            id,
            Step {
                kind: node.kind,
                role,
                outgoing: BTreeMap::new(),
            },
        );
    }
    let start = start.ok_or(Map("Add a start event."))?;
    let mut flows = BTreeSet::new();
    let mut returns = rework::Returns::default();
    let mut first = None;
    for flow in &map.flows {
        if !valid_id(&flow.id) || !flows.insert(&flow.id) {
            return Err(Map("Use distinct flow IDs."));
        }
        let source = steps
            .get_mut(flow.from.as_str())
            .ok_or(Map("Unknown flow source."))?;
        if flow.is_message_flow
            || (flow.condition.is_some() && source.kind != Kind::ExclusiveGateway)
        {
            return Err(Map(
                "Use sequence flows with conditions only on exclusive branches.",
            ));
        }
        if version == 3 && returns.take(flow)? {
            continue;
        }
        *incoming
            .get_mut(flow.to.as_str())
            .ok_or(Map("Unknown flow target."))? += 1;
        source.outgoing.insert(&flow.id, &flow.to);
        if flow.from == start {
            first = Some(flow.to.as_str());
        }
    }

    for (id, step) in &steps {
        let valid = match step.kind {
            Kind::StartEvent => incoming[id] == 0 && step.outgoing.len() == 1,
            Kind::EndEvent => step.outgoing.is_empty(),
            kind if recorded_task(kind, version) => step.outgoing.len() == 1,
            Kind::ExclusiveGateway => {
                // A merge needs a recorded exit just like an exclusive choice.
                // Parallel scope validation rejects concurrent incoming branches.
                let merge = version == 3 && incoming[id] >= 2;
                step.outgoing.len() >= 2
                    || (step.outgoing.len() == 1 && (merge || returns.contains(id)))
            }
            Kind::ParallelGateway if allow_parallel => {
                matches!((incoming[id], step.outgoing.len()), (1, 2..) | (2.., 1))
            }
            _ => return Err(Map("Unsupported node kind.")),
        };
        if !valid {
            return Err(Map("Check start, end and outgoing flow counts."));
        }
    }
    let first = first.ok_or(Map("Connect the start event."))?;
    if steps[first].kind == Kind::EndEvent {
        return Err(Map("Include at least one recorded step."));
    }

    // Kahn's algorithm starts at the sole start. Every node must be
    // reachable, including branches outside the observed history.
    let mut ready = vec![start];
    let mut order = Vec::new();
    while let Some(id) = ready.pop() {
        order.push(id);
        for target in steps[id].outgoing.values() {
            let count = incoming
                .get_mut(target)
                .ok_or(Map("Unknown flow target."))?;
            *count -= 1;
            if *count == 0 {
                ready.push(target);
            }
        }
    }
    if order.len() != steps.len() {
        return Err(Map("Remove cycles and disconnected nodes."));
    }
    let layout = if allow_parallel {
        parallel::validate(&steps, &order)?
    } else {
        parallel::Layout::default()
    };
    let rework = returns.attach(start, &mut steps, &layout.branches)?;
    Ok(Graph {
        first,
        steps,
        joins: layout.joins,
        rework,
    })
}

/// Validate the entire map, then replay an ordered prefix without side effects.
/// Invalid records return an error with a one-based event ordinal. No partial
/// trace is returned on errors.
pub fn replay<'a>(map: &'a ProcessMap, history: &History<'a>) -> Result<Replay<'a>, ReplayError> {
    let mut result = parallel::evaluate(map, history, 1)?;
    let state = match result.end {
        Some(end) => State::Complete { end },
        None => {
            let Enabled { node, role, flows } = result
                .next
                .pop()
                .ok_or(ReplayError::Map("Missing next step."))?;
            State::Pending { node, role, flows }
        }
    };
    Ok(Replay {
        trace: result.trace,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use corpospec_types::process_map::ProcessFlow;
    use serde_json::json;

    fn map() -> ProcessMap {
        serde_json::from_value(json!({
            "id":"operations/processes/pack", "entity":"entity/factory", "name":"Pack",
            "description":"Seal each carton", "status":"approved", "owner":"people/team/supervisor",
            "version":"1.0.0", "control_basis":"Seal check", "last_modeled_on":"2026-03-01",
            "next_review_due":"2027-03-01",
            "lanes":[{"id":"line","label":"Line","role":"people/roles/operator"}],
            "nodes":[
                {"id":"start","label":"Ready","kind":"start_event","lane":"line"},
                {"id":"seal","label":"Seal","kind":"user_task","lane":"line"},
                {"id":"end","label":"Sealed","kind":"end_event","lane":"line"}
            ],
            "flows":[
                {"id":"prepare","from":"start","to":"seal","is_message_flow":false},
                {"id":"finish","from":"seal","to":"end","is_message_flow":false}
            ]
        }))
        .expect("sample map")
    }

    fn history(map: &ProcessMap) -> History<'_> {
        History {
            version: 1,
            process: &map.id,
            revision: &map.version,
            events: vec![],
        }
    }

    #[test]
    fn versioned_entry_points_reject_mismatches_and_share_single_path_rules() {
        let map = map();
        let mut log = history(&map);
        assert!(replay_v2(&map, &log).is_err());
        log.version = 2;
        assert!(replay(&map, &log).is_err());
        let state = replay_v2(&map, &log).expect("pending seal task");
        assert_eq!(state.end, None);
        assert_eq!(
            state.next,
            [Enabled {
                node: "seal",
                role: &map.lanes[0].role,
                flows: vec![]
            }]
        );
        let evidence = PathRef("knowledge/artefacts/seal-1".into());
        log.events.push(Event {
            node: "seal",
            role: &map.lanes[0].role,
            evidence: &evidence,
            flow: None,
        });
        let complete = replay_v2(&map, &log).expect("terminal");
        assert_eq!(complete.end, Some("end"));
        assert!(complete.next.is_empty());
        log.version = 1;
        assert_eq!(
            replay(&map, &log).expect("single-path history").trace,
            complete.trace
        );
    }

    #[test]
    fn v3_observes_communications_and_procedures_only_with_evidence() {
        let mut map = map();
        let evidence = PathRef("knowledge/artefacts/record".into());
        for kind in [Kind::SendTask, Kind::ReceiveTask, Kind::CallActivity] {
            map.nodes[1].kind = kind;
            if kind == Kind::CallActivity {
                map.nodes[1].procedure_ref = Some(PathRef("operations/sops/seal".into()));
            }
            let mut log = history(&map);
            assert!(replay(&map, &log).is_err());
            log.version = 2;
            assert!(replay_v2(&map, &log).is_err());
            log.version = 3;
            let pending = replay_v3(&map, &log).expect("pending observation");
            assert_eq!(pending.next[0].node, "seal");
            assert!(pending.next[0].flows.is_empty());
            log.events.push(Event {
                node: "seal",
                role: &map.lanes[0].role,
                evidence: &evidence,
                flow: None,
            });
            assert_eq!(replay_v3(&map, &log).expect("observed").end, Some("end"));
            log.events[0].flow = Some("finish");
            assert!(replay_v3(&map, &log).is_err());
        }
        for reference in [
            None,
            Some("operations/sops/.."),
            Some("operations/processes/other"),
            Some("operations/sops/"),
        ] {
            map.nodes[1].procedure_ref = reference.map(|s| PathRef(s.into()));
            assert!(graph(&map, 3).is_err());
        }
        map.nodes[1].kind = Kind::ScriptTask;
        assert!(graph(&map, 3).is_err());
    }

    #[test]
    fn v3_records_the_outgoing_flow_of_an_exclusive_merge() {
        let mut map = map();
        map.nodes[1].kind = Kind::ExclusiveGateway;
        assert!(graph(&map, 3).is_err(), "not a merge");
        let mut branch = map.nodes[1].clone();
        branch.id = "route".into();
        map.nodes.push(branch);
        map.flows[0].to = "route".into();
        for id in ["one", "two"] {
            map.flows.push(ProcessFlow {
                id: id.into(),
                from: "route".into(),
                to: "seal".into(),
                condition: None,
                is_message_flow: false,
            });
        }
        assert!(graph(&map, 1).is_err());
        assert!(graph(&map, 2).is_err());
        let first = PathRef("knowledge/artefacts/first".into());
        let second = PathRef("knowledge/artefacts/second".into());
        let mut log = History {
            version: 3,
            ..history(&map)
        };
        log.events.push(Event {
            node: "route",
            role: &map.lanes[0].role,
            evidence: &first,
            flow: Some("two"),
        });
        assert_eq!(
            replay_v3(&map, &log).expect("confirm merge").next[0].flows,
            ["finish"]
        );
        log.events.push(Event {
            node: "seal",
            role: &map.lanes[0].role,
            evidence: &second,
            flow: None,
        });
        assert!(replay_v3(&map, &log).is_err());
        log.events[1].flow = Some("one");
        assert!(replay_v3(&map, &log).is_err());
        log.events[1].flow = Some("finish");
        assert_eq!(replay_v3(&map, &log).expect("merged").end, Some("end"));
        map.nodes[3].kind = Kind::ParallelGateway;
        assert!(
            graph(&map, 3).is_err(),
            "a merge cannot replace a parallel join"
        );
    }

    #[test]
    fn bounded_rework_is_opt_in_and_counts_each_return_once() {
        let mut map = map();
        let mut gate = map.nodes[1].clone();
        gate.id = "check".into();
        gate.kind = Kind::ExclusiveGateway;
        map.nodes.push(gate);
        map.flows[1].from = "check".into();
        map.flows.extend([
            ProcessFlow {
                id: "submit".into(),
                from: "seal".into(),
                to: "check".into(),
                condition: None,
                is_message_flow: false,
            },
            ProcessFlow {
                id: "retry".into(),
                from: "check".into(),
                to: "seal".into(),
                condition: Some("corpospec.rework/v1:16".into()),
                is_message_flow: false,
            },
        ]);
        let mut log = history(&map);
        assert!(replay(&map, &log).is_err());
        assert!(replay_v3(&map, &log).is_err());
        log.version = 2;
        assert!(replay_v2(&map, &log).is_err());
        log.version = 3;
        let evidence: Vec<_> = (0..34)
            .map(|i| PathRef(format!("evidence/step-{i}")))
            .collect();
        let event = |index, node, flow| Event {
            node,
            role: &map.lanes[0].role,
            evidence: &evidence[index],
            flow,
        };
        for i in 0..16 {
            log.events.push(event(i * 2, "seal", None));
            log.events.push(event(i * 2 + 1, "check", Some("retry")));
        }
        log.events.push(event(32, "seal", None));
        let pending = replay_v3(&map, &log).expect("must exit");
        assert_eq!(pending.next[0].flows, ["finish"]);
        assert_eq!(
            pending.rework,
            [Rework {
                flow: "retry",
                limit: 16,
                used: 16
            }]
        );
        log.events.push(event(33, "check", Some("retry")));
        assert!(matches!(
            replay_v3(&map, &log),
            Err(ReplayError::Event { ordinal: 34, .. })
        ));
        log.events[33].flow = Some("finish");
        assert_eq!(replay_v3(&map, &log).expect("exit").end, Some("end"));
    }

    #[test]
    fn version_three_caps_input_without_changing_earlier_versions() {
        let mut map = map();
        map.flows[0].id = "f".repeat(129);
        let mut log = history(&map);
        assert!(replay(&map, &log).is_ok());
        log.version = 2;
        assert!(replay_v2(&map, &log).is_ok());
        log.version = 3;
        assert!(replay_v3(&map, &log).is_err());
        map.flows[0].id.pop();
        let evidence = PathRef(format!("e/{}", "x".repeat(254)));
        let mut log = History {
            version: 3,
            ..history(&map)
        };
        let event = Event {
            node: "seal",
            role: &map.lanes[0].role,
            evidence: &evidence,
            flow: None,
        };
        log.events.push(event);
        let completed = replay_v3(&map, &log).expect("at boundary");
        assert_eq!(completed.end, Some("end"));
        assert!(completed.rework.is_empty());
        let oversized = PathRef(format!("{}y", evidence.0));
        log.events[0].evidence = &oversized;
        assert!(replay_v3(&map, &log).is_err());
        log.events = vec![event; 8193];
        assert!(matches!(
            replay_v3(&map, &log),
            Err(ReplayError::Event { ordinal: 8193, .. })
        ));
    }

    #[test]
    fn checks_entire_map_before_processing_events() {
        let map = map();
        for (path, replacement) in [
            ("/status", json!("in_revision")),
            ("/id", json!("operations/processes/../pack")),
            ("/version", json!("01.0.0")),
            ("/lanes/0/role", json!("people/team/../person")),
            ("/nodes/1/id", json!("start")),
            ("/nodes/1/lane", json!("missing")),
            ("/nodes/1/kind", json!("parallel_gateway")),
            ("/nodes/1/kind", json!("exclusive_gateway")),
            ("/nodes/0/kind", json!("user_task")),
            ("/nodes/2/kind", json!("start_event")),
            ("/flows/1/id", json!("prepare")),
            ("/flows/1/to", json!("missing")),
            ("/flows/1/from", json!("end")),
            ("/flows/1/is_message_flow", json!(true)),
        ] {
            let mut raw = serde_json::to_value(&map).expect("fixture");
            *raw.pointer_mut(path).expect("field") = replacement;
            let invalid: ProcessMap = serde_json::from_value(raw).expect("typed map");
            assert!(replay(&invalid, &history(&invalid)).is_err(), "{path}");
        }
        let mut cycle = map.clone();
        let mut disconnected = cycle.nodes[1].clone();
        disconnected.id = "orphan".into();
        cycle.nodes.push(disconnected);
        cycle.flows.push(ProcessFlow {
            id: "loop".into(),
            from: "orphan".into(),
            to: "orphan".into(),
            condition: None,
            is_message_flow: false,
        });
        assert!(replay(&cycle, &history(&cycle)).is_err());
    }

    #[test]
    fn enforces_identity_evidence_and_step_order() {
        let map = map();
        let evidence = PathRef("knowledge/artefacts/carton-1".into());
        let event = Event {
            node: "seal",
            role: &map.lanes[0].role,
            evidence: &evidence,
            flow: None,
        };
        let mut log = history(&map);
        log.events.push(event);
        let replayed = replay(&map, &log).expect("valid event");
        assert_eq!(replayed, replay(&map, &log).expect("repeatable"));
        assert_eq!(replayed.state, State::Complete { end: "end" });
        assert_eq!(replayed.trace[0].flow, "finish");
        for bad in [
            Event {
                node: "end",
                ..event
            },
            Event {
                role: &map.owner,
                ..event
            },
            Event {
                evidence: &PathRef("quality/../invalid".into()),
                ..event
            },
            Event {
                flow: Some("finish"),
                ..event
            },
        ] {
            assert!(
                replay(
                    &map,
                    &History {
                        events: vec![bad],
                        ..log
                    }
                )
                .is_err()
            );
        }
        assert!(
            replay(
                &map,
                &History {
                    revision: &Semver("1.0.1".into()),
                    ..log.clone()
                }
            )
            .is_err()
        );
        assert!(
            replay(
                &map,
                &History {
                    process: &evidence,
                    ..log.clone()
                }
            )
            .is_err()
        );
        log.events.push(event);
        assert!(replay(&map, &log).is_err());
    }
}
