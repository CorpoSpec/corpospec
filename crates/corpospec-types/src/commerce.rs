//! Revisioned goods and services, commitments, fulfilment, stock and observations.
//! See COMMERCE.md for cross-record checks and the exact arithmetic contract.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    common::{IsoCurrency, IsoDate, PathRef, PostalAddress},
    foundation::{Money, Quantity},
};

/// A physical or logical place where work happens or stock is held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LocationKind {
    Site,
    Warehouse,
    Bin,
    Mobile,
    Virtual,
    Partner,
}

/// One location in an entity's operating network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct Location {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub kind: LocationKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["location"])))]
    pub parent: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<PostalAddress>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
}

/// Stock is tracked only for material and goods.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Material,
    Good,
    Service,
    Digital,
}

/// Material required per one started unit of a manufactured revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct Component {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["item-revision"])))]
    pub item: PathRef,
    pub quantity: Quantity,
}

/// An immutable item specification. A revision can describe a service or a bought-in material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct ItemRevision {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    pub sku: String,
    pub revision: String,
    pub name: String,
    pub kind: ItemKind,
    pub unit: String,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
}

/// Direction relative to the entity making the commitment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TradeSide {
    Buy,
    Sell,
}

/// A dated net price per unit of a revision in one market.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct Offer {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["item-revision"])))]
    pub item: PathRef,
    pub side: TradeSide,
    pub channel: String,
    pub unit_price: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<Quantity>,
    pub valid_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["pricing-plan"])))]
    pub plan: Option<PathRef>,
}

/// An order line uses the price and revision fixed by the accepted offer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct TradeLine {
    pub line: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["offer"])))]
    pub offer: PathRef,
    pub quantity: Quantity,
    pub net: Money,
}

/// Fulfilled means every line was accepted in full.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Open,
    Fulfilled,
    Cancelled,
}

/// One buy or sell commitment with an exact, pre-tax net subtotal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct TradeOrder {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub side: TradeSide,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor", "customer"])))]
    pub party: PathRef,
    pub ordered_on: IsoDate,
    pub due_on: IsoDate,
    pub status: OrderStatus,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub lines: Vec<TradeLine>,
    pub net: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued", "invoice-received"])))]
    pub invoice: Option<PathRef>,
}

/// Physical conversion, inbound acceptance or outbound delivery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ExecutionKind {
    Manufacture,
    Receive,
    Deliver,
}

/// One completed execution. Several receipts or deliveries can satisfy one order line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct Execution {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: ExecutionKind,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["location"])))]
    pub location: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["item-revision"])))]
    pub item: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["trade-order"])))]
    pub order: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    pub started_on: IsoDate,
    pub completed_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub operator: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sop"])))]
    pub procedure: Option<PathRef>,
    pub accepted: Quantity,
    /// Accepted after rework. A subset of accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovered: Option<Quantity>,
    /// Additional production units rejected and kept out of usable stock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected: Option<Quantity>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["incident", "invoice-issued", "invoice-received", "meeting-record", "audit-evidence", "contract"])))]
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub evidence: Vec<PathRef>,
}

/// One append-only change to a lot balance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MovementKind {
    Opening,
    Receive,
    Consume,
    Produce,
    Transfer,
    Ship,
    WriteOff,
}

/// A single lot and positive quantity, ordered by (date, sequence) inside each entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct StockMovement {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub date: IsoDate,
    #[cfg_attr(feature = "schema", schemars(range(max = 4294967295u32)))]
    pub sequence: u32,
    pub kind: MovementKind,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["item-revision"])))]
    pub item: PathRef,
    pub lot: String,
    pub quantity: Quantity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["location"])))]
    pub from: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["location"])))]
    pub to: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["execution"])))]
    pub execution: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["incident", "invoice-issued", "invoice-received", "meeting-record", "audit-evidence"])))]
    pub evidence: Option<PathRef>,
}

/// One direction of an exchange with an external system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BindingDirection {
    Import,
    Export,
}

/// A scoped external dataset, natural key and local target. Contains no credentials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct IntegrationBinding {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["integration"])))]
    pub integration: PathRef,
    pub direction: BindingDirection,
    /// Non-secret local alias, scoped to this integration.
    pub account: String,
    pub dataset: String,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub key_fields: Vec<String>,
    /// Canonical schema slug of each receipt record.
    pub target_schema: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
}

/// Final disposition of a recorded exchange attempt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Succeeded,
    Partial,
    Failed,
}

/// A batch receipt. Each accepted row maps to one distinct local record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct IntegrationRun {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["integration-binding"])))]
    pub binding: PathRef,
    /// Idempotency key unique within the binding.
    pub run_key: String,
    pub started_on: IsoDate,
    pub finished_on: IsoDate,
    pub outcome: RunOutcome,
    #[cfg_attr(feature = "schema", schemars(range(max = 4294967295u32)))]
    pub rows: u32,
    #[cfg_attr(feature = "schema", schemars(range(max = 4294967295u32)))]
    pub rejected: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric-observation", "trade-order", "execution", "stock-movement", "invoice-issued", "invoice-received", "bank-transaction", "channel", "audience-snapshot"])))]
    pub records: Vec<PathRef>,
}

/// A partition of the observed population.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct Dimension {
    pub name: String,
    pub value: String,
}

/// Percentage of started units. Rework, scrap and accepted counts come from linked executions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum YieldCalculation {
    FirstPassYield,
    AcceptanceRate,
    ScrapRate,
    /// Whole-survey responses divided by the invited population, expressed as a percentage.
    SurveyResponseRate,
}

/// An exact, scoped reading with a reporting interval and traceable evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct MetricObservation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric: PathRef,
    pub start: IsoDate,
    pub end: IsoDate,
    pub recorded_on: IsoDate,
    pub value: Quantity,
    /// Optional, closed set of independently checked calculations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculation: Option<YieldCalculation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dimensions: Vec<Dimension>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["execution", "stock-movement", "trade-order", "incident", "meeting-record", "integration-run", "audit-evidence", "invoice-issued", "invoice-received", "bank-transaction", "engagement-survey"])))]
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub evidence: Vec<PathRef>,
}

/// Legacy one-reading file. The path supplies identity where id was omitted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct MetricSample {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric: PathRef,
    pub date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<IsoDate>,
    pub value: ReadingNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<String, SnapshotAnnotation>,
}

/// A monthly row. Null means unavailable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct MonthlyReading {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric: PathRef,
    pub value: ReadingValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A company-level batch recorded during a calendar month.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct MetricMonth {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub period: String,
    pub recorded_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restated_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restated_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance_note: Option<String>,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub values: Vec<MonthlyReading>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<String, SnapshotAnnotation>,
}

/// Preserve integer inputs when round-tripping historical readings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(untagged)]
pub enum ReadingNumber {
    Integer(i64),
    Unsigned(u64),
    Decimal(f64),
}

/// Company-specific scalar metadata, excluded from measurement checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(untagged)]
pub enum SnapshotAnnotation {
    Number(ReadingNumber),
    Text(String),
    Flag(bool),
    Unavailable(()),
}

/// Explicitly distinguish an unavailable reading from an omitted field or zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(untagged)]
pub enum ReadingValue {
    Number(ReadingNumber),
    Unavailable(()),
}

/// Historical report snapshots. Use MetricObservation for new dimensional data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(untagged)]
pub enum MetricSnapshot {
    Single(MetricSample),
    Batch(MetricMonth),
}

#[cfg(test)]
mod tests {
    use super::MetricSnapshot;

    #[test]
    fn snapshots_keep_integer_precision_and_only_accept_scalar_annotations() {
        let input = r#"
metric: metrics/definitions/count
date: "2026-01-01"
value: 9007199254740993
custom:
  balance: -9007199254740993
  unsigned: 18446744073709551615
  audited: true
  annotations: null
  note: observed
"#;
        let snapshot: MetricSnapshot = serde_yaml::from_str(input).unwrap();
        assert_eq!(
            serde_json::to_value(snapshot).unwrap(),
            serde_yaml::from_str::<serde_json::Value>(input).unwrap()
        );
        assert!(
            serde_yaml::from_str::<MetricSnapshot>(&input.replace("observed", "[nested]")).is_err()
        );
    }
}
