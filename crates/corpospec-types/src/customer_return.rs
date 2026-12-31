//! Physical returns from an earlier shipment. A request for consideration
//! remains separate from an issued credit, payment and accounting entry.
use crate::{
    common::{IsoDate, PathRef},
    foundation::{Money, Quantity},
};
use serde::{Deserialize, Serialize};

/// One authorization for part or all of one shipped lot, at one receiving
/// location. Choose a separate case for each shipment and lot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct CustomerReturn {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub customer: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["trade-order"])))]
    pub order: PathRef,
    /// The original ship posting. Its execution identifies the order line.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-movement"])))]
    pub shipment: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["item-revision"])))]
    pub item: PathRef,
    pub lot: String,
    /// Receiving location for both the hold and its disposition.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["location"])))]
    pub location: PathRef,
    pub opened_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Unique evidence pointer for this authorization line.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub authorization: PathRef,
    /// Maximum return in the revision's own unit. Does not add to stock.
    pub quantity: Quantity,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(length(max = 4096)))]
    pub events: Vec<ReturnEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<ReturnClaim>,
    /// End of physical handling. Releases unused authorization after this day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_on: Option<IsoDate>,
}

/// All received units stay on hold until released or written off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReturnAction {
    Receive,
    Release,
    WriteOff,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct ReturnEvent {
    pub date: IsoDate,
    /// Shares the daily sequence of the entity's stock movements.
    pub sequence: u32,
    pub kind: ReturnAction,
    pub quantity: Quantity,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub operator: PathRef,
    /// Unique evidence pointer for this posting.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Remedy {
    Credit,
    Refund,
    Replacement,
    Repair,
}

/// An unverified customer request. Recording one never posts a credit,
/// pays a refund, ships a replacement or recognizes an expense.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct ReturnClaim {
    pub requested_on: IsoDate,
    pub kind: Remedy,
    /// Requested net price adjustment, required only for credit or refund.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Money>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
}
