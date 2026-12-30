//! Shared types for the creator pillar — provenance metadata, retention
//! tiers, derivation lineage, and the cross-platform discriminator.
//!
//! All types here are platform-agnostic by design. The `CreatorPlatform`
//! enum identifies the host (YouTube, Twitch, TikTok, Substack, …); the
//! `SourceAttribution` enum identifies the kind of upstream surface the
//! value came from (a metadata API, an analytics API, or no API at all);
//! retention tiers are platform-neutral and named after the discipline
//! they impose, not the platform whose Terms of Service motivated the
//! tier.

use serde::{Deserialize, Serialize};

use crate::common::{IsoDate, MonetaryAmount, PathRef};

/// Classification of a synced field's data sensitivity. Drives subject-
/// rights workflows and cache-purge retention decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DataClass {
    /// Computed from upstream API outputs by simple arithmetic. Eligible
    /// for retention beyond the upstream record lifetime when paired with
    /// explicit derivation lineage.
    Aggregate,
    /// Identifies a person. Subject to GDPR Article 17 erasure on
    /// request; carries the strictest retention tier the connector emits.
    PersonalData,
    /// Identifies a session or device without identifying a person.
    Pseudonymous,
    /// Structural identifiers and immutable timestamps (channel IDs,
    /// video IDs, creation timestamps). Permitted indefinite retention by
    /// every connector ToS surveyed.
    Metadata,
}

/// Retention policy applied to a synced record. Tiers are named after the
/// discipline they impose; the connector layer maps each upstream surface
/// onto the appropriate tier.
///
/// - `thirty_day_strict` — atomic records that auto-purge or refresh at
///   the thirty-day boundary. The dominant tier on platforms whose
///   Terms of Service impose a thirty-day cache discipline on derived
///   data (e.g. YouTube Developer Policies §III.E.4 for Data API
///   outputs).
/// - `thirty_day_aggregate_with_lineage` — atomic record purges at
///   thirty days; the aggregate computed from it may be retained when
///   accompanied by explicit `derived_from` + `derivation_method`
///   lineage.
/// - `auth_lifetime` — atomic record retains against active OAuth
///   authorisation; tears down on token revocation or tenant deletion.
///   Used for analytics surfaces whose ToS explicitly exempt them from
///   the thirty-day rule (e.g. YouTube Analytics API per §III.E.4).
/// - `creator_authored` — data the tenant originates rather than fetches;
///   no upstream-platform retention constraint applies.
/// - `metadata_indefinite` — structural identifiers and immutable
///   timestamps the upstream ToS explicitly permits to retain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RetentionTier {
    /// Atomic record purges or refreshes at the thirty-day boundary.
    ThirtyDayStrict,
    /// Atomic record purges per `thirty_day_strict`; the aggregate may
    /// be retained beyond thirty days when accompanied by explicit
    /// `derived_from` + `derivation_method` lineage.
    ThirtyDayAggregateWithLineage,
    /// Retains against active OAuth authorisation; tears down on token
    /// revocation or tenant deletion.
    AuthLifetime,
    /// Data the tenant originates rather than fetches. Tenant retention
    /// policy applies; no upstream-platform constraint.
    CreatorAuthored,
    /// Indefinite retention permitted by upstream ToS for structural
    /// identifiers and immutable timestamps.
    MetadataIndefinite,
}

/// Source attribution for a synced field. Records the kind of upstream
/// surface that produced the value; combined with the parent record's
/// `platform`, this fully attributes any value back to its origin.
///
/// Open-ended by design: new connector kinds (e.g. monetary or content-
/// owner APIs) extend without breaking changes. The platform discriminator
/// (`Channel.platform`) carries the brand identity; this enum carries
/// only the kind of API surface the value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SourceAttribution {
    /// Platform-side metadata API (channel snippet, video snippet,
    /// statistics, status). Examples: YouTube Data API v3, Twitch Helix,
    /// TikTok Display API.
    PlatformDataApi,
    /// Platform-side analytics API. Examples: YouTube Analytics API,
    /// Twitch Insights API. Channel-scope aggregates; never per-viewer
    /// identity.
    PlatformAnalyticsApi,
    /// Platform-side monetary API. Examples: YouTube content-owner
    /// monetary reports, Patreon earnings, Substack revenue. Reserved
    /// for future connectors that surface revenue data.
    PlatformMonetaryApi,
    /// Field was authored by the creator, not fetched from any external
    /// API. Carried for symmetry with synced fields when both kinds
    /// coexist on the same record.
    CreatorAuthored,
}

/// Derivation method recorded on aggregates retained beyond their atomic
/// records' lifetimes.
///
/// Closed enum; extension requires a forward-compatible release of the
/// schema. Aggregates are typically computed at query time from atomic
/// records; this enum is the contract for any aggregate type that needs
/// to be persisted with explicit lineage to satisfy the
/// `thirty_day_aggregate_with_lineage` retention tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DerivationMethod {
    /// Sum across daily atomic records (e.g. lifetime view count from
    /// `audience_snapshot.views`).
    SumDaily,
    /// Sum across a bounded period (e.g. quarterly subscribers gained).
    SumPeriod,
    /// Arithmetic mean across a period.
    AveragePeriod,
    /// Period-over-period growth rate.
    GrowthRate,
    /// Difference between two periods (e.g. month-on-month subscriber
    /// delta).
    PeriodDelta,
    /// Cumulative lifetime total to date.
    LifetimeTotal,
    /// Monthly average across a series.
    MonthlyAverage,
}

/// Provenance metadata stamped on every synced atomic record across the
/// creator pillar. Per-record granularity; the `retention_tier` reflects
/// the strictest tier of any field on the record so the cache-purge job
/// can decide conservatively. Field-level retention distinctions are
/// documented in each entity type's struct doc-comments — the schema
/// documents the static taxonomy, the data carries only the per-fetch
/// state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SyncProvenance {
    /// ISO 8601 datetime when the record was last fetched.
    pub synced_at: String,
    pub data_class: DataClass,
    pub retention_tier: RetentionTier,
    pub source_attribution: SourceAttribution,
}

/// Derivation lineage stamped on aggregate fields that are retained
/// beyond their atomic records' lifetimes.
///
/// `derived_from` is the list of PathRefs to the atomic records that the
/// aggregate is computed from; `derivation_method` is the closed enum of
/// permitted operations. A non-empty `derived_from` is required whenever
/// the aggregate's retention tier is `thirty_day_aggregate_with_lineage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DerivationLineage {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["audience-snapshot"])))]
    pub derived_from: Vec<PathRef>,
    pub derivation_method: DerivationMethod,
}

/// Cross-platform discriminator on `Channel`. Identifies the host
/// platform a channel lives on. Open-ended by design: new platforms
/// extend the enum without breaking the channel shape — connectors map
/// each platform onto the existing platform-agnostic field set
/// (`platform_channel_id`, `platform_uploads_id`, `provenance`,
/// statistics, breakdowns) without renaming or restructuring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CreatorPlatform {
    Youtube,
}

/// Monthly amount entry on a revenue-stream history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MonthlyAmount {
    /// First day of the month being reported.
    pub month: IsoDate,
    pub amount: MonetaryAmount,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_provenance_field_names_have_no_brand() {
        // The serialized provenance shape must not leak any platform
        // brand into field names — only platform-agnostic words.
        let p = SyncProvenance {
            synced_at: "2026-05-05T08:30:00Z".to_string(),
            data_class: DataClass::Metadata,
            retention_tier: RetentionTier::MetadataIndefinite,
            source_attribution: SourceAttribution::PlatformDataApi,
        };
        let json = serde_json::to_string(&p).unwrap();
        for forbidden in [
            "youtube",
            "twitch",
            "tiktok",
            "instagram",
            "patreon",
            "substack",
        ] {
            assert!(
                !json.to_lowercase().contains(forbidden),
                "SyncProvenance JSON must not contain brand '{forbidden}'; got {json}",
            );
        }
    }

    // ----- exhaustive enum-variant round-trip coverage -----

    #[test]
    fn sync_provenance_round_trips_every_retention_x_attribution_combination() {
        // The Cartesian product of retention_tier × source_attribution
        // is not all semantically meaningful (e.g. analytics records
        // typically retain against auth_lifetime, not thirty-day-strict),
        // but the encoding must round-trip every combination — the
        // schema does not refuse them, and a future connector might
        // legitimately combine tiers we haven't anticipated.
        let tiers = [
            RetentionTier::ThirtyDayStrict,
            RetentionTier::ThirtyDayAggregateWithLineage,
            RetentionTier::AuthLifetime,
            RetentionTier::CreatorAuthored,
            RetentionTier::MetadataIndefinite,
        ];
        let attributions = [
            SourceAttribution::PlatformDataApi,
            SourceAttribution::PlatformAnalyticsApi,
            SourceAttribution::PlatformMonetaryApi,
            SourceAttribution::CreatorAuthored,
        ];
        let classes = [
            DataClass::Aggregate,
            DataClass::PersonalData,
            DataClass::Pseudonymous,
            DataClass::Metadata,
        ];
        for tier in tiers {
            for attribution in attributions {
                for class in classes {
                    let p = SyncProvenance {
                        synced_at: "2026-05-05T08:30:00Z".to_string(),
                        data_class: class,
                        retention_tier: tier,
                        source_attribution: attribution,
                    };
                    let json = serde_json::to_string(&p).unwrap();
                    let back: SyncProvenance = serde_json::from_str(&json).unwrap();
                    assert_eq!(p, back);
                }
            }
        }
    }

    #[test]
    fn derivation_lineage_round_trips_with_empty_derived_from() {
        // Empty derived_from is technically permitted by the type but
        // semantically invalid (lineage without a source). The encoding
        // round-trips regardless; Layer 4 of corpospec-validate is the
        // right place for the semantic check.
        let lineage = DerivationLineage {
            derived_from: vec![],
            derivation_method: DerivationMethod::SumDaily,
        };
        let json = serde_json::to_string(&lineage).unwrap();
        let back: DerivationLineage = serde_json::from_str(&json).unwrap();
        assert_eq!(lineage, back);
    }

    #[test]
    fn derivation_lineage_round_trips_with_multi_source() {
        let lineage = DerivationLineage {
            derived_from: (0..5)
                .map(|i| PathRef(format!("creator/audience-snapshots/2026-05-{i:02}-yt")))
                .collect(),
            derivation_method: DerivationMethod::SumPeriod,
        };
        let json = serde_json::to_string(&lineage).unwrap();
        let back: DerivationLineage = serde_json::from_str(&json).unwrap();
        assert_eq!(lineage, back);
    }

    #[test]
    fn creator_platform_round_trips_every_variant() {
        // CreatorPlatform is `#[non_exhaustive]` and currently carries
        // only `Youtube`. The exhaustive `match` below pins the
        // wire-form mapping; a 2nd platform (Twitch / TikTok) added
        // upstream will fail to compile this test until the variant
        // is covered explicitly with its expected wire form.
        let yt = CreatorPlatform::Youtube;
        let json = serde_json::to_string(&yt).unwrap();
        let back: CreatorPlatform = serde_json::from_str(&json).unwrap();
        assert_eq!(yt, back);

        // Exhaustive variant pin — adding a variant upstream forces
        // the pattern-match to be extended.
        match yt {
            CreatorPlatform::Youtube => assert_eq!(json, "\"youtube\""),
        }
    }

    #[test]
    fn monthly_amount_round_trips_zero_and_negative_amounts() {
        // Zero is a legitimate creator-authored figure (the founder
        // says "no ad revenue this month"). Negative amounts model
        // refunds / reversals on platforms that net them out.
        for amount in [0.0, -125.50, 12_345.99] {
            let m = MonthlyAmount {
                month: IsoDate("2026-04-01".to_string()),
                amount: MonetaryAmount {
                    amount,
                    currency: crate::common::IsoCurrency("EUR".to_string()),
                },
            };
            let json = serde_json::to_string(&m).unwrap();
            let back: MonthlyAmount = serde_json::from_str(&json).unwrap();
            assert_eq!(m.month, back.month);
            assert!((m.amount.amount - back.amount.amount).abs() < f64::EPSILON);
        }
    }
}
