//! `AudienceSnapshot` — daily aggregate of audience activity for a
//! specific channel on a specific date.
//!
//! Platform-agnostic shape: connectors map their analytics surfaces
//! (YouTube Analytics, Twitch Insights, TikTok Analytics, …) onto the
//! same record. Retention tier is typically `auth_lifetime` for
//! analytics-API-derived snapshots — analytics surfaces commonly retain
//! against active OAuth authorisation rather than the thirty-day
//! discipline that governs most metadata-API outputs.

use serde::{Deserialize, Serialize};

use crate::common::{IsoCountry, IsoDate, PathRef};
use crate::creator::common::SyncProvenance;

/// Age-group bucket. Aggregate-level only; never identifies a single
/// viewer. Wire form preserves the numeric-range convention common to
/// analytics APIs that report demographics this way (e.g. YouTube
/// Analytics' `ageGroup` dimension emits `age13-17`, `age18-24`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AgeGroup {
    #[serde(rename = "age13_17")]
    Age13To17,
    #[serde(rename = "age18_24")]
    Age18To24,
    #[serde(rename = "age25_34")]
    Age25To34,
    #[serde(rename = "age35_44")]
    Age35To44,
    #[serde(rename = "age45_54")]
    Age45To54,
    #[serde(rename = "age55_64")]
    Age55To64,
    #[serde(rename = "age65_plus")]
    Age65Plus,
}

/// Gender bucket reported by analytics surfaces. `user_specified`
/// captures platforms that expose self-declared options beyond the
/// female/male binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Female,
    Male,
    UserSpecified,
}

/// Device type reported by analytics surfaces. Connectors map their
/// native device taxonomies onto the closest member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DeviceType {
    Desktop,
    GameConsole,
    Mobile,
    Tablet,
    Tv,
    Automotive,
    Wearable,
    UnknownPlatform,
}

/// Operating system reported by analytics surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OperatingSystem {
    Android,
    Ios,
    Windows,
    Macintosh,
    Linux,
    ChromeCast,
    Firefox,
    PlayStation,
    Xbox,
    Other,
}

/// Traffic-source type reported by analytics surfaces. The eighteen
/// members cover the union of categories surveyed across major creator
/// analytics APIs; values prefixed `platform_` denote platform-internal
/// sources (the platform's own search, channel pages, recommendation
/// surfaces) that map onto each platform's native enum at the connector
/// boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TrafficSourceType {
    /// Paid advertising surfaces.
    Advertising,
    /// In-video annotation overlays.
    Annotation,
    /// Tracked campaign deep-link.
    Campaign,
    /// End-of-video recommendation surface.
    EndScreen,
    /// External referrer (any non-platform origin).
    External,
    /// Hashtag landing surface.
    HashTags,
    /// Live-redirect (a finished livestream redirecting to its VOD).
    LiveRedirect,
    /// Embed without a click-through link.
    NoLinkEmbedded,
    /// Other no-link surfaces.
    NoLinkOther,
    /// Push notification.
    Notification,
    /// Playlist surface.
    Playlist,
    /// Platform-promoted surface.
    Promoted,
    /// Related-video surface.
    RelatedVideo,
    /// Short-form surface (e.g. YouTube Shorts feed).
    Shorts,
    /// Sound-page surface (where a video is reused as a sound source).
    SoundPage,
    /// Subscriber-feed surface.
    Subscriber,
    /// Platform's own channel-page surface.
    PlatformChannelPage,
    /// Platform-internal "other" bucket.
    PlatformOther,
    /// Platform's own playlist-page surface.
    PlatformPlaylistPage,
    /// Platform's own search surface.
    PlatformSearch,
}

/// Playback location reported by analytics surfaces. Connectors map
/// their native location dimensions onto the closest member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PlaybackLocation {
    /// Discovery / browse surfaces.
    Browse,
    /// Channel page on the host platform.
    Channel,
    /// Embedded on a third-party site.
    Embedded,
    /// External native app (the platform's own iOS / Android app surface
    /// that is not the watch page).
    ExternalApp,
    /// Mobile-web playback.
    Mobile,
    /// Search-results surface.
    Search,
    /// Watch page.
    Watch,
    /// Platform-internal "other" bucket.
    PlatformOther,
}

/// Live-vs-on-demand discriminator on a daily aggregate row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LiveOrOnDemand {
    Live,
    OnDemand,
}

/// Authoritative content-type classification from the host platform's
/// analytics surface, where one is exposed (e.g. YouTube Analytics'
/// `creatorContentType` dimension). The best available signal for
/// separating short-form, long-form, livestream, and story content in
/// audience aggregates; the connector reconciles `Video.kind` against
/// this where the host platform supports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CreatorContentType {
    LiveStream,
    Shorts,
    Story,
    VideoOnDemand,
    Unspecified,
}

/// Subscribed-status discriminator on a daily aggregate row. Splits
/// audience activity by whether the viewer is subscribed to the channel
/// at the time of the play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubscribedStatus {
    Subscribed,
    Unsubscribed,
}

/// Age-group × gender breakdown row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AgeGenderBreakdown {
    pub age_group: AgeGroup,
    pub gender: Gender,
    /// Percentage of viewers in this bucket. Sums across buckets may
    /// exceed 100% across playback-detail combos per YouTube documentation.
    pub viewer_percentage: f64,
}

/// Country-distribution row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CountryBreakdown {
    pub country: IsoCountry,
    pub views: u64,
    pub estimated_minutes_watched: u64,
}

/// Device-distribution row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DeviceBreakdown {
    pub device_type: DeviceType,
    pub views: u64,
    pub estimated_minutes_watched: u64,
}

/// Operating-system-distribution row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OperatingSystemBreakdown {
    pub operating_system: OperatingSystem,
    pub views: u64,
}

/// Traffic-source-distribution row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TrafficSourceBreakdown {
    pub traffic_source: TrafficSourceType,
    pub views: u64,
}

/// Playback-location-distribution row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PlaybackLocationBreakdown {
    pub playback_location: PlaybackLocation,
    pub views: u64,
}

/// Live-vs-on-demand split row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LiveOnDemandBreakdown {
    pub live_or_on_demand: LiveOrOnDemand,
    pub views: u64,
    pub estimated_minutes_watched: u64,
}

/// Content-type breakdown — Shorts vs VOD vs livestream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContentTypeBreakdown {
    pub creator_content_type: CreatorContentType,
    pub views: u64,
    pub estimated_minutes_watched: u64,
}

/// Subscribed-status breakdown row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SubscribedStatusBreakdown {
    pub subscribed_status: SubscribedStatus,
    pub views: u64,
}

/// Per-channel audience activity attributable to the host platform's
/// premium subscription tier, where the platform exposes one (e.g.
/// YouTube Premium / formerly "YouTube Red"). Tracks the slice of views
/// and watch-time that originated from premium subscribers; absent when
/// the platform does not surface premium-tier metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PremiumSubscriberStats {
    /// Views from the platform's premium-subscriber tier.
    pub views: u64,
    /// Estimated minutes watched from the platform's premium-subscriber
    /// tier.
    pub estimated_minutes_watched: u64,
}

/// Daily aggregate of audience activity for one channel on one date.
///
/// For multiple channels use `creator/audience-snapshots/YYYY-MM-DD-{channel-slug}.yaml`.
/// A single channel can use a date-only filename, as in Creator Acme.
/// Core activity row is fetched daily; demographic / geographic /
/// traffic-source breakdowns are fetched on a weekly cadence (the
/// connector decides — empty `*_breakdown` vectors are valid for a day
/// where only the core row was synced).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AudienceSnapshot {
    /// CorpoSpec PathRef
    /// (e.g. `creator/audience-snapshots/2026-04-29`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["channel"])))]
    pub channel: PathRef,
    /// Activity day. Connectors normalise to the platform's reporting
    /// timezone (e.g. YouTube Analytics buckets in Pacific time).
    pub date: IsoDate,

    // Core daily activity row (refreshed every sync).
    pub views: u64,
    pub engaged_views: u64,
    pub estimated_minutes_watched: u64,
    pub average_view_duration_seconds: f64,
    pub average_view_percentage: f64,
    pub likes: u64,
    pub dislikes: u64,
    /// Aggregate count only; comment text and author identities not
    /// synced.
    pub comments: u64,
    pub shares: u64,
    pub subscribers_gained: u64,
    pub subscribers_lost: u64,
    pub videos_added_to_playlists: u64,
    pub videos_removed_from_playlists: u64,
    /// Number of times the channel's video thumbnails were shown to
    /// viewers (impression count).
    pub thumbnail_impressions: u64,
    /// Click-through rate on `thumbnail_impressions` as a percentage.
    pub thumbnail_impressions_ctr: f64,
    /// Per-channel activity attributable to the host platform's premium
    /// subscription tier. Optional — absent when the host platform does
    /// not surface premium-tier metrics for the channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premium_subscriber_stats: Option<PremiumSubscriberStats>,

    // Breakdowns (typically weekly cadence; may be empty on days when
    // only the core row was fetched).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub age_gender_breakdown: Vec<AgeGenderBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub country_breakdown: Vec<CountryBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub device_breakdown: Vec<DeviceBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub operating_system_breakdown: Vec<OperatingSystemBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traffic_source_breakdown: Vec<TrafficSourceBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub playback_location_breakdown: Vec<PlaybackLocationBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub live_on_demand_breakdown: Vec<LiveOnDemandBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_type_breakdown: Vec<ContentTypeBreakdown>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscribed_status_breakdown: Vec<SubscribedStatusBreakdown>,

    pub provenance: SyncProvenance,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creator::common::{DataClass, RetentionTier, SourceAttribution};

    fn sample_snapshot() -> AudienceSnapshot {
        AudienceSnapshot {
            id: PathRef("creator/audience-snapshots/2026-05-05-demo-yt".to_string()),
            channel: PathRef("creator/channels/demo-yt".to_string()),
            date: IsoDate("2026-05-05".to_string()),
            views: 1234,
            engaged_views: 1100,
            estimated_minutes_watched: 9876,
            average_view_duration_seconds: 480.5,
            average_view_percentage: 51.2,
            likes: 56,
            dislikes: 2,
            comments: 17,
            shares: 8,
            subscribers_gained: 12,
            subscribers_lost: 1,
            videos_added_to_playlists: 3,
            videos_removed_from_playlists: 0,
            thumbnail_impressions: 45_000,
            thumbnail_impressions_ctr: 2.74,
            premium_subscriber_stats: Some(PremiumSubscriberStats {
                views: 33,
                estimated_minutes_watched: 250,
            }),
            age_gender_breakdown: vec![AgeGenderBreakdown {
                age_group: AgeGroup::Age25To34,
                gender: Gender::Male,
                viewer_percentage: 22.5,
            }],
            country_breakdown: vec![CountryBreakdown {
                country: IsoCountry("DE".to_string()),
                views: 412,
                estimated_minutes_watched: 3000,
            }],
            device_breakdown: vec![],
            operating_system_breakdown: vec![],
            traffic_source_breakdown: vec![TrafficSourceBreakdown {
                traffic_source: TrafficSourceType::PlatformSearch,
                views: 800,
            }],
            playback_location_breakdown: vec![],
            live_on_demand_breakdown: vec![],
            content_type_breakdown: vec![ContentTypeBreakdown {
                creator_content_type: CreatorContentType::VideoOnDemand,
                views: 1100,
                estimated_minutes_watched: 9000,
            }],
            subscribed_status_breakdown: vec![],
            provenance: SyncProvenance {
                synced_at: "2026-05-05T08:30:00Z".to_string(),
                data_class: DataClass::Aggregate,
                retention_tier: RetentionTier::AuthLifetime,
                source_attribution: SourceAttribution::PlatformAnalyticsApi,
            },
        }
    }

    #[test]
    fn audience_snapshot_omits_premium_stats_when_unset() {
        let mut s = sample_snapshot();
        s.premium_subscriber_stats = None;
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("\"premium_subscriber_stats\""));
        let s2: AudienceSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(s, s2);
    }

    #[test]
    fn audience_snapshot_field_names_have_no_brand() {
        let s = sample_snapshot();
        let json = serde_json::to_string(&s).unwrap();
        // Platform-agnostic field names — no brand leakage.
        for forbidden in [
            "\"red_views\"",
            "\"estimated_red_minutes_watched\"",
            "\"video_thumbnail_impressions\"",
            "\"video_thumbnail_impressions_ctr\"",
        ] {
            assert!(
                !json.contains(forbidden),
                "AudienceSnapshot must not contain field '{forbidden}'; got {json}",
            );
        }
        assert!(json.contains("\"thumbnail_impressions\""));
        assert!(json.contains("\"premium_subscriber_stats\""));
    }

    #[test]
    fn age_group_wire_form() {
        assert_eq!(
            serde_json::to_string(&AgeGroup::Age13To17).unwrap(),
            "\"age13_17\""
        );
        assert_eq!(
            serde_json::to_string(&AgeGroup::Age25To34).unwrap(),
            "\"age25_34\""
        );
        assert_eq!(
            serde_json::to_string(&AgeGroup::Age65Plus).unwrap(),
            "\"age65_plus\""
        );
    }

    #[test]
    fn traffic_source_type_uses_neutral_names() {
        // Wire form must use platform-neutral identifiers — `yt_*`
        // members are renamed to `platform_*` so the same enum applies
        // to Twitch / TikTok / Substack analytics surfaces too.
        assert_eq!(
            serde_json::to_string(&TrafficSourceType::PlatformSearch).unwrap(),
            "\"platform_search\""
        );
        assert_eq!(
            serde_json::to_string(&TrafficSourceType::PlatformChannelPage).unwrap(),
            "\"platform_channel_page\""
        );
        assert_eq!(
            serde_json::to_string(&TrafficSourceType::PlatformPlaylistPage).unwrap(),
            "\"platform_playlist_page\""
        );
        assert_eq!(
            serde_json::to_string(&TrafficSourceType::PlatformOther).unwrap(),
            "\"platform_other\""
        );
    }

    #[test]
    fn playback_location_uses_neutral_names() {
        assert_eq!(
            serde_json::to_string(&PlaybackLocation::PlatformOther).unwrap(),
            "\"platform_other\""
        );
    }

    #[test]
    fn audience_snapshot_serializes_provenance() {
        let s = sample_snapshot();
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"provenance\""));
        assert!(json.contains("\"retention_tier\":\"auth_lifetime\""));
        assert!(json.contains("\"source_attribution\":\"platform_analytics_api\""));
    }

    // ----- exhaustive enum variant round-trip coverage -----

    // ----- AudienceSnapshot edge cases -----

    #[test]
    fn audience_snapshot_with_all_breakdowns_empty_round_trips() {
        // Daily activity row exists, breakdowns vectors all empty —
        // valid for a day where only the core row was synced
        // (breakdown cadence is typically weekly per the connector).
        let mut s = sample_snapshot();
        s.age_gender_breakdown.clear();
        s.country_breakdown.clear();
        s.device_breakdown.clear();
        s.operating_system_breakdown.clear();
        s.traffic_source_breakdown.clear();
        s.playback_location_breakdown.clear();
        s.live_on_demand_breakdown.clear();
        s.content_type_breakdown.clear();
        s.subscribed_status_breakdown.clear();
        let json = serde_json::to_string(&s).unwrap();
        let back: AudienceSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
        // Empty breakdown vectors must skip serialization to keep
        // wire payloads compact for the daily-only case.
        for absent in [
            "\"age_gender_breakdown\"",
            "\"country_breakdown\"",
            "\"device_breakdown\"",
            "\"operating_system_breakdown\"",
            "\"traffic_source_breakdown\"",
            "\"playback_location_breakdown\"",
            "\"live_on_demand_breakdown\"",
            "\"content_type_breakdown\"",
            "\"subscribed_status_breakdown\"",
        ] {
            assert!(!json.contains(absent), "expected {absent} to be skipped");
        }
    }

    #[test]
    fn audience_snapshot_age_gender_boundary_values() {
        // viewer_percentage may exceed 100% in cross-dimension reports
        // (per YouTube documentation). 0.0 and >100.0 must round-trip.
        let row = AgeGenderBreakdown {
            age_group: AgeGroup::Age25To34,
            gender: Gender::Female,
            viewer_percentage: 0.0,
        };
        let json = serde_json::to_string(&row).unwrap();
        let back: AgeGenderBreakdown = serde_json::from_str(&json).unwrap();
        assert_eq!(row, back);

        let row_high = AgeGenderBreakdown {
            age_group: AgeGroup::Age25To34,
            gender: Gender::Female,
            viewer_percentage: 125.5,
        };
        let json = serde_json::to_string(&row_high).unwrap();
        let back: AgeGenderBreakdown = serde_json::from_str(&json).unwrap();
        assert_eq!(row_high, back);
    }

    #[test]
    fn audience_snapshot_premium_stats_zero_values_serialize() {
        // PremiumSubscriberStats with zero views — present-with-zero
        // is distinct from absent-entirely. The schema preserves the
        // distinction so analytics consumers can tell "platform exposes
        // zero" from "platform does not surface premium tier".
        let mut s = sample_snapshot();
        s.premium_subscriber_stats = Some(PremiumSubscriberStats {
            views: 0,
            estimated_minutes_watched: 0,
        });
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"premium_subscriber_stats\""));
        let back: AudienceSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn age_group_rename_attributes_match_wire_form() {
        // Each AgeGroup variant carries an explicit `#[serde(rename = "ageNN_MM")]`
        // — pin the wire form against accidental rename.
        let pairs: &[(AgeGroup, &str)] = &[
            (AgeGroup::Age13To17, "age13_17"),
            (AgeGroup::Age18To24, "age18_24"),
            (AgeGroup::Age25To34, "age25_34"),
            (AgeGroup::Age35To44, "age35_44"),
            (AgeGroup::Age45To54, "age45_54"),
            (AgeGroup::Age55To64, "age55_64"),
            (AgeGroup::Age65Plus, "age65_plus"),
        ];
        for (variant, wire) in pairs {
            let json = serde_json::to_string(variant).unwrap();
            assert_eq!(json, format!("\"{wire}\""));
        }
    }
}
