use serde::{Deserialize, Serialize};

use crate::common::*;

/// Transport or API style declared on an input port.
///
/// Internally tagged on `kind`. The `Other` variant carries a free-form label
/// for bespoke protocols (e.g. `"Git CLI"`, `"WebRTC"`) that don't map onto
/// one of the canonical transports. Prefer the named variants when they fit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Protocol {
    Rest,
    Graphql,
    Grpc,
    Websocket,
    Webhook,
    Postgres,
    S3,
    Ftp,
    Smtp,
    Mqtt,
    Git,
    Webrtc,
    Other { name: String },
}

/// Source of a secret referenced by an integration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum SecretSource {
    /// Environment variable (e.g. `SPORTMONKS_API_TOKEN` read from the
    /// process environment).
    Environment,
    /// External secret manager (Vault, AWS Secrets Manager, GCP Secret
    /// Manager). `ref` is the provider-specific path or name.
    VaultRef { reference: String },
    /// OAuth token negotiated at runtime. No static secret is bound.
    Oauth,
    /// Managed by a cloud provider IAM (e.g. AWS role, GCP workload identity).
    CloudIam,
}

/// Declaration of a credential required by an integration.
///
/// Captures the environment-variable / vault binding without embedding the
/// secret itself. Distinct from connector-specific `config:` because bindings
/// are deployment-environment concerns; config is integration shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SecretBinding {
    /// Environment variable name the connector reads at runtime
    /// (e.g. `SPORTMONKS_API_TOKEN`). Required even when `source` is
    /// `vault-ref` — the deploy layer materialises the binding into the
    /// named env var.
    pub env_var: String,
    /// Where the secret comes from at deployment time.
    pub source: SecretSource,
    /// Short label describing the role of this credential
    /// (e.g. `"api-token"`, `"service-account-json"`, `"webhook-signing-key"`).
    pub role: String,
    /// Optional human description (e.g. who holds the production secret,
    /// rotation cadence, link to runbook).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

// Connector-specific fields use the kind discriminator.

/// Ad-unit format on an ad-network connector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AdUnitFormat {
    Banner,
    Interstitial,
    Rewarded,
    RewardedInterstitial,
    AppOpen,
    Native,
}

/// Target platform for a connector binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ConnectorPlatform {
    Ios,
    Android,
    Web,
    MacOs,
    Windows,
    Linux,
}

/// A single ad unit (e.g. "rewarded video on iOS").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AdUnit {
    pub format: AdUnitFormat,
    pub platform: ConnectorPlatform,
    pub unit_id: String,
}

/// Authentication model for a Supabase connector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "method", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AuthModel {
    Email,
    Phone,
    /// OAuth-based authentication delegated to one or more providers
    /// (e.g. Google, GitHub, Apple). Renamed from the historic `o-auth`
    /// kebab-case rendering to converge on `oauth` everywhere in the spec.
    #[serde(rename = "oauth")]
    OAuth {
        providers: Vec<String>,
    },
    WebAuthn,
    Anonymous,
    Multiple,
}

/// A Supabase edge function binding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EdgeFunction {
    pub name: String,
    /// Cron expression when the function runs on a schedule. `None` for
    /// request-triggered functions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<String>,
}

/// A cron-style schedule bound to a connector task
/// (e.g. Sportmonks daily-ingest).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ScheduleBinding {
    pub name: String,
    pub schedule: String,
}

/// Google AdMob mediation and waterfall configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AdMobConfig {
    /// AdMob publisher id (e.g. `pub-1234567890123456`).
    pub publisher_id: String,
    /// iOS GADApplicationIdentifier (Info.plist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ios_app_id: Option<String>,
    /// Android `com.google.android.gms.ads.APPLICATION_ID` manifest value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android_app_id: Option<String>,
    /// Declared ad units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ad_units: Vec<AdUnit>,
    /// Feature-flag name that disables ad serving entirely at runtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kill_switch_flag: Option<String>,
    /// Registered SKAdNetwork ids (iOS attribution).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skadnetwork_ids: Vec<String>,
    /// App Tracking Transparency prompt copy shown to iOS users.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub att_copy_ios: Option<String>,
}

/// Apple App Store Connect configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AppStoreConnectConfig {
    /// Apple developer team id (10 chars).
    pub team_id: String,
    /// App bundle id (e.g. `com.kickgeist.app`).
    pub bundle_id: String,
    /// App name as stored on App Store Connect.
    pub app_name: String,
    /// Localised display name shown on the home screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Primary App Store category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Age rating (e.g. `"4+"`, `"12+"`, `"17+"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_rating: Option<String>,
    /// Content rating descriptor text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_rating: Option<String>,
    /// Fastlane Fastfile path within the repo, if deploys are fastlane-driven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fastlane_path: Option<String>,
    /// PathRef-like reference to the CI workflow file that ships builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci_workflow_ref: Option<String>,
    /// Territories where the app is available (ISO country codes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub territories: Vec<String>,
}

/// Google Play Console configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GooglePlayConfig {
    /// Application id (e.g. `com.kickgeist.app`).
    pub package_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub min_sdk: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub target_sdk: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub compile_sdk: Option<i64>,
    /// Play Console content rating (e.g. `"Everyone"`, `"Teen"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_rating: Option<String>,
    /// Required age signals (e.g. `["coppa", "gdpr-k"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub age_signals: Vec<String>,
    /// Fastlane Fastfile path for Play releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fastlane_path: Option<String>,
    /// PathRef-like reference to the CI workflow file that ships builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci_workflow_ref: Option<String>,
}

/// Supabase project configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SupabaseConfig {
    pub project_ref: String,
    pub project_id: String,
    pub region: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 11)))]
    pub postgres_major: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edge_functions: Vec<EdgeFunction>,
    pub auth_model: AuthModel,
    #[cfg_attr(feature = "schema", schemars(range(min = 60)))]
    pub jwt_expiry_secs: i64,
    pub realtime_enabled: bool,
    pub storage_enabled: bool,
    pub rls_enabled: bool,
}

/// Sportmonks football data API configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SportmonksConfig {
    /// Env var that holds the API token at runtime. Duplicated here
    /// (alongside `Integration.secret_bindings`) because Sportmonks SDK
    /// usage treats the env var name as configuration, not as a secret.
    pub api_token_env_var: String,
    /// Rate-limit strategy text (e.g. `"3000 requests / hour, burst 10/s"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_policy: Option<String>,
    /// Scheduled ingest jobs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schedules: Vec<ScheduleBinding>,
    /// Kill-switch flag names that can cut traffic to this connector
    /// without a redeploy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kill_switch_flags: Vec<String>,
}

/// GitHub repository configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GitHubConfig {
    pub owner: String,
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<String>,
    /// Relative paths to CI workflow files (e.g.
    /// `[".github/workflows/validate.yml"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ci_workflows: Vec<String>,
}

/// Typed connector-specific configuration. Internally tagged on `kind`.
///
/// Matches the Cockpit `TypedConnectorConfig` union verbatim (see
/// `cockpit/src/components/onboarding/connectors/connector-types.ts`).
/// Connectors not yet typed (Stripe, HubSpot, Linear, PostHog, Cloudflare,
/// Segment, Mixpanel) remain on `Integration.config: serde_json::Value`
/// until each earns a variant here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ConnectorConfig {
    Admob(AdMobConfig),
    Appstoreconnect(AppStoreConnectConfig),
    Googleplay(GooglePlayConfig),
    Supabase(SupabaseConfig),
    Sportmonks(SportmonksConfig),
    Github(GitHubConfig),
}

/// Integration direction type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IntegrationType {
    Source,
    Destination,
    Bidirectional,
}

/// Integration lifecycle status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IntegrationStatus {
    Draft,
    Planned,
    Development,
    Testing,
    Active,
    Sunset,
    Retired,
}

/// Authentication method.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AuthMethod {
    ApiKey,
    /// OAuth 2.0 (RFC 6749). Wire value kept verbatim — the trailing `2`
    /// is significant and resists kebab-casing into `oauth-2`.
    #[serde(rename = "oauth2")]
    Oauth2,
    Basic,
    Mtls,
    Ssh,
    None,
}

/// Input port configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InputPort {
    /// Short identifier for this port (e.g. `stripe-api`, `local-git-repo`).
    pub name: String,
    /// API version the connector targets (e.g. `"2024-06-20"` for Stripe,
    /// `"v3"` for Sportmonks). Distinct from `protocols`, which captures the
    /// transport(s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Transport(s) or API style(s) the port speaks. Multi-protocol ports
    /// (e.g. Supabase speaks REST + WebSocket + Postgres simultaneously)
    /// declare every transport they accept. Empty = unspecified; authors
    /// should populate at least one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protocols: Vec<Protocol>,
    /// Base URL or host of the input port. Optional because some connectors
    /// target local resources (e.g. a Git working copy) or session-scoped
    /// endpoints (e.g. WebRTC rooms) where a single base URL does not apply.
    /// When present it must be a valid URI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("format" = "uri")))]
    pub endpoint: Option<String>,
    /// Authentication method used to reach the endpoint.
    pub authentication: AuthMethod,
}

/// Data contract field definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataField {
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, rename = "enum")]
    pub enum_values: Vec<String>,
}

/// Data contract schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataSchema {
    pub fields: Vec<DataField>,
}

/// Freshness requirements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Freshness {
    pub schedule: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub max_staleness_minutes: i64,
}

/// Data quality constraints declared by the contract owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataQuality {
    /// Expected completeness of the dataset, expressed as a percentage
    /// (0-100). 100 means every required field is populated in every record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub completeness: Option<f64>,
    /// Field names whose values must be unique across the dataset
    /// (e.g. `["id"]` for a primary key, `["user_id", "event_id"]` for a
    /// composite key).
    #[serde(default)]
    pub uniqueness: Vec<String>,
}

/// Service level agreement offered by the source system for this contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Sla {
    /// Target availability as a percentage (0-100), e.g. `99.9` for three nines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub availability: Option<f64>,
    /// Maximum time in hours between a support request and a first response.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub support_response_hours: Option<i64>,
}

/// Data contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataContract {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    pub freshness: Freshness,
    pub schema: DataSchema,
    /// Data quality expectations. Strongly recommended; absence means no
    /// quality checks have been declared for this contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<DataQuality>,
    /// Service level agreement. Strongly recommended; absence means no SLA
    /// has been declared for this contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla: Option<Sla>,
}

/// Aggregation method for pipeline field mappings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Aggregation {
    Sum,
    Avg,
    Count,
    First,
    Last,
    Max,
    Min,
    Median,
    P50,
    P95,
    P99,
    Percentile,
    Ratio,
    Stddev,
    Variance,
}

/// Maps a source field to a CorpoSpec metric via aggregation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FieldMapping {
    pub source_field: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub target: PathRef,
    pub aggregation: Aggregation,
    /// Dimension to break down by (e.g. `country`, `product_id`). When set,
    /// the aggregation is computed per distinct value of this field and the
    /// resulting metric snapshot is tagged with that dimension value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breakdown_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub denominator_field: Option<String>,
    /// Percentile value in `[0.0, 1.0]` used when `aggregation` is
    /// `percentile`. Ignored by all other aggregations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub percentile: Option<f64>,
}

/// Pipeline configuration: how raw records are transformed into metric snapshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Pipeline {
    /// Field name in the source data that represents the event/row timestamp.
    /// Used to bucket records into the reporting period of each metric snapshot.
    pub date_field: String,
    /// Ordered list of field-to-metric mappings applied to every record.
    pub mappings: Vec<FieldMapping>,
}

/// Integration data contract aligned with ODPS input ports and ODCS contract concepts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Integration {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    pub system: String,
    #[serde(rename = "type")]
    pub integration_type: IntegrationType,
    pub status: IntegrationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_port: Option<InputPort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_contract: Option<DataContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipeline: Option<Pipeline>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub outputs: Vec<PathRef>,
    /// Connector-specific opaque configuration for untyped connectors
    /// (Stripe, HubSpot, Linear, PostHog, Cloudflare, Segment, Mixpanel, etc.).
    /// Typed connectors (AdMob, App Store Connect, Google Play, Supabase,
    /// Sportmonks, GitHub) populate `typed_config` instead and leave this
    /// field empty. Mutually exclusive with `typed_config` in practice;
    /// either may be present, never both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown> | undefined"))]
    pub config: Option<serde_json::Value>,
    /// Typed connector-specific configuration for the six first-class
    /// connectors (see [`ConnectorConfig`]). Canonical alternative to
    /// `config` for connectors that have earned a typed variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed_config: Option<ConnectorConfig>,
    /// Credential bindings required by this connector. Declares env-var
    /// names and their sources (environment, vault, OAuth, cloud IAM) but
    /// never the secret values themselves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secret_bindings: Vec<SecretBinding>,
}
