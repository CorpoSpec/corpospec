//! `ContentSeries` — creator-authored editorial bucket grouping videos
//! that share a recurring theme (e.g. a weekly podcast, a monthly Q&A,
//! a coding-tutorial series).
//!
//! `creator_authored` retention tier; never synced from any creator
//! platform. Cross-references `Video` records via PathRef.

use serde::{Deserialize, Serialize};

use crate::common::PathRef;

/// Publication cadence of a content series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PublicationCadence {
    Daily,
    Weekly,
    Biweekly,
    Monthly,
    Quarterly,
    /// No fixed cadence — episodes ship when the creator decides.
    Irregular,
}

/// Lifecycle status of a content series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ContentSeriesStatus {
    Active,
    Archived,
    Planned,
}

/// A creator-authored editorial bucket grouping videos that share a theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContentSeries {
    /// CorpoSpec PathRef (e.g. `creator/content-series/weekly-deepdive`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Channel this series runs on.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["channel"])))]
    pub channel: PathRef,
    pub title: String,
    /// URL-friendly slug used in the path key. Stable across renames.
    pub slug: String,
    pub description: String,
    pub publication_cadence: PublicationCadence,
    pub status: ContentSeriesStatus,
    /// Episodes in publication order; PathRef list to `creator/videos/`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["video"])))]
    pub episodes: Vec<PathRef>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ----- exhaustive variant coverage -----

    fn make_series(cadence: PublicationCadence, status: ContentSeriesStatus) -> ContentSeries {
        ContentSeries {
            id: PathRef("creator/content-series/test".to_string()),
            channel: PathRef("creator/channels/main".to_string()),
            title: "Test Series".to_string(),
            slug: "test".to_string(),
            description: "A test.".to_string(),
            publication_cadence: cadence,
            status,
            episodes: vec![],
        }
    }

    #[test]
    fn content_series_round_trips_for_every_cadence_status_pair() {
        for cadence in [
            PublicationCadence::Daily,
            PublicationCadence::Weekly,
            PublicationCadence::Biweekly,
            PublicationCadence::Monthly,
            PublicationCadence::Quarterly,
            PublicationCadence::Irregular,
        ] {
            for status in [
                ContentSeriesStatus::Active,
                ContentSeriesStatus::Archived,
                ContentSeriesStatus::Planned,
            ] {
                let s = make_series(cadence, status);
                let json = serde_json::to_string(&s).unwrap();
                let back: ContentSeries = serde_json::from_str(&json).unwrap();
                assert_eq!(s, back);
            }
        }
    }

    #[test]
    fn content_series_with_long_episode_list_preserves_order() {
        // The episodes vector orders the publication sequence — order
        // must be preserved exactly through encode/decode.
        let mut s = make_series(PublicationCadence::Weekly, ContentSeriesStatus::Active);
        s.episodes = (1..=20)
            .map(|i| PathRef(format!("creator/videos/ep{i:03}")))
            .collect();
        let json = serde_json::to_string(&s).unwrap();
        let back: ContentSeries = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
        for (i, ep) in back.episodes.iter().enumerate() {
            let want = i + 1;
            assert_eq!(ep.0, format!("creator/videos/ep{want:03}"));
        }
    }

    #[test]
    fn content_series_with_empty_episodes_omits_field() {
        let s = make_series(PublicationCadence::Irregular, ContentSeriesStatus::Planned);
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            !json.contains("\"episodes\""),
            "empty episodes vector must skip serialization"
        );
        let back: ContentSeries = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }
}
