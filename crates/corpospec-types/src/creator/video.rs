//! `Video` — a single video uploaded to a channel.
//!
//! Platform-agnostic shape: every field describes a piece of video
//! content as a creator (or any reasonable consumer) would understand
//! it. Platform-specific identifiers carry through `platform_video_id`;
//! the broadcast-state machinery (`broadcast_state`, `livestream_*_at`)
//! describes the universal livestream lifecycle (scheduled → live →
//! ended) without naming a particular platform.
//!
//! Subtype classification (`VideoKind`) uses a deterministic heuristic
//! on `duration_seconds`, `broadcast_state`, and `livestream_started_at`
//! and may be reconciled against an authoritative platform signal where
//! one is exposed (e.g. YouTube Analytics' `creatorContentType`
//! dimension).

use serde::{Deserialize, Serialize};

use crate::common::PathRef;
use crate::creator::common::SyncProvenance;

/// Video subtype derived from the short-form / long-form / livestream
/// classification heuristic:
///
/// - `duration_seconds <= 60 && broadcast_state == "none"` → `short`
/// - `livestream_started_at != null && broadcast_state == "none"`
///   → `livestream_vod`
/// - `broadcast_state == "live"` → `live`
/// - `broadcast_state == "upcoming"` → `upcoming`
/// - otherwise → `regular_vod`
///
/// Where the host platform exposes an authoritative content-type signal
/// (e.g. YouTube Analytics' `creatorContentType`), the connector is free
/// to reconcile the heuristic against it on a periodic cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VideoKind {
    RegularVod,
    Short,
    LivestreamVod,
    Live,
    Upcoming,
}

/// Live-broadcast lifecycle state. Universal across livestream-capable
/// platforms (YouTube, Twitch, TikTok Live, Instagram Live, …).
/// `none` = not a livestream / livestream finished and was archived as
/// VOD; `upcoming` = scheduled but not yet started; `live` = currently
/// broadcasting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BroadcastState {
    None,
    Live,
    Upcoming,
}

/// Video-level privacy status. Public, unlisted, and private are the
/// three states common across most video platforms; values map onto
/// each platform's native enum at the connector boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VideoPrivacyStatus {
    Public,
    Private,
    Unlisted,
}

/// Upload-processing status surfaced by the host platform during and
/// after upload. The five states cover the union surveyed across video
/// platforms; connectors map their native states onto the closest
/// member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VideoUploadStatus {
    Uploaded,
    Processed,
    Failed,
    Rejected,
    Deleted,
}

/// Content-licence selection. `platform_default` covers any platform's
/// own all-rights-reserved licence; `creative_commons` covers any CC
/// licence the platform exposes. Connectors map native licence values
/// onto the corresponding member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VideoLicense {
    /// Platform-default licence (all-rights-reserved on every surveyed
    /// platform).
    PlatformDefault,
    /// Creative Commons (any CC variant the platform exposes).
    CreativeCommons,
}

/// Resolution band for the primary streamable rendition. `hd` covers
/// 720p and above; `sd` covers everything below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VideoDefinition {
    Hd,
    Sd,
}

/// Aggregate counts attached to a single video. Snapshot semantics: the
/// counts are valid as of `provenance.synced_at`. Comment text and
/// commenter identities are intentionally not stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VideoStatistics {
    /// Lifetime view count.
    pub view_count: u64,
    pub like_count: u64,
    /// Aggregate count only; comment text and author identities not
    /// synced.
    pub comment_count: u64,
}

/// A single video on a creator platform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Video {
    /// CorpoSpec PathRef (e.g. `creator/videos/abc123def45`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Channel this video belongs to.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["channel"])))]
    pub channel: PathRef,
    /// Optional content-series this video belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["content-series"])))]
    pub content_series: Option<PathRef>,
    /// Platform-side stable identifier for this video. Format is
    /// platform-specific (YouTube emits 11-char video IDs; Twitch emits
    /// numeric VOD IDs; TikTok emits numeric `aweme_id`s). Treated as an
    /// opaque token; persisted indefinitely as a structural identifier.
    pub platform_video_id: String,
    pub title: String,
    pub description: String,
    pub kind: VideoKind,
    /// Source-of-truth publish timestamp from the host platform.
    pub published_at: String,
    /// Duration in seconds. Used as input to the `kind` heuristic.
    pub duration_seconds: u64,
    /// Platform-side category identifier. Format is platform-specific
    /// (e.g. YouTube's numeric category ID); optional because not every
    /// platform exposes a category taxonomy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
    /// Creator-authored tags. High-signal but volatile (creators iterate
    /// rapidly).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// BCP-47 default language code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_language: Option<String>,
    /// BCP-47 default audio language code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_audio_language: Option<String>,
    /// Live-broadcast lifecycle state at the time of sync. Input to the
    /// `kind` heuristic.
    pub broadcast_state: BroadcastState,
    /// Default thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_default_url: Option<String>,
    /// High thumbnail URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_high_url: Option<String>,
    /// Max-resolution thumbnail URL (not always present).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_maxres_url: Option<String>,
    pub definition: VideoDefinition,
    pub privacy_status: VideoPrivacyStatus,
    pub upload_status: VideoUploadStatus,
    pub license: VideoLicense,
    pub embeddable: bool,
    pub made_for_kids: bool,
    /// AI / synthetic-media disclosure flag where the host platform
    /// surfaces one (e.g. YouTube `containsSyntheticMedia`). Defaults
    /// to `false` for platforms that do not expose the flag.
    pub contains_synthetic_media: bool,
    /// Caption / subtitle track availability flag.
    pub caption_available: bool,
    /// Paid-product-placement disclosure flag where the host platform
    /// surfaces one (e.g. YouTube
    /// `paidProductPlacementDetails.hasPaidProductPlacement`). The
    /// validator cross-checks this against creator-authored
    /// `Sponsorship` records — a video flagged paid-placement without a
    /// corresponding sponsorship surfaces as a domain-consistency
    /// advisory.
    pub has_paid_product_placement: bool,
    /// Topic descriptors as URL references (e.g. Wikipedia URLs from
    /// YouTube `topicDetails.topicCategories`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topic_categories: Vec<String>,
    pub statistics: VideoStatistics,
    /// Livestream actual start timestamp; present only on broadcasts
    /// that have started. Input to the `kind` heuristic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub livestream_started_at: Option<String>,
    /// Livestream actual end timestamp; marks the livestream-VOD
    /// boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub livestream_ended_at: Option<String>,
    /// Livestream scheduled start timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub livestream_scheduled_for: Option<String>,
    pub provenance: SyncProvenance,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creator::common::{DataClass, RetentionTier, SourceAttribution};

    fn sample_video() -> Video {
        Video {
            id: PathRef("creator/videos/abc123def45".to_string()),
            channel: PathRef("creator/channels/demo-yt".to_string()),
            content_series: None,
            platform_video_id: "abc123def45".to_string(),
            title: "Test Video".to_string(),
            description: "A test video.".to_string(),
            kind: VideoKind::RegularVod,
            published_at: "2026-04-01T15:00:00Z".to_string(),
            duration_seconds: 933,
            category_id: Some("28".to_string()),
            tags: vec!["ai".to_string(), "agents".to_string()],
            default_language: Some("en".to_string()),
            default_audio_language: Some("en".to_string()),
            broadcast_state: BroadcastState::None,
            thumbnail_default_url: None,
            thumbnail_high_url: None,
            thumbnail_maxres_url: None,
            definition: VideoDefinition::Hd,
            privacy_status: VideoPrivacyStatus::Public,
            upload_status: VideoUploadStatus::Processed,
            license: VideoLicense::PlatformDefault,
            embeddable: true,
            made_for_kids: false,
            contains_synthetic_media: false,
            caption_available: true,
            has_paid_product_placement: false,
            topic_categories: vec![],
            statistics: VideoStatistics {
                view_count: 12_345,
                like_count: 678,
                comment_count: 42,
            },
            livestream_started_at: None,
            livestream_ended_at: None,
            livestream_scheduled_for: None,
            provenance: SyncProvenance {
                synced_at: "2026-05-05T08:30:00Z".to_string(),
                data_class: DataClass::Metadata,
                retention_tier: RetentionTier::ThirtyDayStrict,
                source_attribution: SourceAttribution::PlatformDataApi,
            },
        }
    }

    #[test]
    fn video_field_names_have_no_brand() {
        let v = sample_video();
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"platform_video_id\""));
        assert!(json.contains("\"broadcast_state\""));
        assert!(json.contains("\"has_paid_product_placement\""));
        assert!(json.contains("\"contains_synthetic_media\""));
        // Field names must not leak any platform brand.
        for forbidden in ["\"youtube_video_id\"", "\"live_broadcast_content\""] {
            assert!(
                !json.contains(forbidden),
                "Video JSON must not contain field '{forbidden}'; got {json}",
            );
        }
    }

    #[test]
    fn video_livestream_fields_serialize_when_set() {
        let mut v = sample_video();
        v.livestream_started_at = Some("2026-04-01T15:00:00Z".to_string());
        v.livestream_ended_at = Some("2026-04-01T16:30:00Z".to_string());
        v.livestream_scheduled_for = Some("2026-04-01T15:00:00Z".to_string());
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"livestream_started_at\""));
        assert!(json.contains("\"livestream_ended_at\""));
        assert!(json.contains("\"livestream_scheduled_for\""));
    }

    // ----- exhaustive enum-variant round-trip coverage -----

    // ----- Video.kind heuristic boundary tests -----
    //
    // The doc-comment on `VideoKind` documents the deterministic
    // heuristic the connector applies to map (duration_seconds,
    // broadcast_state, livestream_started_at) → VideoKind. The
    // heuristic itself lives in the connector layer; what we lock down
    // here is that every VideoKind value the heuristic would pick
    // round-trips identically through serde when stored on a Video.

    /// Apply the deterministic heuristic from `VideoKind` doc-comments.
    /// Mirrors the rule the connector layer uses; keeping it here as a
    /// test-only helper means the schema test pins the rule against
    /// drift even though the production heuristic lives elsewhere.
    fn classify_video(
        duration_seconds: u64,
        broadcast_state: BroadcastState,
        livestream_started_at: Option<&str>,
    ) -> VideoKind {
        if broadcast_state == BroadcastState::Live {
            return VideoKind::Live;
        }
        if broadcast_state == BroadcastState::Upcoming {
            return VideoKind::Upcoming;
        }
        // broadcast_state == None below.
        if livestream_started_at.is_some() {
            return VideoKind::LivestreamVod;
        }
        if duration_seconds <= 60 {
            return VideoKind::Short;
        }
        VideoKind::RegularVod
    }

    #[test]
    fn video_kind_heuristic_short_at_boundary() {
        // 60s exactly → Short. 61s → RegularVod. 0s → Short. 59s → Short.
        assert_eq!(
            classify_video(0, BroadcastState::None, None),
            VideoKind::Short
        );
        assert_eq!(
            classify_video(59, BroadcastState::None, None),
            VideoKind::Short
        );
        assert_eq!(
            classify_video(60, BroadcastState::None, None),
            VideoKind::Short
        );
        assert_eq!(
            classify_video(61, BroadcastState::None, None),
            VideoKind::RegularVod
        );
    }

    #[test]
    fn video_kind_heuristic_regular_vod_for_long_videos() {
        for duration in [120, 600, 1800, 3600] {
            assert_eq!(
                classify_video(duration, BroadcastState::None, None),
                VideoKind::RegularVod,
                "duration {duration}s with no livestream metadata must classify as regular_vod"
            );
        }
    }

    #[test]
    fn video_kind_heuristic_livestream_vod_when_started_recorded() {
        // A finished livestream archived as VOD has broadcast_state ==
        // None AND livestream_started_at != None. Always classifies as
        // livestream_vod regardless of duration.
        for duration in [30, 60, 600, 3600, 14400] {
            assert_eq!(
                classify_video(duration, BroadcastState::None, Some("2026-04-01T15:00:00Z"),),
                VideoKind::LivestreamVod,
                "duration {duration}s with livestream_started_at must classify as livestream_vod"
            );
        }
    }

    #[test]
    fn video_kind_heuristic_live_takes_precedence_over_duration() {
        // broadcast_state == Live wins over duration; the heuristic
        // does not look at duration once the live signal is present.
        for duration in [0, 60, 3600] {
            assert_eq!(
                classify_video(duration, BroadcastState::Live, Some("2026-04-01T15:00:00Z"),),
                VideoKind::Live
            );
            assert_eq!(
                classify_video(duration, BroadcastState::Live, None),
                VideoKind::Live
            );
        }
    }

    #[test]
    fn video_kind_heuristic_upcoming_for_scheduled_streams() {
        // broadcast_state == Upcoming + livestream_scheduled_for set →
        // Upcoming. The heuristic does not consider duration_seconds
        // for upcoming streams (none has aired yet).
        assert_eq!(
            classify_video(0, BroadcastState::Upcoming, None),
            VideoKind::Upcoming
        );
    }

    #[test]
    fn video_kind_heuristic_round_trips_through_serde_for_every_kind() {
        // Every VideoKind value the heuristic picks must round-trip
        // through serde identically when stored on a `Video`.
        for kind in [
            VideoKind::RegularVod,
            VideoKind::Short,
            VideoKind::LivestreamVod,
            VideoKind::Live,
            VideoKind::Upcoming,
        ] {
            let mut v = sample_video();
            v.kind = kind;
            let json = serde_json::to_string(&v).unwrap();
            let back: Video = serde_json::from_str(&json).unwrap();
            assert_eq!(back.kind, kind);
        }
    }

    // ----- Video edge cases -----

    #[test]
    fn video_round_trips_with_paid_product_placement_set() {
        let mut v = sample_video();
        v.has_paid_product_placement = true;
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"has_paid_product_placement\":true"));
        let back: Video = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
    }

    #[test]
    fn video_round_trips_with_synthetic_media_disclosure() {
        // Post-2024 AI-generated content disclosure flag.
        let mut v = sample_video();
        v.contains_synthetic_media = true;
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"contains_synthetic_media\":true"));
        let back: Video = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
    }

    #[test]
    fn video_round_trips_with_creative_commons_license() {
        let mut v = sample_video();
        v.license = VideoLicense::CreativeCommons;
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"license\":\"creative_commons\""));
        let back: Video = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
    }

    #[test]
    fn video_round_trips_with_multi_tag_and_long_description() {
        let mut v = sample_video();
        v.tags = vec![
            "ai".to_string(),
            "agents".to_string(),
            "tutorial".to_string(),
            "software-design".to_string(),
            "founder".to_string(),
            "rust".to_string(),
            "typescript".to_string(),
        ];
        v.description =
            "A long description with newlines\nand special characters: <>&\"'".to_string();
        let json = serde_json::to_string(&v).unwrap();
        let back: Video = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
    }

    #[test]
    fn video_with_content_series_reference_round_trips() {
        let mut v = sample_video();
        v.content_series = Some(crate::common::PathRef(
            "creator/content-series/weekly-deepdive".to_string(),
        ));
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"content_series\""));
        let back: Video = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
    }

    #[test]
    fn video_round_trips_at_duration_zero_and_extremes() {
        // Zero-second videos are pathological but valid (a corrupted
        // upload still has a row). Extreme durations (24h livestream
        // VOD = 86400s, week-long marathon = 604800s) must encode.
        for duration in [0, 1, 60, 86400, 604800, u64::MAX] {
            let mut v = sample_video();
            v.duration_seconds = duration;
            let json = serde_json::to_string(&v).unwrap();
            let back: Video = serde_json::from_str(&json).unwrap();
            assert_eq!(back.duration_seconds, duration);
        }
    }

    #[test]
    fn video_with_all_optional_fields_unset_round_trips() {
        // Brand-new upload, mid-processing — most optional fields are
        // None. The shape must encode minimally and round-trip.
        let v = Video {
            id: crate::common::PathRef("creator/videos/fresh".to_string()),
            channel: crate::common::PathRef("creator/channels/main".to_string()),
            content_series: None,
            platform_video_id: "abc".to_string(),
            title: "Fresh".to_string(),
            description: String::new(),
            kind: VideoKind::RegularVod,
            published_at: "2026-05-05T00:00:00Z".to_string(),
            duration_seconds: 0,
            category_id: None,
            tags: vec![],
            default_language: None,
            default_audio_language: None,
            broadcast_state: BroadcastState::None,
            thumbnail_default_url: None,
            thumbnail_high_url: None,
            thumbnail_maxres_url: None,
            definition: VideoDefinition::Hd,
            privacy_status: VideoPrivacyStatus::Public,
            upload_status: VideoUploadStatus::Uploaded,
            license: VideoLicense::PlatformDefault,
            embeddable: true,
            made_for_kids: false,
            contains_synthetic_media: false,
            caption_available: false,
            has_paid_product_placement: false,
            topic_categories: vec![],
            statistics: VideoStatistics {
                view_count: 0,
                like_count: 0,
                comment_count: 0,
            },
            livestream_started_at: None,
            livestream_ended_at: None,
            livestream_scheduled_for: None,
            provenance: SyncProvenance {
                synced_at: "2026-05-05T00:00:00Z".to_string(),
                data_class: DataClass::Metadata,
                retention_tier: RetentionTier::ThirtyDayStrict,
                source_attribution: SourceAttribution::PlatformDataApi,
            },
        };
        let json = serde_json::to_string(&v).unwrap();
        let back: Video = serde_json::from_str(&json).unwrap();
        assert_eq!(v, back);
        for absent in [
            "\"content_series\"",
            "\"category_id\"",
            "\"tags\"",
            "\"default_language\"",
            "\"default_audio_language\"",
            "\"thumbnail_default_url\"",
            "\"thumbnail_high_url\"",
            "\"thumbnail_maxres_url\"",
            "\"topic_categories\"",
            "\"livestream_started_at\"",
            "\"livestream_ended_at\"",
            "\"livestream_scheduled_for\"",
        ] {
            assert!(
                !json.contains(absent),
                "Optional fields with None must skip; found {absent}"
            );
        }
    }
}
