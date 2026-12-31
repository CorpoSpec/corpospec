//! Recurring entitlements tied to dated terms, service evidence and invoices.
//! Contract events and service periods remain separate. A paid invoice is
//! not proof that the customer received or used a service.
use crate::{
    common::{IsoDate, PathRef},
    foundation::Money,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionAction {
    Trial,
    Activate,
    Amend,
    Renew,
    Pause,
    Resume,
    Cancel,
    Terminate,
}

/// A named price list or an explicit contract-specific rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RateBasis {
    List,
    Contract,
}

/// One fixed recurring commitment. Usage and non-recurring charges stay
/// on separate invoice lines. A stated term ends before the renewal date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct SubscriptionTerms {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["pricing-plan"])))]
    pub plan: PathRef,
    pub basis: RateBasis,
    /// Number of paid units, such as seats. Use one for a flat commitment.
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub units: u32,
    /// Agreed price per unit per billing interval, before tax.
    pub unit_price: Money,
    /// First date no longer covered by these terms, unless renewed.
    pub renew_on: IsoDate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct SubscriptionEvent {
    /// Effective at the beginning of this calendar day.
    pub effective_on: IsoDate,
    /// When the decision entered the register. May precede a scheduled change.
    pub recorded_on: IsoDate,
    pub action: SubscriptionAction,
    /// Required for activation, amendment and renewal only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<SubscriptionTerms>,
    /// Exclusive end of a free trial. Required only for a trial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial_until: Option<IsoDate>,
    /// The decision source. Its presence does not attest to its contents.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract", "trade-order", "audit-evidence", "artefact"])))]
    pub evidence: PathRef,
}

/// An independently recorded service interval. Dates include both endpoints.
/// Attach billing and usage separately. Each invoice line and observation
/// can support at most one subscription period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct SubscriptionPeriod {
    pub start: IsoDate,
    pub end: IsoDate,
    pub recorded_on: IsoDate,
    /// Dated activity scoped to this customer for this interval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric-observation"])))]
    pub observation: Option<PathRef>,
    /// A complete billing interval at the agreed price, if billed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued"])))]
    pub invoice: Option<PathRef>,
    /// One-based line number on that invoice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub invoice_line: Option<u32>,
    /// Shared revenue recognition schedule, independent of collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["accrual-schedule"])))]
    pub recognition: Option<PathRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(deny_unknown_fields)]
pub struct Subscription {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub customer: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub contract: PathRef,
    /// Customer metric defining an observation of service activity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub activity_metric: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub events: Vec<SubscriptionEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub periods: Vec<SubscriptionPeriod>,
}
