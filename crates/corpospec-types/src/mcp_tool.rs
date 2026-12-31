//! Model Context Protocol tool inventory with access requirements, side effects and audit settings.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Side-effect class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ToolSideEffect {
    /// Pure read.
    ReadOnly,
    /// Mutates local in-tenant state (idempotent).
    MutatingIdempotent,
    /// Mutates state (non-idempotent).
    Mutating,
    /// Calls external service (billable / rate-limited).
    ExternalCall,
    /// Spends money / incurs billing.
    Billable,
    /// Sends external communication.
    SendsCommunication,
    /// Irreversible (deletions, payments, public posts).
    Irreversible,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum McpToolStatus {
    Alpha,
    Beta,
    Stable,
    Deprecated,
    Removed,
}

/// Risk tier (mapped to EU AI Act risk levels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AiRiskTier {
    /// Minimal — chatbot, content suggestion.
    Minimal,
    /// Limited — needs transparency disclosure.
    Limited,
    /// High — autonomous action with material consequence.
    High,
    /// Unacceptable per Art. 5 EU AI Act.
    Unacceptable,
}

/// Approval / human-in-the-loop policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HumanInLoopPolicy {
    /// Tool executes without human review.
    Autonomous,
    /// Tool always requires human approval before execution.
    AlwaysApprove,
    /// Tool prompts when confidence is below threshold.
    ConditionalApprove,
    /// Tool runs but a human reviews afterwards.
    PostHocReview,
}

/// Inventory only. Loading this record never connects to a server or invokes a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpServer {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    pub name: String,
    pub version: String,
    pub status: McpServerStatus,
    pub description: String,
    pub deployment: McpDeployment,
    pub authentication: McpAuthentication,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limits: Option<McpRateLimits>,
    pub audit_logging: McpAuditLogging,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["mcp-tool"])))]
    pub tools: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observability: Option<McpObservability>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub incident_classification: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum McpServerStatus {
    Planned,
    Testing,
    Production,
    Deprecated,
    Retired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpDeployment {
    pub protocol: String,
    /// Optional for local transports. Do not include credentials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("format" = "uri")))]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_management: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpAuthentication {
    pub method: String,
    pub scope_model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("format" = "uri")))]
    pub token_endpoint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpRateLimits {
    pub default_rpm: u32,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub scopes_rpm: std::collections::BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst_multiplier: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpAuditLogging {
    pub all_tool_calls: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_destination: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields_logged: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpObservability {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_response: Option<String>,
    /// Name of the environment variable, never its value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_reporting_env: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracing: Option<String>,
}

/// MCP tool record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct McpTool {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the MCP server hosting this tool.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["mcp-server", "artefact"])))]
    pub server: PathRef,
    /// Tool name as exposed via MCP.
    pub name: String,
    pub description: String,
    /// Side-effect category (max severity wins for safety).
    pub side_effects: Vec<ToolSideEffect>,
    pub risk_tier: AiRiskTier,
    pub status: McpToolStatus,
    /// Permission scopes required to invoke.
    pub required_permissions: Vec<String>,
    pub human_in_loop: HumanInLoopPolicy,
    /// Minimum confidence to auto-invoke (0.0–1.0; relevant for
    /// ConditionalApprove).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_confidence: Option<f64>,
    /// Whether invocations are audit-logged.
    pub audit_logged: bool,
    /// Maximum runtime seconds before timeout.
    pub max_runtime_seconds: i32,
    /// PathRef to the JSON-schema of the inputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub input_schema_ref: Option<PathRef>,
    /// PathRef to the JSON-schema of the outputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub output_schema_ref: Option<PathRef>,
    /// PathRef to docs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub docs_ref: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// PathRef to the BDR governing this tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub governing_bdr: Option<PathRef>,
    pub created_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated_on: Option<IsoDate>,
}

impl McpTool {
    /// Whether the tool is *destructive* — has any side effect with
    /// severity at or above `Irreversible`.
    pub fn is_destructive(&self) -> bool {
        self.side_effects
            .iter()
            .any(|s| matches!(s, ToolSideEffect::Irreversible | ToolSideEffect::Billable))
    }

    /// Whether the tool can be invoked autonomously.
    pub fn allows_autonomous_invocation(&self) -> bool {
        matches!(self.human_in_loop, HumanInLoopPolicy::Autonomous)
    }

    /// Whether the tool requires audit logging.
    pub fn must_audit_log(&self) -> bool {
        self.audit_logged || matches!(self.risk_tier, AiRiskTier::High | AiRiskTier::Unacceptable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tool() -> McpTool {
        McpTool {
            id: PathRef("product/mcp/tools/create-decision".into()),
            server: PathRef("product/mcp/servers/decisions".into()),
            name: "create_decision".into(),
            description: "Record the outcome of a vote.".into(),
            side_effects: vec![ToolSideEffect::Mutating, ToolSideEffect::Irreversible],
            risk_tier: AiRiskTier::High,
            status: McpToolStatus::Stable,
            required_permissions: vec!["decisions:write".into()],
            human_in_loop: HumanInLoopPolicy::AlwaysApprove,
            min_confidence: None,
            audit_logged: true,
            max_runtime_seconds: 30,
            input_schema_ref: Some(PathRef(
                "product/mcp/schemas/create-decision-input.json".into(),
            )),
            output_schema_ref: Some(PathRef(
                "product/mcp/schemas/create-decision-output.json".into(),
            )),
            docs_ref: Some(PathRef("public/docs/mcp/create-decision".into())),
            owner: PathRef("people/team/governance".into()),
            governing_bdr: Some(PathRef("governance/decisions/0001-sample".into())),
            created_at: IsoDate("2026-03-01".into()),
            deprecated_on: None,
        }
    }

    #[test]
    fn risk_orderable() {
        assert!(AiRiskTier::Unacceptable > AiRiskTier::High);
        assert!(AiRiskTier::High > AiRiskTier::Limited);
    }

    #[test]
    fn is_destructive_true_when_irreversible() {
        let t = sample_tool();
        assert!(t.is_destructive());
    }

    #[test]
    fn allows_autonomous_false_when_always_approve() {
        let t = sample_tool();
        assert!(!t.allows_autonomous_invocation());
    }

    #[test]
    fn must_audit_log_true_for_high_risk() {
        let mut t = sample_tool();
        t.audit_logged = false; // Even without explicit flag,
        // high-risk tier forces logging.
        assert!(t.must_audit_log());
    }
}
