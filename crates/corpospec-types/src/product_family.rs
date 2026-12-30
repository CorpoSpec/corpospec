//! Related products grouped by shared commercial characteristics.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Why these products are grouped into a family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FamilyType {
    /// SKU / variant tree under a common parent product (size, colour,
    /// region, tier).
    VariantTree,
    /// Same product cloned across entities for licensing / jurisdictional
    /// reasons (e.g. EU + US versions of the same SaaS owned by
    /// different group entities).
    CrossEntityClone,
    /// Products sharing a platform (e.g. iOS app + Android app + web).
    PlatformFamily,
    /// Seasonal collection or campaign drop.
    SeasonalCollection,
    /// Bundle / suite of complementary products marketed together.
    Bundle,
}

/// Product family record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProductFamily {
    /// PathRef identifier, conventionally `product/families/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Human-readable family name.
    pub name: String,
    /// One-paragraph description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// PathRefs into `product/portfolio/<slug>` records — family members.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub members: Vec<PathRef>,
    /// Family classification.
    pub family_type: FamilyType,
    /// The entity that defines the family roadmap (typically a brand
    /// owner). Optional for cross-entity families with shared
    /// governance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub governing_entity: Option<PathRef>,
}

impl ProductFamily {
    /// Number of products in the family.
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// Whether the family represents a single hierarchical tree (only
    /// variant trees have implicit parent-product semantics).
    pub fn is_hierarchical(&self) -> bool {
        self.family_type == FamilyType::VariantTree
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_count_matches_list() {
        let family = ProductFamily {
            id: PathRef("product/families/x".into()),
            name: "X".into(),
            description: None,
            members: vec![
                PathRef("product/portfolio/a".into()),
                PathRef("product/portfolio/b".into()),
            ],
            family_type: FamilyType::Bundle,
            governing_entity: None,
        };
        assert_eq!(family.member_count(), 2);
    }

    #[test]
    fn is_hierarchical_only_for_variant_tree() {
        let mut family = ProductFamily {
            id: PathRef("product/families/x".into()),
            name: "X".into(),
            description: None,
            members: vec![],
            family_type: FamilyType::VariantTree,
            governing_entity: None,
        };
        assert!(family.is_hierarchical());

        family.family_type = FamilyType::PlatformFamily;
        assert!(!family.is_hierarchical());

        family.family_type = FamilyType::Bundle;
        assert!(!family.is_hierarchical());
    }
}
