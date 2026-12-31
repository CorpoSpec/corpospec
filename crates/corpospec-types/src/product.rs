use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// Product custom extension types
// ---------------------------------------------------------------------------

/// A positioning change event for the product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PositioningChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
}

/// Roadmap phase detail for a product roadmap custom field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RoadmapPhaseDetail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icp_focus: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headcount: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_metrics: Vec<String>,
}

/// Typed custom extension data for `Product`.
///
/// Used by both product/overview.yaml and product/roadmap.yaml. Fields from
/// the overview (positioning, data_sovereignty, etc.) and from the roadmap
/// (phase_details) are merged into a single struct since both deserialize
/// as `Product`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProductCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positioning: Option<String>,
    /// Data sovereignty posture and competitive context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_sovereignty: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpospec_scope: Option<String>,
    /// Value shift across product stages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_value_shift: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positioning_change: Option<PositioningChange>,
    /// Marketecture diagram definition (stakeholders, capabilities, foundations).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marketecture: Option<serde_json::Value>,
    /// Roadmap phase details (used by product/roadmap.yaml).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phase_details: Vec<RoadmapPhaseDetail>,
}

/// Product development stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ProductStage {
    Concept,
    Prototype,
    Mvp,
    PreRevenue,
    Growth,
    Mature,
    Sunset,
}

/// Target platform for a product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Platform {
    Ios,
    Android,
    Web,
    Desktop,
    Cli,
    Api,
    ProgressiveWebApp,
    Windows,
    Macos,
    Linux,
    PhysicalProduct,
    EmbeddedIot,
    ServiceDelivery,
}

/// Distribution channel for a product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum DistributionChannel {
    AppStore,
    PlayStore,
    WebDirect,
    Enterprise,
    OpenSource,
    Sideload,
    RetailStore,
    Wholesale,
    Distributor,
    FranchiseChannel,
    DirectSales,
    DealerNetwork,
    Broker,
    Catalog,
}

/// Localization configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Localization {
    pub default_language: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
}

/// Phase status within a product roadmap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum PhaseStatus {
    Planned,
    InProgress,
    Complete,
    Cancelled,
}

/// A phase in the product roadmap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProductPhase {
    pub name: String,
    pub status: PhaseStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<Period>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deliverables: Vec<String>,
}

/// Target customer segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TargetCustomer {
    pub priority: String,
    pub segment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["icp"])))]
    pub icp_reference: Option<PathRef>,
}

/// Value proposition definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ValueProposition {
    pub primary_pain: String,
    pub solution: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurement_gap: Option<String>,
}

/// Design principle with anti-pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DesignPrinciple {
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anti_pattern: Option<String>,
}

/// A dimension in a competitive feature matrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FeatureDimension {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Feature matrix defining competitive comparison dimensions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FeatureMatrix {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Product this record describes. Required for per-product files in a collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub dimensions: Vec<FeatureDimension>,
    /// PathRefs to `ProductFeature` records that populate the "our column" of
    /// the matrix. Keeps the feature inventory (`product/features/*.yaml`) as
    /// the single source of truth instead of duplicating feature names on
    /// every matrix dimension. Competitors' feature presence is scored per
    /// dimension on each `Competitor` record separately.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product-feature"])))]
    pub our_features: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<FeatureMatrixCustom>,
}

/// Typed extension fields for FeatureMatrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FeatureMatrixCustom {
    /// Per-dimension metadata (keys are dimension IDs, values are priority/config).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension_meta: Option<std::collections::HashMap<String, serde_json::Value>>,
}

/// Lifecycle status of a product feature.
///
/// Covers the full path from idea to retirement. Authors pick one value that
/// best reflects the current state; no implicit ordering is enforced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum FeatureStatus {
    /// Idea captured, not yet committed to a roadmap.
    Proposed,
    /// Committed to a roadmap, not yet started.
    Planned,
    /// Actively being built.
    InProgress,
    /// Build complete, awaiting review or QA sign-off.
    InReview,
    /// Released to production but not yet generally available.
    Shipped,
    /// Generally available to all users.
    Live,
    /// Still available, scheduled for removal.
    Deprecated,
    /// Removed from the product.
    Sunset,
    /// Work halted by an unresolved dependency or decision.
    Blocked,
}

/// Typed extension fields for ProductFeature.
///
/// Empty scaffold mirroring `FeatureMatrixCustom`. Add typed fields here as
/// feature-specific custom data emerges. Unknown keys are preserved via the
/// untyped `extra` bag and can be promoted to typed fields later.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProductFeatureCustom {
    /// Free-form extension bag. Keys are custom field names, values are
    /// arbitrary JSON. Promote frequently-used keys to typed fields on this
    /// struct and remove them from the bag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<std::collections::HashMap<String, serde_json::Value>>,
}

/// A product feature definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProductFeature {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Current lifecycle state of the feature (proposed through sunset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<FeatureStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<ProductFeatureCustom>,
}

/// Product or service overview.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Product {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tagline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<ProductStage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<Platform>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub distribution: Vec<DistributionChannel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub localization: Option<Localization>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<ProductPhase>,
    /// Summary roadmap phase list for planning visibility. Used by
    /// product/overview.yaml to surface phase names, statuses, and periods
    /// without duplicating deliverables. product/roadmap.yaml carries the
    /// canonical deliverables in `phases`; overview.yaml sets this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roadmap_phases: Option<Vec<ProductPhase>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub technology_stack: Option<std::collections::HashMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("format" = "uri")))]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_customers: Vec<TargetCustomer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_proposition: Option<ValueProposition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub design_principles: Vec<DesignPrinciple>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<ProductCustom>,
}

// ---------------- Feature flags ----------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum FlagConsumer {
    App,
    EdgeFunction,
    BuildTime,
    Worker,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(untagged)]
pub enum FlagValue {
    Bool(bool),
    Number(f64),
    String(String),
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FlagBackend {
    Supabase { table: String },
    LaunchDarkly,
    ConfigCat,
    EnvVar { name: String },
    Other { description: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FeatureFlag {
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers: Vec<FlagConsumer>,
    pub default_value: FlagValue,
    pub current_value: FlagValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_date: Option<crate::common::IsoDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product-feature", "integration"])))]
    pub kill_switch_for: Vec<crate::common::PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<FlagBackend>,
}

/// Registry of runtime feature flags exposed to product surfaces. Each flag
/// records its consumers (clients/services that read it), default and current
/// values, optional kill-switch coverage, and the backend store that resolves
/// it. Companion to product lifecycle milestones (which can flip flags as part
/// of a launch or wind-down checklist).
///
/// Scope: one per product. Lives at `product/feature-flags.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Product Feature Flags"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FeatureFlagRegistry {
    /// PathRef of this record (conventionally `product/feature-flags`).
    /// Optional for back-compat with draft-state payloads that omit the id;
    /// required once the registry is saved as a standalone pillar file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<crate::common::PathRef>,
    /// Product this record describes. Required for per-product files in a collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<FeatureFlag>,
}

// ---------------- Lifecycle ----------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum LifecycleMode {
    Perpetual,
    TimeBound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FlagFlip {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["feature-flag"])))]
    pub flag: crate::common::PathRef,
    pub to_value: FlagValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IntegrationToggle {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["integration"])))]
    pub integration: crate::common::PathRef,
    pub status: crate::integration::IntegrationStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LifecycleMilestone {
    pub name: String,
    pub date: crate::common::IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flag_flips: Vec<FlagFlip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub integration_toggles: Vec<IntegrationToggle>,
}

/// Lifecycle plan for a product — perpetual or time-bound. Captures the
/// ordered milestones that move the product between phases, the feature-flag
/// flips and integration toggles each milestone triggers, and the wind-down
/// checklist for products with a defined sunset.
///
/// Scope: one per product. Lives at `product/lifecycle.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Product Lifecycle"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Lifecycle {
    /// PathRef of this record (conventionally `product/lifecycle`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<crate::common::PathRef>,
    /// Product this record describes. Required for per-product files in a collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    pub mode: LifecycleMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub milestones: Vec<LifecycleMilestone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wind_down_checklist: Vec<String>,
}

// ---------------- ASO ----------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StoreListing {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_description: Option<String>,
    pub full_description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_rating: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_rating: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub screenshots: Vec<crate::common::PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub feature_graphic: Option<crate::common::PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub territories: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promotional_text: Option<String>,
}

/// App Store Optimization (ASO) listings — the per-store metadata that
/// controls how a product surfaces in the Apple App Store and Google Play.
/// One block per store, each carrying name, descriptions, keywords, category,
/// age/content ratings, screenshots, feature graphic, territory list, and
/// promotional text. Source for the values uploaded via App Store Connect /
/// Play Console.
///
/// Scope: one per product. Lives at `product/aso.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Product ASO Listings"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AsoListings {
    /// PathRef of this record (conventionally `product/aso`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<crate::common::PathRef>,
    /// Product this record describes. Required for per-product files in a collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_store: Option<StoreListing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_store: Option<StoreListing>,
}

// ---------------- Localization matrix ----------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum LocaleScope {
    App,
    Landing,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LocaleRow {
    pub code: String,
    pub native_name: String,
    pub script: String,
    #[serde(default)]
    pub rtl: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completeness_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    pub scope: LocaleScope,
}

/// Locale coverage matrix for a product — the list of languages the product
/// ships in, with per-locale completeness, script, RTL flag, and the surfaces
/// (`app`, `landing`, or both) the locale targets. The default language
/// anchors the source-of-truth strings; every other locale is measured against
/// it.
///
/// Scope: one per product. Lives at `product/localization.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Product Localization Matrix"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LocalizationMatrix {
    /// PathRef of this record (conventionally `product/localization`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<crate::common::PathRef>,
    /// Product this record describes. Required for per-product files in a collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    pub default_language: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locales: Vec<LocaleRow>,
}

// ---------------- Platform config ----------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IosConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splash_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_icons: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_scheme: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deep_links: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub universal_links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AndroidConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splash_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_icons: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_scheme: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deep_links: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub universal_links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WebConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splash_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_scheme: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deep_links: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub universal_links: Vec<String>,
}

/// Per-platform launch configuration — splash colour, adaptive icon set, URL
/// scheme, deep links, and universal links — for iOS, Android, and Web. The
/// values that ship into Info.plist, AndroidManifest.xml, and the web app
/// manifest. Optional per platform; only platforms the product targets need
/// to be filled.
///
/// Scope: one per product. Lives at `product/platform-config.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Product Platform Config"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PlatformConfig {
    /// PathRef of this record (conventionally `product/platform-config`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<crate::common::PathRef>,
    /// Product this record describes. Required for per-product files in a collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ios: Option<IosConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android: Option<AndroidConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<WebConfig>,
}
