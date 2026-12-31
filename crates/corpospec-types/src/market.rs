use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// Shared custom extension types
// ---------------------------------------------------------------------------

/// A changelog entry recording a dated change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ChangelogEntry {
    /// ISO 8601 date on which the change was recorded (YYYY-MM-DD).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<IsoDate>,
    /// Free-form description of what changed and why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
}

// ---------------------------------------------------------------------------
// MarketSizing custom extension types
// ---------------------------------------------------------------------------

/// FX assumption used in market sizing calculations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxAssumption {
    /// Exchange-rate multiplier applied to the source currency. Must be non-negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub rate: Option<f64>,
    /// Basis or source of the rate (e.g. "ECB mid-market 2026-04-15").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    /// Rounding convention applied to converted figures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounding: Option<String>,
}

/// Stated values for TAM/SAM/SOM before calculation.
///
/// Values are strings because they often encode both a number and a unit
/// (e.g. `"€2.5B"`, `"$300M"`). For pure numeric figures, use the
/// canonical `MarketSegment.value` with `currency` at the root.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ValueStated {
    /// Total Addressable Market as originally stated (number + optional unit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tam: Option<String>,
    /// Serviceable Addressable Market as originally stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sam: Option<String>,
    /// Serviceable Obtainable Market as originally stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub som: Option<String>,
}

/// Dual currency pricing plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DualCurrencyPlan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<String>,
}

/// Typed custom extension data for `MarketSizing`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MarketSizingCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_assumption: Option<FxAssumption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_stated: Option<ValueStated>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icp_alignment: Option<String>,
    /// Geography breakdown — keys are region slugs, values are region details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geography_breakdown: Option<BTreeMap<String, serde_json::Value>>,
    /// Segment breakdown — keys are segment slugs, values are segment details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_breakdown: Option<BTreeMap<String, serde_json::Value>>,
    /// SOM breakdown — keys are segment slugs, values are { customers, avg_arr_eur, arr_eur }.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub som_breakdown: Option<BTreeMap<String, serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gdpr_moat_reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_currency_plan: Option<DualCurrencyPlan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changelog: Vec<ChangelogEntry>,
}

// ---------------------------------------------------------------------------
// GtmStrategy custom extension types
// ---------------------------------------------------------------------------

/// Dual pricing plan for multi-currency go-to-market.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DualPricingPlan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_quarter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eur_entity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd_entity: Option<String>,
    /// Per-region billing-entity routing. Free-form object keyed by region
    /// slug (e.g. `dach_eu`, `us`, `uk_rest_world`) mapping to a prose
    /// description of which legal entity invoices that region and in which
    /// currency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_routing: Option<serde_json::Value>,
    /// Per-customer-type tax and VAT compliance rules. Free-form object
    /// keyed by customer class (e.g. `de_b2b`, `eu_b2c`, `non_eu`) mapping
    /// to the tax treatment prose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_compliance: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd_pricing_rationale: Option<String>,
}

/// Content hook for GTM strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContentHook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_icp: Option<String>,
}

/// Typed custom extension data for `GtmStrategy`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GtmCustom {
    /// GDPR moat positioning and competitive advantage details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gdpr_moat: Option<serde_json::Value>,
    /// Expanded discovery channels with regional detail. Free-form object
    /// used when the canonical `discovery_channels` typing is not expressive
    /// enough (per-region breakdowns, VC portfolio lists, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_channels_expanded: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_pricing_plan: Option<DualPricingPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_icp_note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_hooks: Vec<ContentHook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leadership_target_arr_eur: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enterprise_target_arr_eur: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awareness_to_conversion: Option<String>,
    /// Campaign PathRef references.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub campaigns: Vec<String>,
    /// Services pricing PathRef reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub services_pricing: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changelog: Vec<ChangelogEntry>,
}

// ---------------------------------------------------------------------------
// Campaign custom extension types
// ---------------------------------------------------------------------------

/// Typed custom extension data for `Campaign`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CampaignCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_target: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cohort_size: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cohort_geography: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mechanics: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand_effect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_pricing_note: Option<String>,
}

// ---------------------------------------------------------------------------
// Competitor custom extension types
// ---------------------------------------------------------------------------

/// EU data residency offering details for a competitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EuDataResidency {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offering: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Typed custom extension data for `Competitor`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eu_data_residency: Option<EuDataResidency>,
}

// ---------------------------------------------------------------------------
// ICP custom extension types
// ---------------------------------------------------------------------------

/// Typed custom extension data for `Icp`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpCustom {
    /// Buying-behavior detail with regional breakdown or other free-form
    /// structure. Prefer the typed `Icp.buying_behavior` field for the
    /// core shape (decision maker, process, compliance, budget,
    /// discovery channels). This slot is the escape hatch for regional
    /// deltas and ICP-specific extensions that don't fit the typed
    /// schema. Overlaps in concept with `IcpBuyingBehavior` and
    /// `IcpDiscoveryChannels` — do not duplicate data that is already
    /// captured there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buying_behavior_detail: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_sovereignty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_asymmetry: Option<String>,
}

/// Unit in which a market segment is measured. Internally tagged on `kind`.
///
/// Mirrors the Cockpit `MarketUnit` discriminated union (see
/// `cockpit/src/components/onboarding/steps/step-market.tsx`). Currency
/// segments carry an ISO 4217 code; headcount-style segments (users, DAU,
/// MAU, viewers, impressions) carry no additional data; bespoke units use
/// `other` with a free-form label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum MarketUnit {
    /// Revenue / market-spend in a specific currency.
    Currency {
        /// ISO 4217 currency code (e.g. `EUR`, `USD`, `GBP`).
        #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z]{3}$")))]
        code: String,
    },
    /// Total addressable population (registered users or similar).
    Users,
    /// Daily Active Users.
    DailyActiveUsers,
    /// Monthly Active Users.
    MonthlyActiveUsers,
    /// Ad impressions per reporting window.
    Impressions,
    /// Viewers (broadcast / streaming audience).
    Viewers,
    /// Bespoke unit with a free-form label
    /// (e.g. `"households"`, `"clinics"`, `"teams"`).
    Other { label: String },
}

/// Sized market value: an amount paired with its unit.
///
/// `amount` is nullable to support the "do-not-invent" policy — when a
/// segment's size is genuinely unknown, authors set `amount: null` rather
/// than fabricate a figure. The `unit` is always required so consumers know
/// what the (possibly-null) amount would be measured in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MarketValue {
    /// The measured size, or `null` when the segment is declared unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub amount: Option<f64>,
    /// The unit `amount` is measured in.
    pub unit: MarketUnit,
}

/// Market segment (TAM/SAM/SOM).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MarketSegment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Sized value of the segment. `None` means the segment exists
    /// conceptually (e.g. a planned expansion region) but is not yet sized;
    /// prefer `Some(MarketValue { amount: None, unit })` when the unit is
    /// known and only the amount is undetermined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<MarketValue>,
    pub methodology: String,
}

/// TAM/SAM/SOM market sizing model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MarketSizing {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Human-readable name. Recommended but optional for backward
    /// compatibility — some market-sizing files derive their title from
    /// `id` or a surrounding markdown file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<IsoDate>,
    /// Customer profiles covered by the estimate. When linked, the model
    /// must be dated on or after each distinct profile snapshot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["icp"])))]
    pub icps: Vec<PathRef>,
    pub currency: IsoCurrency,
    pub tam: MarketSegment,
    pub sam: MarketSegment,
    pub som: MarketSegment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<MarketSizingCustom>,
}

/// Go-to-market model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum GtmModel {
    ProductLedGrowth,
    SalesLed,
    CommunityLed,
    PartnerLed,
    ViralOrganic,
    ContentLed,
    Hybrid,
    LocationBased,
    BidProposal,
    RfpResponse,
    BrokerMediated,
    Franchise,
    TradeShow,
    DealerNetwork,
}

/// Target market segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TargetSegment {
    /// Prose summary of the target segment (who they are, what they do).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Geographic focus. Free-form prose (e.g. `"DE + US co-primary; DACH adjacent"`).
    /// Not constrained to ISO country codes because real GTMs mix regions,
    /// tiers, and adjacency notes. Prefer ISO 3166-1 alpha-2 codes where
    /// the scope fits (`"DE, AT, CH"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geography: Option<String>,
    /// Company-stage focus. Free-form because real GTMs mix stage ranges
    /// and employee-count bands (e.g. `"pre-incorporation to Series A
    /// (founders); established 50-5,000 employees (leadership)"`).
    /// Prefer kebab-case stage slugs (`pre-seed`, `seed`, `series-a`,
    /// `series-b`, `series-c`, `growth`, `mature`) plus headcount range
    /// when both apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_phase_1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_phase_2: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["icp"])))]
    pub icp_reference: Option<PathRef>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["icp"])))]
    pub co_primary_icp_references: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["icp"])))]
    pub secondary_icp_reference: Option<PathRef>,
}

/// Pricing model type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum PricingModel {
    Freemium,
    FreemiumPlusUsage,
    Subscription,
    SubscriptionPlusUsage,
    UsageBased,
    Enterprise,
    Hybrid,
    Retail,
    PerUnit,
    ProjectBased,
    Licensing,
    HourlyRate,
    Auction,
    CostPlusPricing,
}

/// A single pricing tier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PricingTier {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub price_monthly: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employee_access: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_markup: Option<String>,
}

/// Discount program within pricing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DiscountProgram {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Usage-based pricing configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UsageBasedPricing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub margin_target_longterm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_strategy: Option<String>,
}

/// Pricing configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Pricing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<PricingModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_tier: Option<String>,
    #[serde(default)]
    pub tiers: Vec<PricingTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub base_price_monthly: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub target_arr_per_customer: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing_direction: Option<String>,
    #[serde(default)]
    pub discount_programs: Vec<DiscountProgram>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing_rationale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_based_pricing: Option<UsageBasedPricing>,
}

/// Partnership discovery channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DiscoveryPartnership {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub mechanism: Vec<String>,
}

/// Discovery channels configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DiscoveryChannels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub community: Vec<String>,
    #[serde(default)]
    pub content: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partnership: Option<DiscoveryPartnership>,
}

/// Viral growth mechanics configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ViralMechanics {
    /// Target k-factor (invitees converted per existing user). Values in
    /// `[0.0, 3.0]` — anything above 3.0 is almost certainly a modelling
    /// error for normal product growth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 3.0)))]
    pub k_factor_target: Option<f64>,
    /// Named viral loops in the product (invite → sign-up → invite, etc.).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viral_loops: Vec<String>,
    /// Specific invite mechanics (deep links, referral codes, group creation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invite_mechanics: Vec<String>,
}

/// A stage in a user growth funnel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FunnelStage {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Conversion target from this stage to the next, as a proportion in
    /// `[0.0, 1.0]` (e.g. `0.4` = 40% stage-to-stage conversion).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub conversion_target: Option<f64>,
}

/// User growth funnel definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GrowthFunnel {
    pub stages: Vec<FunnelStage>,
}

/// Go-to-market strategy definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Go-to-Market Strategy"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GtmStrategy {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Human-readable name. Recommended but optional for backward
    /// compatibility — some repos derive the title from `id` or front-matter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<IsoDate>,
    /// Sizing snapshot informing the strategy, dated no later than its as_of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["market-sizing"])))]
    pub market_sizing: Option<PathRef>,
    /// Distinct market profiles considered as of the strategy date.
    /// Each profile retains its own relationship type, including partners.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["competitor"])))]
    pub competitive_landscape: Vec<PathRef>,
    /// Canonical GTM model (typed enum).
    pub model: GtmModel,
    /// Primary acquisition channels, in priority order. Free-form slugs
    /// (e.g. `developer-community`, `executive-network`, `dach-ecosystem`,
    /// `content-marketing`, `open-source`, `vc-accelerator-partnerships`)
    /// — kebab-case recommended but not enforced because real GTMs use
    /// idiosyncratic channel names.
    #[serde(default)]
    pub primary_channels: Vec<String>,
    /// Secondary channels, same shape as `primary_channels`.
    #[serde(default)]
    pub secondary_channels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_segment: Option<TargetSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_channels: Option<DiscoveryChannels>,
    /// Canonical typed pricing. Mirrors `Monetization.pricing` — the same
    /// `Pricing` struct is referenced from both pillars. For free-form
    /// addenda (per-region parity, OSS thresholds, currency rationale),
    /// use `custom.pricing_detail`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing: Option<Pricing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viral_mechanics: Option<ViralMechanics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funnel: Option<GrowthFunnel>,
    /// PathRef to the monetization entity that realises this GTM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["monetization"])))]
    pub monetization: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<GtmCustom>,
}

/// Campaign type discriminator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum CampaignType {
    BrandBuilding,
    Acquisition,
    Retention,
    Engagement,
    Product,
}

/// Campaign status lifecycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum CampaignStatus {
    Planned,
    Active,
    Paused,
    Completed,
    Cancelled,
}

/// Campaign admission model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum CampaignAdmission {
    Open,
    Application,
    InviteOnly,
    Vouching,
    Selective,
}

/// Campaign eligibility criteria.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CampaignEligibility {
    #[serde(default)]
    pub criteria: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission: Option<CampaignAdmission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub capacity: Option<i64>,
}

/// Campaign budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CampaignBudget {
    /// ISO 4217 currency for all budget fields on this struct.
    pub currency: IsoCurrency,
    /// Total campaign budget over its lifetime, in `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub total: Option<f64>,
    /// Monthly run-rate spend, in `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub monthly: Option<f64>,
    /// Target (or achieved) cost per acquisition in `currency`. Canonical
    /// name for what is sometimes written as `cpa`; always use
    /// `cost_per_acquisition` in YAML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub cost_per_acquisition: Option<f64>,
    /// Free-form budget notes (assumptions, derivation, cohort-size effects).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Marketing campaign definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Campaign {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    #[serde(rename = "type")]
    pub campaign_type: CampaignType,
    pub status: CampaignStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eligibility: Option<CampaignEligibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<CampaignBudget>,
    /// Campaign start date (ISO 8601, YYYY-MM-DD). Optional; campaigns in
    /// `planned` status may omit dates until scheduled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<IsoDate>,
    /// Campaign end date (ISO 8601, YYYY-MM-DD). Optional; open-ended
    /// campaigns (retention, always-on brand) omit this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<IsoDate>,
    /// Planned duration in months. Informational; for precise boundaries
    /// use `start_date` and `end_date`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub duration_months: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_mechanism: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CampaignCustom>,
}

// ---------------------------------------------------------------------------
// Competitor profiles (market/competitors/)
// ---------------------------------------------------------------------------

/// Relationship classification of a competitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum CompetitorRelationship {
    DirectCompetitor,
    IntegrationPartner,
    CautionaryReference,
    ReferenceCompany,
    /// Shares a category with the company but does not compete directly
    /// (e.g. a distant incumbent that defines the category but targets a
    /// different segment). Useful for anchoring positioning without
    /// overstating threat.
    Category,
}

/// Threat level a competitor poses. Ordered from least to most urgent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ThreatLevel {
    /// Not a meaningful threat (dormant, adjacent, strategically irrelevant).
    None,
    /// Known but not pressing (slow growth, small footprint).
    Low,
    /// Active competitor with overlapping wedge.
    Medium,
    /// Direct, well-funded, fast-moving.
    High,
    /// Wedge is identical; a loss here is existential.
    Existential,
}

/// Funding round details for a competitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorFundingRound {
    /// Round type. Free-form because sources report inconsistently
    /// (`"Series B"`, `"pre-seed"`, `"IPO"`, `"Direct Listing"`,
    /// `"convertible"`, `"grant"`). Prefer kebab-case where possible
    /// (`pre-seed`, `seed`, `series-a` … `series-d-plus`, `ipo`, `debt`,
    /// `convertible`, `grant`, `crowdfunding`).
    #[serde(rename = "type")]
    pub round_type: String,
    /// Round amount in the competitor's reporting currency (see
    /// `CompetitorFunding.currency`). Non-negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub amount: Option<i64>,
    /// Round close date. String because sources report at mixed precision
    /// (`"2024"`, `"2024-10"`, `"2024-10-09"`). Prefer full ISO 8601 where
    /// known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Source of the funding information (press release URL, Crunchbase,
    /// PitchBook, SEC filing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Competitor funding information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorFunding {
    /// Current funding stage. Free-form because sources report
    /// inconsistently (`"series-b"`, `"series-c (pre-shutdown)"`,
    /// `"late"`, `"public"`, `"growth"`, `"mature"`, `"unknown"`,
    /// `"private"`). Prefer kebab-case where it applies (`pre-seed`,
    /// `seed`, `series-a`, `series-b`, `series-c`, `series-d-plus`,
    /// `late-stage`, `growth`, `ipo`, `exit`, `shutdown`).
    pub stage: String,
    /// Total capital raised to date, in `currency`. Non-negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub total_raised: Option<i64>,
    /// ISO 4217 currency for `total_raised`, `valuation`, `arr`, and
    /// `last_round.amount`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_round: Option<CompetitorFundingRound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funding_source: Option<String>,
    /// Last known valuation, in `currency`. Non-negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub valuation: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valuation_source: Option<String>,
    /// Annualised recurring revenue as reported to investors at the last
    /// funding round. Distinct from `CompetitorTraction.arr`, which
    /// captures current/public ARR figures. Load-bearing when set —
    /// always pair with `arr_source`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub arr: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arr_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notable_investors: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Competitor product information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorProduct {
    /// Product lifecycle stage. Free-form because real competitors
    /// publish mixed descriptors (`"production"`, `"public alpha (v0.2.5)"`,
    /// `"invitation-only alpha"`, `"shutdown"`, `"mature"`, `"growth"`).
    /// Prefer kebab-case where it fits (`concept`, `alpha`, `beta`, `ga`,
    /// `mature`, `sunset`, `discontinued`).
    pub stage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_features: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub architecture: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_source: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_standard: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub feature_ratings: BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distribution: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
}

/// Competitor target market.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorTargetMarket {
    /// Primary segment the competitor targets (e.g. `"SMB"`, `"prosumers"`).
    pub segment: String,
    /// Company-size focus. Free-form because sources use employee ranges,
    /// revenue bands, or descriptive prose (`"1-10"`, `"10-2,000 employees"`,
    /// `"solo to small teams"`). Prefer employee ranges where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_size: Option<String>,
    /// Prose description of what the competitor focuses on. Free-form
    /// because this captures the competitor's positioning in their own
    /// words (`"Fantasy roster management within the official tournament
    /// experience"`). Do not attempt to classify into categorical buckets
    /// — the nuance is the value.
    pub focus: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_case: Option<String>,
    /// Geographic coverage. Free-form (`"Global, strongest in US and
    /// Europe"`, `"DACH primary, English markets secondary"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geography: Option<String>,
}

/// Competitor traction metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorTraction {
    // GitHub metrics
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_stars: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_forks: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars_timeframe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub npm_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord: Option<bool>,
    // SaaS metrics
    /// Current or most-recently-reported public ARR. Distinct from
    /// `CompetitorFunding.arr`, which is the ARR reported to investors
    /// at the last funding round. Use `arr_date` and `arr_source` to
    /// qualify the figure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arr: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arr_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arr_growth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companies_on_platform: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_flows_through_platform: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_ad_campaigns: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combined_ad_spend_daily: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub largest_customer_mrr: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website_monthly_visits: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website_visits_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website_traffic_source: Option<String>,
}

/// A pricing tier in a competitor's pricing model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorPricingTier {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub price: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Competitor pricing model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorPricing {
    /// Pricing model description. Free-form because sources report
    /// inconsistently and often combine models (`"Per-user subscription
    /// with edition-based tiering"`, `"Freemium with hub-based tiered
    /// pricing"`, `"House-edge margin on real-money wagers"`). Prefer
    /// kebab-case slugs where the model is clean (`free`, `freemium`,
    /// `subscription`, `usage-based`, `transactional`, `one-time`,
    /// `hybrid`, `custom`, `opaque`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tiers: Vec<CompetitorPricingTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub includes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub revenue_share: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revenue_share_notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_tier: Option<CompetitorPricingTier>,
}

/// Competitor profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Competitor {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_name: Option<String>,
    /// Primary public website URL.
    #[cfg_attr(feature = "schema", schemars(extend("format" = "uri")))]
    pub website: String,
    /// Competitive tier in this company's layered market model. A lower
    /// number denotes closer competition; `1` is typically the direct
    /// head-to-head layer, `2` adjacent, `3` aspirational reference, etc.
    /// The exact meaning is company-specific.
    pub layer: i64,
    pub category: String,
    pub relationship: CompetitorRelationship,
    pub as_of: IsoDate,
    pub description: String,
    /// Year (or year-month) the company was founded. String rather than
    /// `IsoDate` because sources report at mixed precision (`"2013"`,
    /// `"2026-02"`, `"2024-10-09"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founded: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headquarters: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Year-month (or full date) the company shut down, if applicable.
    /// String for the same mixed-precision reason as `founded`
    /// (e.g. `"2024-12"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutdown_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acquirer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_size: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funding: Option<CompetitorFunding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<CompetitorProduct>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_market: Option<CompetitorTargetMarket>,
    /// Technology stack — keys are layer names, values are descriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub technology: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traction: Option<CompetitorTraction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing: Option<CompetitorPricing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub core_features: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planned_features: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strengths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weaknesses: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub competitive_advantages: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategic_relevance: Option<String>,
    /// How severe a threat this competitor poses to the company's wedge.
    /// Separate from `layer` (which measures closeness) because a distant
    /// competitor can still be highly threatening, and a close competitor
    /// can be strategically irrelevant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threat_level: Option<ThreatLevel>,
    /// Short statement of the structural reason the company wins against
    /// this competitor. Contrast with `strategic_relevance` (which explains
    /// *why* we track them) and `competitive_advantages` (which is a
    /// feature-level list). One sentence; pitch-ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_we_win: Option<String>,
    /// `true` when this competitor is the canonical representative of its
    /// category — the name an investor or customer reaches for first. At
    /// most one competitor per category should set this to `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_representative: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration_opportunity: Option<String>,
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CompetitorCustom>,
}

// ---------------------------------------------------------------------------
// Ideal Customer Profiles (market/icp/)
// ---------------------------------------------------------------------------

/// ICP priority level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IcpPriority {
    CoPrimary,
    Primary,
    Secondary,
    Tertiary,
}

/// ICP lifecycle status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IcpStatus {
    Active,
    Inactive,
    Deprecated,
}

/// Stage range for an ICP segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpStageRange {
    /// Starting stage (inclusive). Free-form because real ICPs mix
    /// company stages (`pre-seed`, `seed`, `series-a`) with descriptive
    /// bands (`"pre-incorporation"`, `"established 50-500 employees"`).
    /// Prefer kebab-case stage slugs where they apply.
    pub start: String,
    /// Ending stage (inclusive). Same shape as `start`.
    pub end: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
}

/// Vertical market focus phases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpVertical {
    pub phase_1: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_1_rationale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_2: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_2_rationale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_2_trigger: Option<String>,
}

/// Geographic focus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpGeography {
    pub primary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
}

/// ICP pain point definition (superset for singular and layered variants).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpPainPoint {
    pub primary: String,
    pub description: String,
    /// Positioning clarification — what users might *think* is the pain
    /// but isn't. Used to sharpen messaging against common misreads
    /// ("they think the problem is X; it's actually Y").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_the_pain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tertiary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tertiary_description: Option<String>,
}

/// Demographics for an ICP sub-segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SubSegmentDemographics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_range: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_employer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Typical company size for this sub-segment. Free-form to capture
    /// employee ranges (`"1-10"`, `"50–500 employees"`) or descriptive
    /// bands (`"solo"`, `"solo to small teams"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_size: Option<String>,
}

/// Psychographics for an ICP sub-segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SubSegmentPsychographics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motivation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_adoption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_tolerance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_note: Option<String>,
}

/// ICP sub-segment definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpSubSegment {
    pub name: String,
    pub description: String,
    /// GTM phase this sub-segment belongs to. Small integer `[1, 5]`.
    /// Phase 1 is the first-to-target cohort; higher phases activate
    /// as the product matures (post-PMF expansion, vertical-adjacent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 5)))]
    pub phase: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demographics: Option<SubSegmentDemographics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub psychographics: Option<SubSegmentPsychographics>,
}

/// Partnership channel within ICP discovery channels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpPartnershipChannel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mechanism: Vec<String>,
}

/// ICP discovery channels configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpDiscoveryChannels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub community: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partnership_channel: Option<IcpPartnershipChannel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awareness_to_conversion: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vc_portfolio: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub executive_network: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub direct: Vec<String>,
}

/// ICP budget information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpBudget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_price: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enterprise_price: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub willingness_to_pay: Option<String>,
}

/// ICP buying behavior.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpBuyingBehavior {
    /// Who signs the purchase (e.g. `"Founder / CEO"`, `"CFO with CTO
    /// influence"`). Optional because many SMB and PLG motions have no
    /// clearly separate decision-maker from the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_maker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_process: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compliance_note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compliance_requirements: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_channels: Option<IcpDiscoveryChannels>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<IcpBudget>,
}

/// An exclusion entry in the anti-ICP definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpExclusion {
    pub name: String,
    pub description: String,
}

/// An explicit non-exclusion in the anti-ICP definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpNonExclusion {
    pub name: String,
    pub reason: String,
}

/// Anti-ICP definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpAntiIcp {
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusions: Vec<IcpExclusion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualifying_criterion: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explicit_non_exclusions: Vec<IcpNonExclusion>,
}

/// A stage in the ICP value progression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ValueProgressionStage {
    pub role: String,
    pub value: String,
}

/// Prior context for a derived ICP override.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpPriorContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_employer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layoff_context: Option<String>,
}

/// Motivation override for a derived ICP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpMotivation {
    /// Primary motivation driving adoption (e.g. `"Build a sustainable
    /// solo business without a cofounder"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<String>,
    /// Secondary motivation that reinforces the primary (e.g. `"Avoid
    /// the employer drift that pushed them out"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    /// Emotional subtext — the feeling the product resolves, not the
    /// utility (e.g. `"Agency restored after layoff"`). Kept distinct
    /// from functional motivations because it drives messaging tone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emotional: Option<String>,
}

/// Additional need entry for a derived ICP override.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpAdditionalNeed {
    pub name: String,
    pub description: String,
}

/// Override fields for a derived ICP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IcpOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_segment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_segment_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_context: Option<IcpPriorContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motivation: Option<IcpMotivation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_needs: Vec<IcpAdditionalNeed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_note: Option<String>,
}

/// Ideal Customer Profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Ideal Customer Profile"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Icp {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    pub priority: IcpPriority,
    pub as_of: IsoDate,
    pub status: IcpStatus,
    pub description: String,
    /// Rationale for why this ICP was chosen — typically references the
    /// strategic logic (market pull, founder fit, distribution advantage)
    /// and should pair with `bdr_reference` where a decision record exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_reference: Option<PathRef>,
    // Inheritance (for derived ICPs)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["icp"])))]
    pub inherits_from: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inheritance_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrides: Option<IcpOverrides>,
    // Segmentation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_range: Option<IcpStageRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical: Option<IcpVertical>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geography: Option<IcpGeography>,
    /// Singular pain point (founder ICP shape). Legacy naming from
    /// single-pain ICP definitions. Prefer the plural `pain_points` form
    /// in new ICPs; both exist to accommodate the two historical shapes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pain_point: Option<IcpPainPoint>,
    /// Layered pain points (leadership ICP shape). Despite the plural
    /// name, the value is still an `IcpPainPoint` which already carries
    /// `primary` / `secondary` / `tertiary` slots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pain_points: Option<IcpPainPoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_segments: Vec<IcpSubSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buying_behavior: Option<IcpBuyingBehavior>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anti_icp: Option<IcpAntiIcp>,
    /// Value progression — keys are stage names (e.g. pre_seed, adoption).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_progression: Option<BTreeMap<String, ValueProgressionStage>>,
    // Derived ICP extras
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discovery_channels_additional: Vec<String>,
    /// ICP-specific note about how this segment fits into TAM/SAM/SOM —
    /// segment share, expected ACV, conversion assumptions. Keeps the
    /// link between an ICP and the market-sizing model without duplicating
    /// the sizing numbers here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market_sizing_note: Option<String>,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<IcpCustom>,
}

// ---------------------------------------------------------------------------
// Professional services pricing (market/services-pricing.yaml)
// ---------------------------------------------------------------------------

/// Day rate range for a professional service.
///
/// `min` and `max` bound the rate in `currency`. The schema does not
/// cross-validate that `min <= max`; that invariant is enforced at the
/// validator layer so downstream consumers can still deserialise
/// historical or partial data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DayRate {
    /// Minimum day rate in `currency`. Non-negative.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub min: f64,
    /// Maximum day rate in `currency`. Non-negative.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub max: f64,
    pub currency: IsoCurrency,
}

/// A professional service offering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ServiceDefinition {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_rate: Option<DayRate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engagement_model: Option<String>,
    /// Typical engagement duration. Either an ISO 8601 duration literal
    /// (`P1W`, `P2W`, `PT8H`) or free-form range prose
    /// (`"5-20 days"`, `"Monthly retainer (minimum 3 months)"`).
    /// Kept as `String` because real services quote durations both ways.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typical_duration: Option<String>,
}

/// Capacity constraints for professional services.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CapacityConstraints {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Hard upper bound on the number of concurrent client engagements
    /// this offering can absorb. Must be at least `1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub max_concurrent_engagements: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role", "org-structure", "person"])))]
    pub staffing_reference: Option<PathRef>,
}

/// Planned day-rate range in a target currency (e.g. USD rates staged
/// for activation alongside the primary currency).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PlannedDayRate {
    /// Minimum planned day rate. Non-negative.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub min: f64,
    /// Maximum planned day rate. Non-negative.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub max: f64,
}

/// Services-pricing dual-currency plan — lighter than `DualPricingPlan`
/// because services-pricing needs only routing and tax-compliance detail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ServicesDualPricingPlan {
    /// Legal entity invoicing in EUR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eur_entity: Option<String>,
    /// Legal entity invoicing in USD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd_entity: Option<String>,
    /// Per-region routing. See `DualPricingPlan.customer_routing`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_routing: Option<serde_json::Value>,
    /// Per-customer-type tax compliance rules.
    /// See `DualPricingPlan.tax_compliance`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_compliance: Option<serde_json::Value>,
}

/// Typed custom extension data for `ServicesPricing`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ServicesPricingCustom {
    /// Primary billing currency for the services catalogue. Informational;
    /// the canonical currency lives on each `DayRate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<IsoCurrency>,
    /// Narrative around currency choice and activation timing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency_note: Option<String>,
    /// Planned USD day-rate ranges staged for post-activation pricing.
    /// Keys are service slugs; values are planned min/max rates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_rates_usd_planned: Option<BTreeMap<String, PlannedDayRate>>,
    /// Dual-currency invoicing plan (which entity bills in which currency,
    /// plus tax treatment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_pricing_plan: Option<ServicesDualPricingPlan>,
    /// Escape hatch for company-specific extensions not covered above.
    /// Prefer promoting fields here into typed form when they recur.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Professional services pricing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ServicesPricing {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub services: Vec<ServiceDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity_constraints: Option<CapacityConstraints>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nrr_classification: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<ServicesPricingCustom>,
}

// ---------------------------------------------------------------------------
// Monetization (market/monetization/)
// ---------------------------------------------------------------------------

/// Revenue model type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RevenueModel {
    AdBased,
    Subscription,
    InAppPurchase,
    Freemium,
    FreemiumPlusUsage,
    Marketplace,
    TransactionFee,
    Hybrid,
    ProfessionalServices,
    Retainer,
    Hourly,
    CostPlus,
    Commission,
    Royalty,
    FranchiseFee,
    Rental,
    DonationGrant,
    ManagementFee,
}

/// Ad format type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AdFormat {
    Banner,
    Interstitial,
    Rewarded,
    Native,
}

/// Placement of an ad within the product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AdPlacement {
    pub format: AdFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// Ad monetization strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AdStrategy {
    /// Ad networks this strategy monetises through. Free-form because
    /// networks use publicly branded names (`"Google AdMob"`, `"AppLovin"`,
    /// `"IronSource"`, `"Unity Ads"`, `"Meta Audience Network"`,
    /// `"Google AdSense"`). Kebab-case slugs are also acceptable
    /// (`admob`, `applovin`, `ironsource`, `unity-ads`,
    /// `meta-audience`, `google-adsense`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placements: Vec<AdPlacement>,
    /// Target CPM. Non-negative (the `amount` field of `MonetaryAmount`
    /// is not range-constrained at the schema level because
    /// `MonetaryAmount` is shared; rely on validator checks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpm_target: Option<MonetaryAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub fill_rate_target: Option<f64>,
}

/// Kind of reward a referral tier (or incentive) grants. Internally tagged
/// on `kind`. Cash/credit variants carry a currency amount; duration-style
/// rewards (ad-free days, trial extensions) use `duration_days` on the
/// owning [`Reward`]; cosmetic / badge rewards carry only a description.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RewardKind {
    /// N days without ads. Pair with `duration_days` on [`Reward`].
    AdFreeDays,
    /// Extension of a trial / premium period. Pair with `duration_days`.
    TrialExtension,
    /// Discount on a paid plan. `percent` is `[0.0, 100.0]`.
    Discount {
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
        percent: f64,
    },
    /// Cash payout.
    Cash {
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
        amount: f64,
        #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z]{3}$")))]
        currency: String,
    },
    /// In-app credit / store credit.
    Credit {
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
        amount: f64,
        #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z]{3}$")))]
        currency: String,
    },
    /// Profile badge or achievement.
    Badge,
    /// Cosmetic unlock (skin, theme, avatar) with no gameplay impact.
    Cosmetic,
    /// Physical merchandise.
    PhysicalItem,
    /// Bespoke reward with a free-form label.
    Other { label: String },
}

/// Typed reward grant. Replaces the earlier prose-only `reward: String` +
/// `reward_days: i64` pair: structured so downstream consumers (analytics,
/// payroll, legal review) can reason about the economic shape without
/// parsing prose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Reward {
    /// Structured type of reward.
    #[serde(flatten)]
    pub kind: RewardKind,
    /// Duration in days (used with `AdFreeDays` and `TrialExtension`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub duration_days: Option<i64>,
    /// Customer-facing description (e.g. `"Three months ad-free"`). Derived
    /// when possible, but authors may override for tone/localisation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A tier in a referral reward program.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReferralTier {
    /// Referral count at which this tier unlocks. Zero is permitted as the
    /// baseline tier — the "no referrals → standard ad experience" row —
    /// because authors often want the baseline ad/paywall state captured
    /// alongside the earned tiers.
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub threshold: i64,
    /// Structured reward granted at this tier.
    pub reward: Reward,
}

/// Referral reward program configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReferralProgram {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tiers: Vec<ReferralTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking_method: Option<String>,
}

/// Monetization entity describing how a product generates revenue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Monetization {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Human-readable name. Recommended but optional for backward
    /// compatibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Canonical revenue model (typed enum). Distinct from `Pricing.model`
    /// (`PricingModel`): `RevenueModel` classifies *how money is made*
    /// at the business-model level (ad-based, subscription, marketplace…),
    /// while `Pricing.model` describes *how the price is structured*
    /// (freemium, tiered, usage-based…). Both can coexist.
    pub model: RevenueModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ad_strategy: Option<AdStrategy>,
    /// Pricing configuration. Shares the same `Pricing` struct used by
    /// `GtmStrategy.pricing` — a monetization and its GTM must agree on
    /// tiers, prices, and usage-based unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing: Option<Pricing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referral_program: Option<ReferralProgram>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
}
