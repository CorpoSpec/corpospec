//! Published content asset
//!
//! Captures every externally-published artefact: blog post, video,
//! podcast episode, whitepaper, case study, press release, social
//! post. Distinct from `knowledge_artefact.rs` (internal wiki) and
//! `campaign.rs` (campaign / programme). Content assets are the
//! individual deliverables a campaign emits and the marketing team
//! ships. Schema.org `CreativeWork` informs the field taxonomy.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Content asset kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    BlogPost,
    Video,
    Podcast,
    Webinar,
    Whitepaper,
    CaseStudy,
    PressRelease,
    SocialPost,
    Newsletter,
    ConferenceTalk,
    Demo,
    Tutorial,
    OpenSourceRelease,
    Research,
    /// Customer / community spotlight.
    Spotlight,
}

/// Publication channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PublicationChannel {
    /// Own website / blog.
    OwnedWebsite,
    /// Social — LinkedIn.
    LinkedIn,
    /// Social — X.
    X,
    /// Social — Bluesky.
    Bluesky,
    /// Social — Mastodon.
    Mastodon,
    /// YouTube.
    YouTube,
    /// Spotify.
    Spotify,
    /// Apple Podcasts.
    ApplePodcasts,
    /// GitHub.
    GitHub,
    /// Hacker News.
    HackerNews,
    /// Reddit.
    Reddit,
    /// Press / news wire.
    PressWire,
    /// Conference programme.
    Conference,
    /// External publication (Substack, Medium, Forbes).
    ExternalPublication,
    /// Customer / partner channel.
    PartnerChannel,
}

/// Content status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ContentStatus {
    Drafting,
    InReview,
    Approved,
    Scheduled,
    Published,
    /// Updated / republished.
    Updated,
    /// Unpublished / taken down.
    Unpublished,
    Archived,
}

/// Performance metrics snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContentPerformance {
    pub views: i64,
    pub unique_visitors: i64,
    pub avg_dwell_seconds: f64,
    pub social_shares: i32,
    pub backlinks: i32,
    /// Conversions attributed to this asset.
    pub conversions: i32,
}

impl Default for ContentPerformance {
    fn default() -> Self {
        Self {
            views: 0,
            unique_visitors: 0,
            avg_dwell_seconds: 0.0,
            social_shares: 0,
            backlinks: 0,
            conversions: 0,
        }
    }
}

/// Content-asset record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContentAsset {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: ContentKind,
    pub status: ContentStatus,
    pub title: String,
    pub summary: String,
    /// Primary author (PathRef into people).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub author: PathRef,
    /// Co-authors / contributors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub co_authors: Vec<PathRef>,
    /// Channel of first publication.
    pub primary_channel: PublicationChannel,
    /// Cross-posted channels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secondary_channels: Vec<PublicationChannel>,
    /// Canonical URL.
    pub url: String,
    /// Date scheduled for publication.
    pub scheduled_for: IsoDate,
    /// Actual publication date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_on: Option<IsoDate>,
    /// Last meaningful update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_updated_on: Option<IsoDate>,
    /// Topic tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topic_tags: Vec<String>,
    /// Target audience (free-form).
    pub target_audience: String,
    /// PathRef to the campaign this asset belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["campaign"])))]
    pub campaign_ref: Option<PathRef>,
    /// PathRef to the related BDR (e.g. brand voice).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-voice"])))]
    pub brand_voice_ref: Option<PathRef>,
    /// Whether the asset is gated (requires form submission).
    pub gated: bool,
    /// Approver / editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub approver: Option<PathRef>,
    pub performance: ContentPerformance,
    pub confidentiality: Confidentiality,
}

impl ContentAsset {
    /// Whether the asset is currently public.
    pub fn is_public(&self) -> bool {
        matches!(
            self.status,
            ContentStatus::Published | ContentStatus::Updated
        ) && !matches!(self.confidentiality, Confidentiality::Restricted)
    }

    /// Conversion-rate (conversions / views), if computable.
    pub fn conversion_rate(&self) -> Option<f64> {
        if self.performance.views == 0 {
            None
        } else {
            Some(self.performance.conversions as f64 / self.performance.views as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_asset() -> ContentAsset {
        ContentAsset {
            id: PathRef("market/content/sample-release-announcement".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: ContentKind::BlogPost,
            status: ContentStatus::Published,
            title: "Annual product update".into(),
            summary: "An open standard for representing company structure, governance, finance, people, and operations in Git.".into(),
            author: PathRef("people/team/member".into()),
            co_authors: vec![],
            primary_channel: PublicationChannel::OwnedWebsite,
            secondary_channels: vec![PublicationChannel::LinkedIn, PublicationChannel::HackerNews],
            url: "https://example.org/news/annual-plan".into(),
            scheduled_for: IsoDate("2026-08-15".into()),
            published_on: Some(IsoDate("2026-08-15".into())),
            last_updated_on: None,
            topic_tags: vec!["catalog".into(), "retail".into(), "v1".into()],
            target_audience: "Existing customers and partners".into(),
            campaign_ref: Some(PathRef("market/campaigns/2026-q2-new-release".into())),
            brand_voice_ref: Some(PathRef("brand/voice".into())),
            gated: false,
            approver: Some(PathRef("people/team/member".into())),
            performance: ContentPerformance {
                views: 18_400,
                unique_visitors: 11_200,
                avg_dwell_seconds: 245.0,
                social_shares: 187,
                backlinks: 23,
                conversions: 64,
            },
            confidentiality: Confidentiality::Public,
        }
    }

    #[test]
    fn is_public_true_when_published_public() {
        let a = sample_asset();
        assert!(a.is_public());
    }

    #[test]
    fn conversion_rate_computes() {
        let a = sample_asset();
        let cr = a.conversion_rate().unwrap();
        assert!((cr - (64.0 / 18_400.0)).abs() < 1e-9);
    }
}
