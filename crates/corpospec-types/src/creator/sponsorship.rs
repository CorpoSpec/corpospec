//! `Sponsorship` — creator-authored brand-deal record.
//!
//! `creator_authored` retention tier; never synced from any creator
//! platform. The `Video.has_paid_product_placement` flag (where the
//! host platform exposes one) cross-checks creator-authored sponsorship
//! records for disclosure-compliance audit — a video flagged as paid
//! placement on the platform without a corresponding sponsorship
//! record surfaces as a domain-consistency advisory.

use serde::{Deserialize, Serialize};

use crate::common::{MonetaryAmount, PathRef, Period};

/// Identifier of the sponsoring counterparty.
///
/// `entity_ref` covers the case where the sponsor is itself an `Entity` in
/// the tenant's CorpoSpec (e.g. a parent company sponsoring a subsidiary's
/// channel); `external` covers the common case of a third-party brand that
/// is not part of the tenant's CorpoSpec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Sponsor {
    /// Sponsor is an `Entity` in the same tenant's CorpoSpec.
    EntityRef {
        #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
        entity_id: PathRef,
    },
    /// Sponsor is an external brand not represented in CorpoSpec.
    External {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contact_email: Option<String>,
    },
}

/// Lifecycle status of a sponsorship deal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SponsorshipStatus {
    Negotiating,
    Signed,
    InFlight,
    Delivered,
    Closed,
    Cancelled,
}

/// A creator-authored sponsorship deal record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Sponsorship {
    /// CorpoSpec PathRef (e.g. `creator/sponsorships/2026-q2-acme-deal`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Channel the sponsorship runs on.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["channel"])))]
    pub channel: PathRef,
    pub title: String,
    pub sponsor: Sponsor,
    pub deal_value: MonetaryAmount,
    pub period: Period,
    /// Free-text description of what the creator owes the sponsor
    /// (integrations, dedicated videos, story embeds, etc.).
    pub deliverables: String,
    pub status: SponsorshipStatus,
    /// Free-text payment-terms summary (e.g. "50% on signature, 50% on
    /// delivery"). Detailed contract resides in the legal pillar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_terms: Option<String>,
    /// Videos delivered under this sponsorship; PathRef list to
    /// `creator/videos/`. Cross-checks against `Video.has_paid_product_placement`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["video"])))]
    pub associated_videos: Vec<PathRef>,
    /// Optional revenue-stream record this sponsorship credits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["revenue-stream"])))]
    pub associated_revenue_stream: Option<PathRef>,
    /// Optional contract record under `legal/contracts/` for the signed
    /// agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub contract: Option<PathRef>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{IsoCurrency, IsoDate, PeriodType};

    #[test]
    fn sponsor_external_kind_serialised() {
        let s = Sponsor::External {
            name: "Brand".to_string(),
            contact_email: None,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"kind\":\"external\""));
        assert!(json.contains("\"name\":\"Brand\""));
    }

    #[test]
    fn sponsor_entity_ref_kind_serialised() {
        let s = Sponsor::EntityRef {
            entity_id: PathRef("entity/parent-co".to_string()),
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"kind\":\"entity_ref\""));
    }

    // ----- exhaustive variant coverage -----

    fn make_sponsorship(status: SponsorshipStatus) -> Sponsorship {
        Sponsorship {
            id: PathRef("creator/sponsorships/2026-q2-sample".to_string()),
            channel: PathRef("creator/channels/main".to_string()),
            title: "Sample".to_string(),
            sponsor: Sponsor::External {
                name: "Sample".to_string(),
                contact_email: None,
            },
            deal_value: MonetaryAmount {
                amount: 25_000.0,
                currency: IsoCurrency("EUR".to_string()),
            },
            period: Period {
                period_type: PeriodType::Duration,
                start: IsoDate("2026-04-01".to_string()),
                end: Some(IsoDate("2026-06-30".to_string())),
            },
            deliverables: "Two integrations.".to_string(),
            status,
            payment_terms: None,
            associated_videos: vec![],
            associated_revenue_stream: None,
            contract: None,
        }
    }

    #[test]
    fn sponsorship_round_trips_for_every_lifecycle_status() {
        // Status transitions Negotiating →
        // Signed → InFlight → Delivered → Closed are valid; Cancelled
        // is reachable from any state. Type-layer accepts every
        // variant; transition validation is connector-side.
        for status in [
            SponsorshipStatus::Negotiating,
            SponsorshipStatus::Signed,
            SponsorshipStatus::InFlight,
            SponsorshipStatus::Delivered,
            SponsorshipStatus::Closed,
            SponsorshipStatus::Cancelled,
        ] {
            let s = make_sponsorship(status);
            let json = serde_json::to_string(&s).unwrap();
            let back: Sponsorship = serde_json::from_str(&json).unwrap();
            assert_eq!(s, back);
        }
    }

    #[test]
    fn sponsor_external_round_trips_with_contact_email() {
        let s = Sponsor::External {
            name: "Brand Co".to_string(),
            contact_email: Some("partnerships@brand.example".to_string()),
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"contact_email\""));
        let back: Sponsor = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn sponsor_external_round_trips_without_contact_email() {
        let s = Sponsor::External {
            name: "Brand Co".to_string(),
            contact_email: None,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("\"contact_email\""));
        let back: Sponsor = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn sponsorship_round_trips_with_associated_videos() {
        // A multi-deliverable sponsorship cross-references each
        // delivered video. Cross-checks against `Video.has_paid_product_placement`.
        let mut s = make_sponsorship(SponsorshipStatus::Delivered);
        s.associated_videos = vec![
            PathRef("creator/videos/abc111".to_string()),
            PathRef("creator/videos/abc222".to_string()),
            PathRef("creator/videos/abc333".to_string()),
        ];
        let json = serde_json::to_string(&s).unwrap();
        let back: Sponsorship = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
        assert_eq!(back.associated_videos.len(), 3);
    }

    #[test]
    fn sponsorship_round_trips_with_revenue_stream_and_contract() {
        let mut s = make_sponsorship(SponsorshipStatus::Closed);
        s.associated_revenue_stream =
            Some(PathRef("creator/revenue-streams/sponsorships".to_string()));
        s.contract = Some(PathRef("legal/contracts/2026-q2-sample".to_string()));
        let json = serde_json::to_string(&s).unwrap();
        let back: Sponsorship = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }
}
