use serde::{Deserialize, Serialize};

use crate::common::*;

/// Metric unit type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum MetricUnit {
    Currency,
    Count,
    Ratio,
    Percentage,
    Days,
    Months,
    Hours,
    Weight,
    Volume,
    Area,
    Score,
    #[serde(rename = "nps")]
    Nps,
    Units,
    #[serde(rename = "bps")]
    Bps,
}

/// Metric direction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum MetricDirection {
    Up,
    Down,
    Neutral,
}

/// Metric frequency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum MetricFrequency {
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Annually,
}

/// Upstream system that produces the metric value.
///
/// Choose the system that supplies the reading, such as a database or
/// payment processor.
/// Use `Custom` for in-house systems, internal services, or anything not yet
/// enumerated. `Other` is reserved as a forward-compatible escape hatch for
/// systems that are not yet part of the canonical list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum MetricSourceSystem {
    Manual,
    Postgres,
    Snowflake,
    Bigquery,
    Redshift,
    Clickhouse,
    Mixpanel,
    Amplitude,
    Posthog,
    Stripe,
    Quickbooks,
    Xero,
    Datev,
    Lexoffice,
    Hubspot,
    Salesforce,
    Custom,
    Other,
}

/// Metric data source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MetricSource {
    /// Upstream system that produces the metric value (e.g. `stripe`,
    /// `postgres`, `quickbooks`). Use `custom` for in-house systems.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<MetricSourceSystem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["integration"])))]
    pub integration: Option<PathRef>,
    /// Query or expression used to retrieve the metric from `system`. The
    /// dialect is implied by `system` — e.g. SQL for `postgres`/`snowflake`/
    /// `bigquery`/`redshift`/`clickhouse`, the Stripe API surface for
    /// `stripe`, the product-analytics query language for `mixpanel`/
    /// `amplitude`/`posthog`, or a free-form expression for `manual`/`custom`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

/// Metric definition with formula, source, and standards mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Metric Definition"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MetricDefinition {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abbreviation: Option<String>,
    pub description: String,
    /// Arithmetic formula used to compute the metric. Variable placeholders
    /// reference other metrics by PathRef and are written as `${metric_id}`
    /// (e.g. `${metrics/definitions/mrr} * 12`) or, for locally-scoped
    /// parameters, `{variable}` (e.g. `{revenue} - {cogs}`). Free-form
    /// operators (`+`, `-`, `*`, `/`, parentheses, common aggregations) are
    /// permitted; the formula is descriptive, not executable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// If set, every linked observation must declare and reproduce this
    /// calculation from its source records. The formula stays descriptive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculation: Option<crate::commerce::YieldCalculation>,
    pub unit: MetricUnit,
    pub direction: MetricDirection,
    pub frequency: MetricFrequency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<MetricSource>,
    /// Mapping to an XBRL taxonomy concept. Expected format is either a
    /// qualified concept name (e.g. `us-gaap:Revenues`, `ifrs-full:Revenue`)
    /// or a registry URL pointing at the concept definition (e.g.
    /// `https://xbrl.us/concepts/Revenues`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xbrl_mapping: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub related_metrics: Vec<PathRef>,
    /// Mapping to an ISO 30414 (Human Capital Reporting) section. Expected
    /// format is a section reference like `ISO 30414 §4.1` or a registry URL
    /// pointing at the section definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iso_30414_mapping: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Retention cohort — a group of users acquired in a specific period, tracked
/// through their lifecycle. Each row in `retention` records how many of the
/// original cohort were still active at a given period offset (month 0, 1,
/// 2, …) and the implied retention rate. Used to build retention curves and
/// derive metrics like net dollar retention.
///
/// Scope: many per company, one file per cohort. Lives at
/// `metrics/cohorts/<slug>.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Cohort {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    /// Product for which the acquisition group is tracked, if product-specific.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    pub period: IsoDate,
    pub size: u64,
    /// Decimal places in the retained fraction, rounded half up. Omit for
    /// legacy data with varying precision across observations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(max = 9)))]
    pub retention_decimals: Option<u8>,
    pub retention: Vec<CohortPeriod>,
}

/// Retention data for a single period within a cohort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CohortPeriod {
    /// Strictly increasing observation offset. Gaps and reactivation are allowed.
    pub period_offset: u32,
    pub retained: u64,
    /// Fraction of the original cohort active at this offset, from 0 to 1.
    pub retention_rate: f64,
}
