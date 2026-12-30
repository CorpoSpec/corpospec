use serde::{Deserialize, Serialize};

use crate::common::*;

/// BDR status. Includes Draft and Rejected from server types (D1 exception).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BdrStatus {
    Draft,
    Proposed,
    Accepted,
    Rejected,
    Deprecated,
    Superseded,
}

/// Risk level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Financial impact of a decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FinancialImpact {
    pub estimated_cost: f64,
    pub currency: IsoCurrency,
    pub recurring: bool,
}

/// YAML frontmatter schema for Business Decision Records (extended MADR format).
/// Includes `related` field from report types (D7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Business Decision Record"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Bdr {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub status: BdrStatus,
    pub date: IsoDate,
    /// Date the recorded text was last revised, distinct from the decision
    /// and its scheduled review. Preserve this when importing older records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_updated: Option<IsoDate>,
    /// Optional explicit title for the decision. When present, the Cockpit and
    /// report pipeline prefer this over the first body H1 heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub decision_makers: Vec<String>,
    #[serde(default)]
    pub consulted: Vec<String>,
    #[serde(default)]
    pub informed: Vec<String>,
    pub pillars: Vec<Pillar>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub financial_impact: Option<FinancialImpact>,
    pub risk_level: RiskLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub supersedes: Vec<PathRef>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related: Vec<PathRef>,
}

/// Parsed BDR with frontmatter and markdown content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BdrRecord {
    pub frontmatter: Bdr,
    pub title: String,
    pub body: String,
}

/// Voting procedure for a corporate resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ResolutionProcedure {
    WrittenCircular,
    Meeting,
}

/// Outcome of a single resolution item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ResolutionOutcome {
    Approved,
    Rejected,
    Deferred,
    Withdrawn,
}

/// A single item within a corporate resolution. The `number` ordering is
/// document-scoped and expected to be unique per resolution; uniqueness cannot
/// be expressed in JSON Schema and is enforced at validation time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ResolutionItem {
    /// Sequential agenda number within the resolution, starting at 1.
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub number: i64,
    /// Non-empty human-readable subject of the agenda item (what is being
    /// decided, e.g. "Approval of Stammkapital payment").
    #[cfg_attr(feature = "schema", schemars(extend("minLength" = 1)))]
    pub subject: String,
    pub outcome: ResolutionOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub related_contract: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Formal corporate resolution (e.g. Gesellschafterbeschluss under § 48 GmbHG).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Resolution {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub date: IsoDate,
    /// Statutory or contractual basis authorising the resolution. For German
    /// GmbH Gesellschafterbeschluesse this is typically a section of the
    /// GmbHG (e.g. "§ 48 GmbHG" for shareholder resolutions, "§ 46 GmbHG"
    /// for the shareholder competence catalogue, "§ 49 GmbHG" for the
    /// convocation of meetings). For other jurisdictions cite the relevant
    /// statute (e.g. "Delaware General Corporation Law, Title 8, Chapter 1").
    /// Kept as free-form string to accommodate cross-jurisdiction prose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("minLength" = 1)))]
    pub legal_basis: Option<String>,
    pub procedure: ResolutionProcedure,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub decision_makers: Vec<PathRef>,
    pub items: Vec<ResolutionItem>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub related_contracts: Vec<PathRef>,
    /// Minimum retention period in years under applicable law. Under German
    /// commercial and tax law, shareholder resolutions qualify as accounting
    /// records under § 257 HGB and § 147 AO with a 10-year retention duty;
    /// foundational instruments (incorporation, capital changes) are
    /// typically retained for the lifetime of the entity (often encoded as
    /// 99). The value is advisory — enforcement lives in the retention
    /// policy, not the schema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub retention_years: Option<i64>,
}

/// OKR status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum OkrStatus {
    Draft,
    Active,
    Closed,
    Cancelled,
}

/// Priority level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Priority {
    High,
    Medium,
    Low,
}

/// Key result unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum KrUnit {
    Count,
    Ratio,
    Percentage,
    Currency,
    Days,
}

/// Key result within an objective.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KeyResult {
    /// Slug identifier unique within the containing objective (e.g.
    /// `kr-1-1`). Lower-case alphanumerics and hyphens; no leading or
    /// trailing hyphen and no consecutive hyphens.
    #[cfg_attr(
        feature = "schema",
        schemars(extend("pattern" = "^[a-z0-9]+(?:-[a-z0-9]+)*$"))
    )]
    pub id: String,
    pub title: String,
    /// Optional PathRef into `metrics/definitions/*` — links the key result
    /// to a metric definition (unit, formula, data source) so current/target
    /// values and the unit remain consistent with the metric catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric: Option<PathRef>,
    /// Baseline value at the start of the period. Negative values are
    /// allowed for decline metrics (e.g. churn reduction). The schema
    /// intentionally imposes no sign bound — units and semantics are
    /// defined by `unit` and the linked metric.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_value: Option<f64>,
    /// Goal value at the end of the period. Negative values allowed — see
    /// `start_value` for the rationale.
    pub target_value: f64,
    /// Latest observed value. Negative values allowed — see `start_value`
    /// for the rationale.
    pub current_value: f64,
    /// Owner's subjective probability of hitting `target_value` by the end
    /// of the period, in the closed interval [0.0, 1.0]. 0.0 = no
    /// confidence (certain miss), 1.0 = certain hit, 0.5 = coin flip.
    /// Distinct from progress: a KR can be 80 % progressed with 0.4
    /// confidence (stalled) or 10 % progressed with 0.9 confidence (early
    /// but on trajectory).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub confidence: Option<f64>,
    pub unit: KrUnit,
}

/// Objective within an OKR set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Objective {
    /// Slug identifier unique within the containing OKR set (e.g. `obj-1`).
    /// Lower-case alphanumerics and hyphens; no leading or trailing hyphen
    /// and no consecutive hyphens.
    #[cfg_attr(
        feature = "schema",
        schemars(extend("pattern" = "^[a-z0-9]+(?:-[a-z0-9]+)*$"))
    )]
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub priority: Priority,
    pub key_results: Vec<KeyResult>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
}

/// Objectives and Key Results record for strategic planning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Objectives and Key Results"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Okr {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub period: Period,
    pub status: OkrStatus,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub objectives: Vec<Objective>,
}

/// Role of a board or committee member. The role enum covers both
/// governance functions (chair, secretary, independent) and executive
/// officer posts (ceo, cfo, cto) because small entities frequently seat
/// the same person in both. German-style single-director GmbHs use
/// `sole-director`; Anglo-Saxon boards use `director`/`independent-director`.
/// `other` is the escape hatch for roles not yet enumerated — prefer
/// adding a variant over using `other`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BoardMemberRole {
    Chair,
    ViceChair,
    Member,
    Director,
    IndependentDirector,
    SoleDirector,
    Ceo,
    Cfo,
    Cto,
    Secretary,
    Independent,
    Observer,
    Advisor,
    Other,
}

/// Standing committee of a board. `other` is the escape hatch for
/// committees not yet enumerated — prefer adding a variant over using
/// `other`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BoardCommittee {
    Audit,
    Compensation,
    Governance,
    Nominating,
    Risk,
    Investment,
    Technology,
    Other,
}

/// Board member entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BoardMember {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    /// Governance or executive role held by the member. See `BoardMemberRole`.
    pub role: BoardMemberRole,
    pub appointed: IsoDate,
    /// Free-form term length description (e.g. "3 years", "indefinite",
    /// "until 2028 AGM"). Human-readable counterpart to `term_end_date`;
    /// either field may be present independently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<String>,
    /// Structured term expiry date. Set when the term has a concrete end
    /// date suitable for queries and reminders. Leave unset for indefinite
    /// terms or when only the free-form `term` description is available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term_end_date: Option<IsoDate>,
    /// Standing committees on which this member sits. See `BoardCommittee`.
    #[serde(default)]
    pub committees: Vec<BoardCommittee>,
}

/// Board of directors or managing directors composition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Board {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Display name of this governance body (e.g. "Board of Directors",
    /// "Geschaeftsfuehrung", "Audit Committee"). Identifies the body when
    /// an entity has multiple boards or committees recorded separately.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("minLength" = 1)))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<IsoDate>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub members: Vec<BoardMember>,
}

// ---------------------------------------------------------------------------
// Risk Register (governance/risk/)
// ---------------------------------------------------------------------------

/// Likelihood of a risk occurring.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Likelihood {
    VeryLow,
    Low,
    Medium,
    High,
    VeryHigh,
}

/// Impact severity of a risk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Impact {
    Negligible,
    Low,
    Medium,
    High,
    Critical,
}

/// Status of a risk entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RiskStatus {
    Open,
    Mitigated,
    Accepted,
    Closed,
}

/// A single risk entry in the risk register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Risk {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub likelihood: Likelihood,
    pub impact: Impact,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mitigation: Option<String>,
    pub status: RiskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_date: Option<IsoDate>,
}

/// Risk register containing all identified risks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RiskRegister {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<IsoDate>,
    pub risks: Vec<Risk>,
}
