//! Operating segment per IFRS 8 / ASC 280.
//!
//! A component of an entity (or group) for which discrete
//! financial information is available and which the chief operating
//! decision-maker (CODM) reviews to allocate resources and assess
//! performance. The 10% materiality test (IFRS 8 §13 / ASC 280-10-50-12)
//! determines reportability.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// What kind of segment this is, per IFRS 8 §11 + ASC 280-10-50-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SegmentKind {
    /// Operating segment — engages in business activities, results are
    /// regularly reviewed by the CODM. The IFRS 8 primary definition.
    Operating,
    /// Geographic segment.
    Geographic,
    /// Customer-type segment (e.g. enterprise vs SMB vs consumer).
    CustomerType,
    /// Product-line segment.
    ProductLine,
    /// Business-unit segment (when the company organises by BU rather than
    /// by product or geography).
    BusinessUnit,
}

/// Operational status of an OperatingSegment record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SegmentStatus {
    Active,
    Restructured,
    Discontinued,
}

/// IFRS 8 / ASC 280 Operating Segment record.
///
/// One record per segment per reporting period. Membership is by PathRef
/// into BDR 0065 plural Product / Brand records, BDR 0064 Entity records,
/// and (for geographic segments) ISO 3166-1 country codes. The CODM is
/// the role that reviews segment performance and allocates resources —
/// IFRS 8 §7 mandates explicit CODM identification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OperatingSegment {
    /// PathRef identifier, conventionally
    /// `financials/segments/<segment-slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef into `entity/<slug>` — the consolidation parent that
    /// reports this segment.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub parent: PathRef,
    /// Segment classification.
    pub kind: SegmentKind,
    /// Chief Operating Decision-Maker PathRef into `people/**`. IFRS 8 §7
    /// "the function that allocates resources and assesses performance."
    /// Typically the CEO or a Strategy Committee (for committees, the
    /// PathRef points at the chair).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub codm_ref: PathRef,
    /// Aggregation basis: free-form rationale for why these members form
    /// one segment (e.g. "Personal-finance B2C consumer apps, DACH
    /// retail"). IFRS 8 §12 management-approach disclosure.
    pub aggregation_basis: String,
    /// Products in this segment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub member_products: Vec<PathRef>,
    /// Entities in this segment (relevant for multi-entity groups).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub member_entities: Vec<PathRef>,
    /// Brands in this segment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-portfolio"])))]
    pub member_brands: Vec<PathRef>,
    /// Geographic membership for `kind: geographic` segments.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub member_jurisdictions: Vec<IsoCountry>,
    /// IFRS 8 §13 + ASC 280-10-50-12 10% materiality threshold. Default
    /// 10.0; override only with rationale documented in
    /// `aggregation_basis`.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub materiality_threshold_pct: f64,
    /// Parent segment PathRef when segments are nested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["operating-segment"])))]
    pub parent_segment: Option<PathRef>,
    /// When this segment became reportable.
    pub effective_from: IsoDate,
    /// When this segment was retired or restructured (segments restructure;
    /// the historical record stays).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    /// Status.
    pub status: SegmentStatus,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl OperatingSegment {
    /// Whether this segment is currently reportable.
    pub fn is_active(&self) -> bool {
        self.status == SegmentStatus::Active && self.effective_to.is_none()
    }

    /// Whether this segment has at least one member of any kind. An
    /// empty segment is a schema bug — the validator should flag it.
    pub fn has_members(&self) -> bool {
        !self.member_products.is_empty()
            || !self.member_entities.is_empty()
            || !self.member_brands.is_empty()
            || !self.member_jurisdictions.is_empty()
    }

    /// Whether revenue / profit / asset crosses the IFRS 8 §13 10%
    /// materiality threshold. Callers supply the segment metric and the
    /// consolidated total (signs ignored — losses against losses are still
    /// material). Returns false when the consolidated total is zero.
    pub fn crosses_materiality(&self, segment_value: f64, consolidated_total: f64) -> bool {
        if consolidated_total == 0.0 {
            return false;
        }
        let pct = (segment_value.abs() / consolidated_total.abs()) * 100.0;
        pct >= self.materiality_threshold_pct
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_segment() -> OperatingSegment {
        OperatingSegment {
            id: PathRef("financials/segments/sample-suite-b2c".into()),
            parent: PathRef("entity/sample-entity".into()),
            kind: SegmentKind::Operating,
            codm_ref: PathRef("people/team/member".into()),
            aggregation_basis: "Personal-finance B2C consumer apps, DACH retail.".into(),
            member_products: vec![PathRef("product/portfolio/sample-suite".into())],
            member_entities: vec![PathRef("entity/sample-entity".into())],
            member_brands: vec![PathRef("brand/portfolio/sample-suite".into())],
            member_jurisdictions: vec![
                IsoCountry("DE".into()),
                IsoCountry("AT".into()),
                IsoCountry("CH".into()),
            ],
            materiality_threshold_pct: 10.0,
            parent_segment: None,
            effective_from: IsoDate("2014-03-01".into()),
            effective_to: None,
            status: SegmentStatus::Active,
            note: None,
        }
    }

    #[test]
    fn is_active_true_for_active_unended_segment() {
        let seg = sample_segment();
        assert!(seg.is_active());
    }

    #[test]
    fn is_active_false_when_ended() {
        let mut seg = sample_segment();
        seg.effective_to = Some(IsoDate("2027-01-01".into()));
        assert!(!seg.is_active());
    }

    #[test]
    fn is_active_false_when_discontinued() {
        let mut seg = sample_segment();
        seg.status = SegmentStatus::Discontinued;
        assert!(!seg.is_active());
    }

    #[test]
    fn has_members_true_when_products_present() {
        let seg = sample_segment();
        assert!(seg.has_members());
    }

    #[test]
    fn has_members_false_for_empty_segment() {
        let mut seg = sample_segment();
        seg.member_products.clear();
        seg.member_entities.clear();
        seg.member_brands.clear();
        seg.member_jurisdictions.clear();
        assert!(!seg.has_members());
    }

    #[test]
    fn crosses_materiality_at_threshold() {
        let seg = sample_segment();
        // Segment value 100k, consolidated 1M => 10.0% — at threshold.
        assert!(seg.crosses_materiality(100_000.0, 1_000_000.0));
        // Segment value 99k, consolidated 1M => 9.9% — below threshold.
        assert!(!seg.crosses_materiality(99_000.0, 1_000_000.0));
    }

    #[test]
    fn crosses_materiality_handles_zero_total() {
        let seg = sample_segment();
        assert!(!seg.crosses_materiality(100_000.0, 0.0));
    }

    #[test]
    fn crosses_materiality_handles_negative_values() {
        let seg = sample_segment();
        // Loss-making segment of -200k against total -1.5M => 13.3% — above.
        assert!(seg.crosses_materiality(-200_000.0, -1_500_000.0));
    }
}
