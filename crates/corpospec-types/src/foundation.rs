//! Exact decimal values for operational documents. A measurement includes
//! its scale and unit, even when the current quantity is a whole number.
use crate::common::IsoCurrency;
use serde::{Deserialize, Serialize};

/// Maximum integer interoperable across JSON readers including JavaScript.
pub const MAX_EXACT: i64 = 9_007_199_254_740_991;
pub const MAX_SCALE: u8 = 9;

/// Signed amount in the stated currency. A minor value of 125 at scale 2
/// denotes 1.25. Equal currency codes alone do not imply equal scales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Money {
    #[cfg_attr(feature="schema",schemars(range(min = -9007199254740991i64, max = 9007199254740991i64)))]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub minor: i64,
    pub currency: IsoCurrency,
    #[cfg_attr(feature = "schema", schemars(range(max = 9)))]
    pub scale: u8,
}

/// Signed quantity of a resource, measurable output or service.
/// For example, 1250 units of kg at scale 3 denotes 1.250 kg.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Quantity {
    #[cfg_attr(feature="schema",schemars(range(min = -9007199254740991i64, max = 9007199254740991i64)))]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub units: i64,
    #[cfg_attr(feature = "schema", schemars(range(max = 9)))]
    pub scale: u8,
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 64)))]
    pub unit: String,
}

/// Operating scope and independently testable expectations for one repository.
/// Omitted pillars remain unassessed. Each declared requirement is evaluated
/// against schema-valid records in the same company.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompanyModel {
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref"=["self"])))]
    pub id: crate::common::PathRef,
    pub as_of: crate::common::IsoDate,
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 15)))]
    pub pillars: Vec<PillarPlan>,
}

/// Maintained work is checked locally. Outsourced work still needs
/// accountable oversight. Planned work remains visible as a gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PillarMode {
    Maintained,
    Planned,
    Outsourced,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PillarPlan {
    pub pillar: crate::common::Pillar,
    pub mode: PillarMode,
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 1000)))]
    pub rationale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref"=["person","role"])))]
    pub owner: Option<crate::common::PathRef>,
    /// Reference to a service agreement or vendor overseeing outsourced work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref"=["vendor","contract","service-level-agreement","agreement-obligation"])))]
    pub provider: Option<crate::common::PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(length(max = 128)))]
    pub requirements: Vec<RecordRequirement>,
}

/// Count documents where every requested field is populated. Arrays
/// require a value in every element. False and zero are valid values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RecordRequirement {
    pub schema: String,
    /// Require the named entity's records, using its exact declared ID in
    /// the record's entity field (or its own id for an entity document).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref"=["entity"])))]
    pub entity: Option<crate::common::PathRef>,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 1000000)))]
    pub minimum: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(length(max = 128)))]
    pub fields: Vec<String>,
}
