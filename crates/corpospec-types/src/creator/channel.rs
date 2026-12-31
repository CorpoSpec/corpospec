//! `Channel` — a single channel on a creator platform.
//!
//! Platform-agnostic by construction: the `platform` discriminator
//! identifies the host (YouTube, Twitch, TikTok, Substack, Patreon, …)
//! and platform-specific stable identifiers carry through
//! `platform_channel_id` (and the optional `platform_uploads_id` for
//! platforms that expose an enumerable uploads collection). New
//! platforms extend the `CreatorPlatform` enum without breaking the
//! channel shape.

use serde::{Deserialize, Serialize};

use crate::common::{IsoCountry, IsoDate, PathRef};
use crate::creator::common::{CreatorPlatform, SyncProvenance};

/// Channel-level privacy status. Public, unlisted, and private are the
/// three states common to YouTube, Twitch, Vimeo, and most creator
/// platforms; values map onto each platform's native enum at the
/// connector boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChannelPrivacyStatus {
    Public,
    Private,
    Unlisted,
}

/// Most-recent-synced statistics for the channel.
///
/// Snapshot semantics: every field is valid as of the parent record's
/// `provenance.synced_at`. Long-horizon growth curves (year-over-year
/// subscriber deltas, lifetime view trajectories) are reconstructed from
/// the daily audience-snapshot history rather than from successive
/// channel re-syncs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ChannelStatistics {
    /// Lifetime cumulative views across all videos on the channel.
    pub view_count_lifetime: u64,
    /// Public subscriber count. Some platforms round (YouTube rounds to
    /// three significant figures); owner-authenticated reads receive the
    /// platform's published value.
    pub subscriber_count: u64,
    /// True when the creator has elected to hide the public subscriber
    /// count. Owner-authenticated reads still receive the underlying
    /// number.
    pub subscriber_count_hidden: bool,
    /// Public videos only; private and unlisted videos not counted.
    pub video_count_public: u64,
}

/// A single channel on a creator platform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Channel {
    /// CorpoSpec PathRef (e.g. `creator/channels/main-channel`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Owning legal entity (`PathRef` to `entity/`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity_id: PathRef,
    pub platform: CreatorPlatform,
    /// Platform-side stable identifier for this channel. Format is
    /// platform-specific (YouTube emits `UC…` channel IDs; Twitch emits
    /// numeric user IDs; TikTok emits `@handle` SecUIDs). Treated as an
    /// opaque token by CorpoSpec; the connector layer interprets it.
    /// Persisted indefinitely as a structural identifier.
    pub platform_channel_id: String,
    /// Platform-side identifier for the channel's enumerable uploads
    /// collection, where the platform exposes one. YouTube uses an
    /// uploads playlist ID; platforms that paginate uploads by channel ID
    /// directly leave this empty. Optional and platform-specific.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_uploads_id: Option<String>,
    pub title: String,
    pub description: String,
    /// Creator handle (e.g. `@creator-acme`). May be unset for new channels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_url: Option<String>,
    /// Channel-creation timestamp on the platform; immutable. Persisted
    /// indefinitely as a structural identifier.
    pub published_at: String,
    /// BCP-47 language code. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_language: Option<String>,
    /// ISO 3166-1 alpha-2 country.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<IsoCountry>,
    /// Default thumbnail URL (HTTPS; ephemeral).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_default_url: Option<String>,
    /// Medium thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_medium_url: Option<String>,
    /// High thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_high_url: Option<String>,
    /// Topic descriptors as URL references (e.g. Wikipedia URLs from
    /// YouTube `topicDetails.topicCategories`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topic_categories: Vec<String>,
    /// Creator-authored search keywords. Free-form text (e.g. YouTube's
    /// space-separated `brandingSettings.channel.keywords`). High-signal
    /// positioning input for AI agents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<String>,
    /// Featured "first impression" video for visitors who are not yet
    /// subscribed. Stored as a `creator/videos/` PathRef once the video
    /// table is populated; the platform's raw video identifier is
    /// accepted on first sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsubscribed_trailer_video_id: Option<String>,
    pub privacy_status: ChannelPrivacyStatus,
    /// Channel-wide kids designation; affects monetisation eligibility
    /// and audience-snapshot interpretation on platforms that surface
    /// it (e.g. YouTube `madeForKids`).
    pub made_for_kids: bool,
    pub statistics: ChannelStatistics,
    /// First-fetch timestamp; immutable on subsequent re-syncs.
    pub first_synced_at: IsoDate,
    /// Provenance metadata for this channel record. The `retention_tier`
    /// reflects the strictest tier across the record's fields —
    /// snippet text typically purges with the upstream platform's
    /// derived-data window, while structural identifiers (channel ID,
    /// uploads collection, channel-creation timestamp) are persisted
    /// indefinitely. Stamped with the strictest applicable tier so the
    /// cache-purge job can decide conservatively.
    pub provenance: SyncProvenance,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creator::common::{DataClass, RetentionTier, SourceAttribution};

    fn sample_channel() -> Channel {
        Channel {
            id: PathRef("creator/channels/demo-yt".to_string()),
            entity_id: PathRef("entity/company".to_string()),
            platform: CreatorPlatform::Youtube,
            platform_channel_id: "UCxxxxxxxxxxxxxxxxxxxxxx".to_string(),
            platform_uploads_id: Some("UUxxxxxxxxxxxxxxxxxxxxxx".to_string()),
            title: "Test Channel".to_string(),
            description: "A test channel".to_string(),
            custom_url: Some("@testchannel".to_string()),
            published_at: "2024-01-15T12:00:00Z".to_string(),
            default_language: Some("en".to_string()),
            country: Some(IsoCountry("DE".to_string())),
            thumbnail_default_url: None,
            thumbnail_medium_url: None,
            thumbnail_high_url: None,
            topic_categories: vec!["https://en.wikipedia.org/wiki/Technology".to_string()],
            keywords: Some("ai agents productivity".to_string()),
            unsubscribed_trailer_video_id: None,
            privacy_status: ChannelPrivacyStatus::Public,
            made_for_kids: false,
            statistics: ChannelStatistics {
                view_count_lifetime: 100_000,
                subscriber_count: 50_000,
                subscriber_count_hidden: false,
                video_count_public: 42,
            },
            first_synced_at: IsoDate("2026-05-05".to_string()),
            provenance: SyncProvenance {
                synced_at: "2026-05-05T08:30:00Z".to_string(),
                data_class: DataClass::Metadata,
                retention_tier: RetentionTier::ThirtyDayStrict,
                source_attribution: SourceAttribution::PlatformDataApi,
            },
        }
    }

    #[test]
    fn channel_serializes_platform_agnostic_fields() {
        let c = sample_channel();
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains("\"platform_channel_id\""));
        assert!(json.contains("\"platform_uploads_id\""));
        assert!(json.contains("\"made_for_kids\""));
        assert!(json.contains("\"first_synced_at\""));
        // Field names must not leak any platform brand.
        assert!(!json.contains("\"youtube_channel_id\""));
        assert!(!json.contains("\"uploads_playlist_id\""));
    }

    #[test]
    fn channel_uploads_id_optional() {
        // Platforms without an enumerable uploads collection (e.g. ones
        // that paginate by channel ID directly) leave `platform_uploads_id`
        // unset. The field must round-trip cleanly when absent.
        let mut c = sample_channel();
        c.platform_uploads_id = None;
        let json = serde_json::to_string(&c).unwrap();
        let c2: Channel = serde_json::from_str(&json).unwrap();
        assert_eq!(c, c2);
        assert!(!json.contains("\"platform_uploads_id\""));
    }

    // ----- channel edge cases -----

    #[test]
    fn channel_with_hidden_subscriber_count_round_trips() {
        // Creators can elect to hide their public subscriber count
        // (YouTube's `hiddenSubscriberCount`). Owner-authenticated reads
        // still receive the underlying number, but the public-API path
        // must accept the hidden flag without mutating the count.
        let mut c = sample_channel();
        c.statistics.subscriber_count_hidden = true;
        c.statistics.subscriber_count = 0; // platform commonly reports 0 when hidden
        let json = serde_json::to_string(&c).unwrap();
        let c2: Channel = serde_json::from_str(&json).unwrap();
        assert_eq!(c, c2);
        assert!(json.contains("\"subscriber_count_hidden\":true"));
    }

    #[test]
    fn channel_round_trips_with_all_optional_fields_unset() {
        // Brand-new channel just provisioned by the OAuth flow — every
        // optional field is None, every collection is empty. The shape
        // must encode minimally and round-trip identically.
        let c = Channel {
            id: PathRef("creator/channels/fresh".to_string()),
            entity_id: PathRef("entity/company".to_string()),
            platform: CreatorPlatform::Youtube,
            platform_channel_id: "UC0000000000000000000001".to_string(),
            platform_uploads_id: None,
            title: "Fresh Channel".to_string(),
            description: String::new(),
            custom_url: None,
            published_at: "2026-05-05T00:00:00Z".to_string(),
            default_language: None,
            country: None,
            thumbnail_default_url: None,
            thumbnail_medium_url: None,
            thumbnail_high_url: None,
            topic_categories: vec![],
            keywords: None,
            unsubscribed_trailer_video_id: None,
            privacy_status: ChannelPrivacyStatus::Public,
            made_for_kids: false,
            statistics: ChannelStatistics {
                view_count_lifetime: 0,
                subscriber_count: 0,
                subscriber_count_hidden: false,
                video_count_public: 0,
            },
            first_synced_at: IsoDate("2026-05-05".to_string()),
            provenance: SyncProvenance {
                synced_at: "2026-05-05T00:00:00Z".to_string(),
                data_class: DataClass::Metadata,
                retention_tier: RetentionTier::MetadataIndefinite,
                source_attribution: SourceAttribution::PlatformDataApi,
            },
        };
        let json = serde_json::to_string(&c).unwrap();
        let c2: Channel = serde_json::from_str(&json).unwrap();
        assert_eq!(c, c2);
        // None-of-Optional-of-X fields must not serialize.
        for absent in [
            "\"platform_uploads_id\"",
            "\"custom_url\"",
            "\"default_language\"",
            "\"country\"",
            "\"thumbnail_default_url\"",
            "\"thumbnail_medium_url\"",
            "\"thumbnail_high_url\"",
            "\"keywords\"",
            "\"unsubscribed_trailer_video_id\"",
        ] {
            assert!(
                !json.contains(absent),
                "Optional fields with None value must skip serialization; found {absent}"
            );
        }
    }

    #[test]
    fn channel_statistics_round_trips_at_u64_extremes() {
        // Lifetime counts can be very large (Mr Beast's channel sits
        // above 2^31). Round-trip the upper end to confirm u64 encoding
        // does not silently truncate.
        let mut c = sample_channel();
        c.statistics = ChannelStatistics {
            view_count_lifetime: u64::MAX,
            subscriber_count: u64::MAX - 1,
            subscriber_count_hidden: false,
            video_count_public: u64::MAX - 2,
        };
        let json = serde_json::to_string(&c).unwrap();
        let c2: Channel = serde_json::from_str(&json).unwrap();
        assert_eq!(
            c.statistics.view_count_lifetime,
            c2.statistics.view_count_lifetime
        );
        assert_eq!(
            c.statistics.subscriber_count,
            c2.statistics.subscriber_count
        );
    }

    #[test]
    fn channel_round_trips_with_multi_topic_and_long_keywords() {
        // Real channels carry multi-element topic_categories (creators
        // span multiple Wikipedia entries) and long free-text keywords.
        // Both must encode without truncation or escaping issues.
        let mut c = sample_channel();
        c.topic_categories = vec![
            "https://en.wikipedia.org/wiki/Technology".to_string(),
            "https://en.wikipedia.org/wiki/Software_engineering".to_string(),
            "https://en.wikipedia.org/wiki/Artificial_intelligence".to_string(),
            "https://en.wikipedia.org/wiki/Entrepreneurship".to_string(),
        ];
        c.keywords =
            Some("tutorials productivity design tools guide workflow updates research".to_string());
        let json = serde_json::to_string(&c).unwrap();
        let c2: Channel = serde_json::from_str(&json).unwrap();
        assert_eq!(c, c2);
        assert_eq!(c2.topic_categories.len(), 4);
    }

    #[test]
    fn channel_made_for_kids_round_trips_both_states() {
        for kids in [true, false] {
            let mut c = sample_channel();
            c.made_for_kids = kids;
            let json = serde_json::to_string(&c).unwrap();
            let c2: Channel = serde_json::from_str(&json).unwrap();
            assert_eq!(c, c2);
        }
    }
}
