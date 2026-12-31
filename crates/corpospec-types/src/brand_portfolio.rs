//! Plural Brand portfolio — House-of-Brands vs
//! Branded-House Aaker model with brand-to-entity PathRef linkage.
//!
//! Distinct from the existing `brand::BrandArchitecture` (which is the
//! portfolio summary) and `brand::SubBrand` (flat nested sub-brand list).
//! v1.0 promotes Brand to a first-class plural pillar; this module
//! defines the per-brand record type.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Aaker brand-architecture role per BDR 0065 §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BrandArchitectureRole {
    /// Master brand — the primary brand under which products ship. A
    /// Branded-House has exactly one; a House-of-Brands has ≥2 peer
    /// masters.
    Master,
    /// Sub-brand — endorsed by a master brand (Branded-House model).
    Sub,
    /// Endorsed brand — independent identity with weak master-brand
    /// endorsement (Aaker's "endorsed" position).
    Endorsed,
    /// Trade name — operating name distinct from legal name; not a brand
    /// in the marketing sense but used for commerce.
    TradeName,
    /// Co-branded — joint identity with a partner.
    CoBranded,
    /// White-label — partner-branded, manufactured by us.
    WhiteLabel,
}

/// Lifecycle status of a Brand record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BrandStatus {
    Concept,
    Active,
    Dormant,
    Retired,
}

/// Plural Brand record per BDR 0065 §2.
///
/// One record per brand in the company's portfolio. Multiple brands per
/// entity is the House-of-Brands shape (P&G; Beevelop UG with Skywatch +
/// Skytrack + Unstarter + Knock historically). Multiple entities under
/// one brand is the cross-entity brand-licensing shape (Diageo with
/// Smirnoff). The schema supports both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Brand {
    /// PathRef identifier, conventionally `brand/portfolio/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Brand name as used in commerce.
    pub name: String,
    /// Legal entity that owns the brand (and typically the trademarks).
    /// PathRef into BDR 0064 Entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub owning_entity_id: PathRef,
    /// Parent brand when this is a sub-brand / endorsed brand. PathRef
    /// into another Brand record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-portfolio"])))]
    pub parent_brand_id: Option<PathRef>,
    /// Architecture role.
    pub architecture_role: BrandArchitectureRole,
    /// PathRef into `brand/foundations/<slug>.yaml` — the brand-foundation
    /// record (mission, values, archetype, positioning, narrative).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-foundation"])))]
    pub foundation_ref: PathRef,
    /// Editorial voice for products under this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-voice"])))]
    pub voice_ref: Option<PathRef>,
    /// Products using this brand. A product can carry multiple brands.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub applies_to_products: Vec<PathRef>,
    /// Geographies in which this brand is used.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applies_to_markets: Vec<IsoCountry>,
    /// When the brand spans multiple legal entities (cross-licensing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub applies_to_entities: Vec<PathRef>,
    /// PathRefs into `legal/trademarks/<slug>` (BDR 0077 trademark
    /// register).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["intellectual-property"])))]
    pub trademark_refs: Vec<PathRef>,
    /// Wikidata QID for the brand (e.g. Microsoft = `Q2283`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wikidata_qid: Option<WikidataQid>,
    /// When the brand became live.
    pub activated: IsoDate,
    /// When the brand was sunset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired: Option<IsoDate>,
    /// Status.
    pub status: BrandStatus,
    /// Confidentiality classification for the record itself (brand records
    /// are typically `public`).
    pub confidentiality: Confidentiality,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Brand {
    /// Whether this brand is currently in market.
    pub fn is_active(&self) -> bool {
        self.status == BrandStatus::Active && self.retired.is_none()
    }

    /// Whether this brand plays the master-brand role (Branded-House
    /// anchor or House-of-Brands peer-master).
    pub fn is_master(&self) -> bool {
        self.architecture_role == BrandArchitectureRole::Master
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_brand() -> Brand {
        Brand {
            id: PathRef("brand/portfolio/demo".into()),
            name: "Demo".into(),
            owning_entity_id: PathRef("entity/sample-entity".into()),
            parent_brand_id: None,
            architecture_role: BrandArchitectureRole::Master,
            foundation_ref: PathRef("brand/foundations/demo".into()),
            voice_ref: None,
            applies_to_products: vec![PathRef("product/portfolio/demo".into())],
            applies_to_markets: vec![
                IsoCountry("DE".into()),
                IsoCountry("AT".into()),
                IsoCountry("CH".into()),
            ],
            applies_to_entities: vec![],
            trademark_refs: vec![PathRef("legal/trademarks/dpma-demo".into())],
            wikidata_qid: None,
            activated: IsoDate("2026-05-25".into()),
            retired: None,
            status: BrandStatus::Active,
            confidentiality: Confidentiality::Public,
            note: None,
        }
    }

    #[test]
    fn is_active_true_for_active_unretired() {
        let brand = sample_brand();
        assert!(brand.is_active());
    }

    #[test]
    fn is_active_false_when_retired() {
        let mut brand = sample_brand();
        brand.retired = Some(IsoDate("2028-12-31".into()));
        assert!(!brand.is_active());
    }

    #[test]
    fn is_active_false_when_status_dormant() {
        let mut brand = sample_brand();
        brand.status = BrandStatus::Dormant;
        assert!(!brand.is_active());
    }

    #[test]
    fn is_master_detection() {
        let brand = sample_brand();
        assert!(brand.is_master());

        let mut sub = brand.clone();
        sub.architecture_role = BrandArchitectureRole::Sub;
        assert!(!sub.is_master());
    }
}
