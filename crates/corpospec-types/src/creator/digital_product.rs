//! `DigitalProduct` — courses, cohorts, templates, ebooks, or other
//! creator-built digital products sold to the audience.
//!
//! `creator_authored` retention tier; never synced from any creator
//! platform.

use serde::{Deserialize, Serialize};

use crate::common::{IsoDate, MonetaryAmount, PathRef};

/// Type of digital product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DigitalProductKind {
    /// On-demand recorded course.
    Course,
    /// Cohort-based course with a defined start and end.
    Cohort,
    /// Reusable downloadable template (notion, figma, etc.).
    Template,
    /// PDF or e-reader-format book.
    Ebook,
    /// Self-serve software product.
    Saas,
    /// Paid community / membership not sold through the host
    /// platform's native membership product.
    Community,
    /// Catch-all for digital products not covered by the named variants.
    Other,
}

/// Lifecycle status of a digital product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DigitalProductStatus {
    Planned,
    InDevelopment,
    Launched,
    Sunset,
}

/// A creator-built digital product sold to the audience.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DigitalProduct {
    /// CorpoSpec PathRef (e.g. `creator/digital-products/agentic-os-course`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Owning legal entity that sells this product.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity_id: PathRef,
    pub name: String,
    /// URL-friendly slug used in the path key.
    pub slug: String,
    pub kind: DigitalProductKind,
    pub description: String,
    pub price: MonetaryAmount,
    /// First public availability date. Optional for products still in
    /// development.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_date: Option<IsoDate>,
    pub status: DigitalProductStatus,
    /// Revenue-stream records that credit this product. PathRef list to
    /// `creator/revenue-streams/`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["revenue-stream"])))]
    pub associated_revenue_streams: Vec<PathRef>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::IsoCurrency;

    // ----- exhaustive variant coverage -----

    fn make_product(kind: DigitalProductKind, status: DigitalProductStatus) -> DigitalProduct {
        DigitalProduct {
            id: PathRef("creator/digital-products/test".to_string()),
            entity_id: PathRef("entity/company".to_string()),
            name: "Test".to_string(),
            slug: "test".to_string(),
            kind,
            description: String::new(),
            price: MonetaryAmount {
                amount: 99.0,
                currency: IsoCurrency("EUR".to_string()),
            },
            launch_date: None,
            status,
            associated_revenue_streams: vec![],
        }
    }

    #[test]
    fn digital_product_round_trips_every_kind_status_pair() {
        for kind in [
            DigitalProductKind::Course,
            DigitalProductKind::Cohort,
            DigitalProductKind::Template,
            DigitalProductKind::Ebook,
            DigitalProductKind::Saas,
            DigitalProductKind::Community,
            DigitalProductKind::Other,
        ] {
            for status in [
                DigitalProductStatus::Planned,
                DigitalProductStatus::InDevelopment,
                DigitalProductStatus::Launched,
                DigitalProductStatus::Sunset,
            ] {
                let p = make_product(kind, status);
                let json = serde_json::to_string(&p).unwrap();
                let back: DigitalProduct = serde_json::from_str(&json).unwrap();
                assert_eq!(p, back);
            }
        }
    }

    #[test]
    fn digital_product_round_trips_with_launch_date() {
        let mut p = make_product(DigitalProductKind::Course, DigitalProductStatus::Launched);
        p.launch_date = Some(crate::common::IsoDate("2026-09-01".to_string()));
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"launch_date\""));
        let back: DigitalProduct = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn digital_product_round_trips_without_launch_date() {
        // Pre-launch product — no launch_date yet.
        let p = make_product(DigitalProductKind::Cohort, DigitalProductStatus::Planned);
        let json = serde_json::to_string(&p).unwrap();
        assert!(
            !json.contains("\"launch_date\""),
            "Unset launch_date must skip serialization"
        );
        let back: DigitalProduct = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn digital_product_round_trips_with_revenue_stream_references() {
        let mut p = make_product(DigitalProductKind::Course, DigitalProductStatus::Launched);
        p.associated_revenue_streams = vec![
            PathRef("creator/revenue-streams/course-direct".to_string()),
            PathRef("creator/revenue-streams/course-affiliate".to_string()),
        ];
        let json = serde_json::to_string(&p).unwrap();
        let back: DigitalProduct = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
        assert_eq!(back.associated_revenue_streams.len(), 2);
    }

    #[test]
    fn digital_product_kind_saas_wire_form() {
        // `Saas` is a special-case rename: snake_case lowercase
        // produces "saas" not "s_a_a_s". Pin the wire form.
        let json = serde_json::to_string(&DigitalProductKind::Saas).unwrap();
        assert_eq!(json, "\"saas\"");
    }
}
