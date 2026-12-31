//! A fixed group books the same discrete service slots. A place is a unit
//! of capacity, not an identity. The register contains no participant keys.
use crate::common::{IsoDate, PathRef};
use serde::{Deserialize, Serialize};

/// Each seat carries the same number of visits. One invoice line belongs to
/// one series in its entirety. The capacity applies to each occurrence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct ServiceSeries {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: PathRef,
    /// One exclusive resource such as a lane, room, machine or virtual channel.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["location"])))]
    pub location: PathRef,
    /// The fixed roster and its bookings are established together on this day.
    pub booked_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub capacity: u32,
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub sessions_per_place: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<SeriesLimits>,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub bookings: Vec<SeriesBooking>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<ServiceSession>,
}

/// Explicit mapping to two named usage limits of the selected plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct SeriesLimits {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["pricing-plan"])))]
    pub plan: PathRef,
    pub capacity_dimension: String,
    pub sessions_dimension: String,
}

/// A positive integral invoice quantity reserves that many places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct SeriesBooking {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub customer: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued"])))]
    pub invoice: PathRef,
    /// One-based line number on the issued invoice.
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub line: u32,
    /// Optional aggregate fulfilment of this booking after all sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["execution"])))]
    pub execution: Option<PathRef>,
}

/// One half-open interval. A cancelled slot remains in the schedule. Its
/// replacement has a new key and names the cancelled predecessor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct ServiceSession {
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub key: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<u32>,
    pub scheduled_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("format" = "date-time")))]
    pub starts_at: String,
    #[cfg_attr(feature = "schema", schemars(extend("format" = "date-time")))]
    pub ends_at: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub operator: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancellation: Option<SessionCancellation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<SessionDelivery>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct SessionCancellation {
    pub cancelled_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["incident"])))]
    pub incident: Option<PathRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct SessionDelivery {
    pub recorded_on: IsoDate,
    /// Anonymous place numbers, one per booked place including absences.
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub register: Vec<u32>,
    /// Aggregate count only, with no attributed personal attendance.
    pub attended: u32,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
}
