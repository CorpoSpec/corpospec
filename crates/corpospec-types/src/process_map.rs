//! Business-process map
//!
//! Encodes a business process in a structure inspired by BPMN 2.0
//! (OMG specification): swim-lanes (participants), nodes (tasks,
//! events, gateways), and flows (sequence + message). Maps to ISO
//! 9001:2015 Cl. 4.4 (process approach) + ITIL 4 service-management
//! practices. The model is intentionally lightweight — full BPMN XML
//! lives in the linked artefact, while the structured fields capture
//! the topology that downstream agents need to reason about.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// BPMN node kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BpmnNodeKind {
    /// Start event.
    StartEvent,
    /// Intermediate event.
    IntermediateEvent,
    /// End event.
    EndEvent,
    /// User task (manual / human).
    UserTask,
    /// Service task (system-executed).
    ServiceTask,
    /// Send task (outgoing message).
    SendTask,
    /// Receive task (incoming message).
    ReceiveTask,
    /// Script task (engine-executed).
    ScriptTask,
    /// Manual task.
    ManualTask,
    /// Business-rule task (decision table).
    BusinessRuleTask,
    /// Call activity (invokes sub-process).
    CallActivity,
    /// Exclusive (XOR) gateway.
    ExclusiveGateway,
    /// Inclusive (OR) gateway.
    InclusiveGateway,
    /// Parallel (AND) gateway.
    ParallelGateway,
    /// Event-based gateway.
    EventBasedGateway,
}

/// Process-map lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ProcessMapStatus {
    Draft,
    Approved,
    InRevision,
    Retired,
}

/// Swim lane (a participant in the process).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SwimLane {
    pub id: String,
    pub label: String,
    /// PathRef to the role / team that owns the lane.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role", "person"])))]
    pub role: PathRef,
}

/// Process node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BpmnNode {
    pub id: String,
    pub kind: BpmnNodeKind,
    pub label: String,
    /// Lane the node belongs to.
    pub lane: String,
    /// PathRef to the SOP / runbook (for tasks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sop", "runbook"])))]
    pub procedure_ref: Option<PathRef>,
}

/// Sequence flow / message flow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProcessFlow {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Optional condition expression for gateways.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Whether this is a message flow (cross-pool).
    pub is_message_flow: bool,
}

/// Process map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProcessMap {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub description: String,
    pub status: ProcessMapStatus,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub version: Semver,
    pub lanes: Vec<SwimLane>,
    pub nodes: Vec<BpmnNode>,
    pub flows: Vec<ProcessFlow>,
    /// PathRef to the BPMN 2.0 XML artefact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub bpmn_xml_ref: Option<PathRef>,
    /// PathRef to rendered diagram (SVG / PNG).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub diagram_ref: Option<PathRef>,
    /// Cross-references to SOPs implementing this process.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sop"])))]
    pub sop_refs: Vec<PathRef>,
    /// Control basis (ISO 9001 / ITIL etc.).
    pub control_basis: String,
    pub last_modeled_on: IsoDate,
    pub next_review_due: IsoDate,
}

impl ProcessMap {
    /// Whether every flow references existing node IDs.
    pub fn flows_well_formed(&self) -> bool {
        let node_ids: Vec<&str> = self.nodes.iter().map(|n| n.id.as_str()).collect();
        self.flows
            .iter()
            .all(|f| node_ids.contains(&f.from.as_str()) && node_ids.contains(&f.to.as_str()))
    }

    /// Whether every node sits in a defined lane.
    pub fn nodes_in_defined_lanes(&self) -> bool {
        let lane_ids: Vec<&str> = self.lanes.iter().map(|l| l.id.as_str()).collect();
        self.nodes
            .iter()
            .all(|n| lane_ids.contains(&n.lane.as_str()))
    }

    /// Whether at least one StartEvent and one EndEvent exist
    /// (BPMN well-formedness).
    pub fn has_start_and_end(&self) -> bool {
        let has_start = self
            .nodes
            .iter()
            .any(|n| matches!(n.kind, BpmnNodeKind::StartEvent));
        let has_end = self
            .nodes
            .iter()
            .any(|n| matches!(n.kind, BpmnNodeKind::EndEvent));
        has_start && has_end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_process() -> ProcessMap {
        ProcessMap {
            id: PathRef("operations/processes/approve-plan".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Approve a project plan".into(),
            description: "Record how a team approves a project plan.".into(),
            status: ProcessMapStatus::Approved,
            owner: PathRef("people/team/governance".into()),
            version: Semver("1.0.0".into()),
            lanes: vec![
                SwimLane {
                    id: "author".into(),
                    label: "Author".into(),
                    role: PathRef("people/team/member".into()),
                },
                SwimLane {
                    id: "editor".into(),
                    label: "Editor".into(),
                    role: PathRef("people/roles/editor".into()),
                },
            ],
            nodes: vec![
                BpmnNode {
                    id: "start".into(),
                    kind: BpmnNodeKind::StartEvent,
                    label: "Plan requested".into(),
                    lane: "author".into(),
                    procedure_ref: None,
                },
                BpmnNode {
                    id: "draft".into(),
                    kind: BpmnNodeKind::UserTask,
                    label: "Prepare the draft".into(),
                    lane: "editor".into(),
                    procedure_ref: Some(PathRef("operations/sops/write-plan".into())),
                },
                BpmnNode {
                    id: "review".into(),
                    kind: BpmnNodeKind::UserTask,
                    label: "Review the plan".into(),
                    lane: "author".into(),
                    procedure_ref: None,
                },
                BpmnNode {
                    id: "end".into(),
                    kind: BpmnNodeKind::EndEvent,
                    label: "Plan approved".into(),
                    lane: "author".into(),
                    procedure_ref: None,
                },
            ],
            flows: vec![
                ProcessFlow {
                    id: "f1".into(),
                    from: "start".into(),
                    to: "draft".into(),
                    condition: None,
                    is_message_flow: false,
                },
                ProcessFlow {
                    id: "f2".into(),
                    from: "draft".into(),
                    to: "review".into(),
                    condition: None,
                    is_message_flow: false,
                },
                ProcessFlow {
                    id: "f3".into(),
                    from: "review".into(),
                    to: "end".into(),
                    condition: None,
                    is_message_flow: false,
                },
            ],
            bpmn_xml_ref: Some(PathRef("operations/processes/approve-plan.bpmn".into())),
            diagram_ref: Some(PathRef("operations/processes/approve-plan.svg".into())),
            sop_refs: vec![PathRef("operations/sops/write-plan".into())],
            control_basis: "ISO 9001:2015 Cl. 4.4".into(),
            last_modeled_on: IsoDate("2026-05-01".into()),
            next_review_due: IsoDate("2027-05-01".into()),
        }
    }

    #[test]
    fn flows_well_formed_true() {
        let p = sample_process();
        assert!(p.flows_well_formed());
    }

    #[test]
    fn flows_break_on_dangling_node() {
        let mut p = sample_process();
        p.flows.push(ProcessFlow {
            id: "ghost".into(),
            from: "no_such_node".into(),
            to: "end".into(),
            condition: None,
            is_message_flow: false,
        });
        assert!(!p.flows_well_formed());
    }

    #[test]
    fn nodes_in_defined_lanes_true() {
        let p = sample_process();
        assert!(p.nodes_in_defined_lanes());
    }

    #[test]
    fn has_start_and_end_true() {
        let p = sample_process();
        assert!(p.has_start_and_end());
    }

    #[test]
    fn missing_end_breaks_well_formedness() {
        let mut p = sample_process();
        p.nodes
            .retain(|n| !matches!(n.kind, BpmnNodeKind::EndEvent));
        assert!(!p.has_start_and_end());
    }
}
