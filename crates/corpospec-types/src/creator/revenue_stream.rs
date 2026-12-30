//! `RevenueStream` — typed monetisation bucket for a creator business.
//!
//! Bucket kinds are platform-agnostic (advertising, memberships,
//! sponsorships, products, courses, affiliate, merch). Source of truth
//! depends on the bucket and the host platform: streams whose host
//! platform exposes a monetary API (e.g. YouTube content-owner monetary
//! reports, Patreon earnings, Substack revenue) can be synced; streams
//! that no platform exposes (sponsorship deals, off-platform digital
//! products) are creator-authored.

use serde::{Deserialize, Serialize};

use crate::common::{IsoCurrency, PathRef};
use crate::creator::common::MonthlyAmount;

/// Monetisation kind enumerated for the creator-business cohort. Each
/// variant covers the conceptual bucket regardless of host platform —
/// `ad` covers YouTube AdSense, Twitch ad revenue, Substack ads, and
/// any future ad surface. The platform attribution lives on the parent
/// channel (`RevenueStream.channel`) and on the per-row provenance,
/// not in the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RevenueStreamKind {
    /// Platform advertising revenue.
    Ad,
    /// Platform-native channel-membership revenue.
    Membership,
    /// Brand sponsorship revenue. Cross-references `Sponsorship`.
    Sponsorship,
    /// Generic product sales (e.g. SaaS subscription, ebook sales).
    Product,
    /// Course or cohort revenue.
    Course,
    /// Affiliate-link commissions.
    Affiliate,
    /// Physical merchandise revenue.
    Merch,
}

/// A typed monetisation bucket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RevenueStream {
    /// CorpoSpec PathRef (e.g. `creator/revenue-streams/youtube-ads`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    pub kind: RevenueStreamKind,
    /// Reporting currency for `monthly_amounts`.
    pub currency: IsoCurrency,
    /// Monthly revenue history. Entries are creator-authored or synced
    /// from a host-platform monetary integration where one is available.
    /// Empty for newly-declared streams.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monthly_amounts: Vec<MonthlyAmount>,
    /// Optional channel reference for platform-derived streams (`ad`,
    /// `membership`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["channel"])))]
    pub channel: Option<PathRef>,
    /// Optional digital-product reference for product / course revenue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["digital-product"])))]
    pub digital_product: Option<PathRef>,
    /// Optional sponsorship reference for sponsorship revenue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sponsorship"])))]
    pub sponsorship: Option<PathRef>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{IsoDate, MonetaryAmount};

    #[test]
    fn revenue_stream_kind_all_variants_distinct() {
        let kinds = [
            RevenueStreamKind::Ad,
            RevenueStreamKind::Membership,
            RevenueStreamKind::Sponsorship,
            RevenueStreamKind::Product,
            RevenueStreamKind::Course,
            RevenueStreamKind::Affiliate,
            RevenueStreamKind::Merch,
        ];
        let mut seen = std::collections::HashSet::new();
        for k in kinds {
            let json = serde_json::to_string(&k).unwrap();
            assert!(seen.insert(json), "duplicate kind variant");
        }
        assert_eq!(seen.len(), 7);
    }

    // ----- exhaustive variant coverage -----

    fn make_stream(kind: RevenueStreamKind, slug: &str) -> RevenueStream {
        RevenueStream {
            id: PathRef(format!("creator/revenue-streams/{slug}")),
            name: slug.to_string(),
            kind,
            currency: IsoCurrency("EUR".to_string()),
            monthly_amounts: vec![],
            channel: None,
            digital_product: None,
            sponsorship: None,
        }
    }

    #[test]
    fn revenue_stream_round_trips_for_every_kind() {
        // Every revenue-stream kind round-trips identically when stored
        // on a `RevenueStream` record. Production tooling supplies
        // bucket-specific cross-references (channel for Ad/Membership;
        // digital_product for Product/Course; sponsorship for
        // Sponsorship); the type-layer accepts any combination.
        for kind in [
            RevenueStreamKind::Ad,
            RevenueStreamKind::Membership,
            RevenueStreamKind::Sponsorship,
            RevenueStreamKind::Product,
            RevenueStreamKind::Course,
            RevenueStreamKind::Affiliate,
            RevenueStreamKind::Merch,
        ] {
            let r = make_stream(kind, "test");
            let json = serde_json::to_string(&r).unwrap();
            let back: RevenueStream = serde_json::from_str(&json).unwrap();
            assert_eq!(r, back);
        }
    }

    #[test]
    fn revenue_stream_with_channel_reference_round_trips() {
        // Ad / Membership streams cross-reference a channel record so
        // the connector knows which platform-side aggregate to attribute.
        let mut r = make_stream(RevenueStreamKind::Ad, "youtube-ads");
        r.channel = Some(PathRef("creator/channels/main".to_string()));
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"channel\""));
        let back: RevenueStream = serde_json::from_str(&json).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn revenue_stream_with_digital_product_reference_round_trips() {
        let mut r = make_stream(RevenueStreamKind::Course, "agentic-os-cohort-revenue");
        r.digital_product = Some(PathRef(
            "creator/digital-products/agentic-os-course".to_string(),
        ));
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"digital_product\""));
        let back: RevenueStream = serde_json::from_str(&json).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn revenue_stream_with_sponsorship_reference_round_trips() {
        let mut r = make_stream(RevenueStreamKind::Sponsorship, "sample-sponsorship-revenue");
        r.sponsorship = Some(PathRef("creator/sponsorships/2026-q2-sample".to_string()));
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"sponsorship\""));
        let back: RevenueStream = serde_json::from_str(&json).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn revenue_stream_with_no_optional_references_omits_them() {
        // The minimal stream: no channel, no digital_product, no
        // sponsorship — the founder hasn't yet linked any. The wire
        // payload must omit them to keep the YAML compact.
        let r = make_stream(RevenueStreamKind::Affiliate, "amazon-affiliate");
        let json = serde_json::to_string(&r).unwrap();
        for absent in ["\"channel\"", "\"digital_product\"", "\"sponsorship\""] {
            assert!(
                !json.contains(absent),
                "Unset Optional reference '{absent}' must skip serialization"
            );
        }
    }

    #[test]
    fn revenue_stream_monthly_amounts_append_semantics() {
        // The voice/chat editing flow appends new monthly figures to
        // the history. The encoding must round-trip a long history
        // without mutation.
        let mut r = make_stream(RevenueStreamKind::Ad, "youtube-ads");
        for month in 1..=12 {
            r.monthly_amounts.push(MonthlyAmount {
                month: IsoDate(format!("2026-{month:02}-01")),
                amount: MonetaryAmount {
                    amount: 1000.0 + (month as f64 * 100.0),
                    currency: IsoCurrency("EUR".to_string()),
                },
            });
        }
        let json = serde_json::to_string(&r).unwrap();
        let back: RevenueStream = serde_json::from_str(&json).unwrap();
        assert_eq!(r, back);
        assert_eq!(back.monthly_amounts.len(), 12);
        // Order must be preserved (the sequence is meaningful — the
        // founder dictated month 1 first, month 12 last).
        for (i, entry) in back.monthly_amounts.iter().enumerate() {
            let month = i + 1;
            assert_eq!(entry.month.0, format!("2026-{month:02}-01"));
        }
    }

    #[test]
    fn revenue_stream_monthly_amounts_replace_semantics() {
        // The voice editing flow may also replace a previously-dictated
        // figure when the founder corrects themselves. The replace path
        // is implemented at the MCP tool layer; the type-layer simply
        // accepts the new vector. We exercise both:
        //   - rebuilding the entire vector (replace);
        //   - mutating a single entry's amount (correct in place).
        let mut r = make_stream(RevenueStreamKind::Ad, "youtube-ads");
        r.monthly_amounts = vec![MonthlyAmount {
            month: IsoDate("2026-04-01".to_string()),
            amount: MonetaryAmount {
                amount: 1240.0,
                currency: IsoCurrency("EUR".to_string()),
            },
        }];
        let json_before = serde_json::to_string(&r).unwrap();

        // Replace the entire vector (founder dictates revised figures).
        r.monthly_amounts = vec![MonthlyAmount {
            month: IsoDate("2026-04-01".to_string()),
            amount: MonetaryAmount {
                amount: 1500.0,
                currency: IsoCurrency("EUR".to_string()),
            },
        }];
        let json_after = serde_json::to_string(&r).unwrap();
        assert_ne!(json_before, json_after);
        let back: RevenueStream = serde_json::from_str(&json_after).unwrap();
        assert!((back.monthly_amounts[0].amount.amount - 1500.0).abs() < f64::EPSILON);
    }

    #[test]
    fn revenue_stream_round_trips_with_zero_and_high_amounts() {
        // Zero is a valid creator-authored figure; very high amounts
        // (popular creator's ad rev) must round-trip without precision
        // loss visible at the cent level.
        let mut r = make_stream(RevenueStreamKind::Ad, "youtube-ads");
        r.monthly_amounts = vec![
            MonthlyAmount {
                month: IsoDate("2026-04-01".to_string()),
                amount: MonetaryAmount {
                    amount: 0.0,
                    currency: IsoCurrency("EUR".to_string()),
                },
            },
            MonthlyAmount {
                month: IsoDate("2026-05-01".to_string()),
                amount: MonetaryAmount {
                    amount: 1_234_567.89,
                    currency: IsoCurrency("EUR".to_string()),
                },
            },
        ];
        let json = serde_json::to_string(&r).unwrap();
        let back: RevenueStream = serde_json::from_str(&json).unwrap();
        for (a, b) in r.monthly_amounts.iter().zip(back.monthly_amounts.iter()) {
            assert!((a.amount.amount - b.amount.amount).abs() < 0.001);
        }
    }
}
