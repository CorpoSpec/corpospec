//! Optional scope for metrics and financial records. A scope identifies the entity, brand or product being measured.

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::consolidation::ConsolidationMethod;

/// Scope of a metric measurement. At most one of `entity / product /
/// segment / brand` may be set per `MetricScope` (the validator enforces).
/// When all four are `None` and `consolidated: true`, the measurement is
/// at the group level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MetricScope {
    /// Entity the metric applies to (consolidation level or single
    /// entity). PathRef into Entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: Option<PathRef>,
    /// Product the metric applies to. For per-product MRR / churn / NPS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    /// Operating segment the metric applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["operating-segment"])))]
    pub segment: Option<PathRef>,
    /// Brand the metric applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-portfolio"])))]
    pub brand: Option<PathRef>,
    /// Geographic scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geo: Option<IsoCountry>,
    /// `true` when this measurement is at the consolidation parent level
    /// (group-wide). Implicit when all of entity/product/segment/brand
    /// are `None`.
    #[serde(default)]
    pub consolidated: bool,
}

impl MetricScope {
    /// Whether the scope is at the consolidation parent level (no
    /// narrowing dimensions set).
    pub fn is_consolidated(&self) -> bool {
        self.consolidated
            || (self.entity.is_none()
                && self.product.is_none()
                && self.segment.is_none()
                && self.brand.is_none()
                && self.geo.is_none())
    }

    /// Count of narrowing dimensions set. Validator hint at v1.0 enforces
    /// at most one of entity/product/segment/brand (geo is orthogonal —
    /// it can co-exist with any of them).
    pub fn narrowing_dimensions_count(&self) -> usize {
        usize::from(self.entity.is_some())
            + usize::from(self.product.is_some())
            + usize::from(self.segment.is_some())
            + usize::from(self.brand.is_some())
    }

    /// Whether the scope respects the invariant (at most one
    /// of entity/product/segment/brand).
    pub fn is_valid(&self) -> bool {
        self.narrowing_dimensions_count() <= 1
    }
}

/// Kind of financial-model scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FinancialScopeKind {
    /// Consolidated group-level model. `ref_` references the
    /// ConsolidationGroup PathRef.
    Consolidated,
    /// Per-entity model. `ref_` references the Entity PathRef.
    Entity,
    /// Per-segment model. `ref_` references the OperatingSegment PathRef.
    Segment,
    /// Per-product model. `ref_` references the Product PathRef.
    Product,
    /// Per-brand model. `ref_` references the Brand PathRef.
    Brand,
}

/// Reference to a single inter-company elimination at consolidation time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IntercompanyElimination {
    /// PathRef into InterCompanyRelationship that drives this
    /// elimination.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["intercompany"])))]
    pub relationship_ref: PathRef,
    /// PathRef into the chart-of-accounts entry that flows.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["coa"])))]
    pub account_ref: PathRef,
    /// Description of the elimination (free-form: "Service fee Example
    /// UG → OpCo GmbH").
    pub description: String,
}

/// Scope and consolidation method declaration on a FinancialModel record.
///
/// When `kind: Consolidated`, `ref_` MUST be a ConsolidationGroup PathRef
/// and `consolidation_method` declares how this model rolls up to the
/// parent. When `kind: Entity/Segment/Product/Brand`, `ref_` is the
/// corresponding PathRef.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FinancialScope {
    pub kind: FinancialScopeKind,
    /// PathRef interpretation depends on `kind` (see FinancialScopeKind
    /// variants).
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "ref")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["consolidation", "entity", "operating-segment", "product", "brand-portfolio"])))]
    pub ref_: Option<PathRef>,
    /// How this model rolls up to the consolidated parent. Reuses BDR
    /// 0064 ConsolidationMethod enum.
    pub consolidation_method: ConsolidationMethod,
    /// Intercompany eliminations applied at consolidation. Empty for
    /// non-consolidated scope.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub eliminations: Vec<IntercompanyElimination>,
}

impl FinancialScope {
    /// Whether this scope represents the consolidation parent.
    pub fn is_consolidated(&self) -> bool {
        self.kind == FinancialScopeKind::Consolidated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_scope_default_is_consolidated() {
        let scope = MetricScope {
            entity: None,
            product: None,
            segment: None,
            brand: None,
            geo: None,
            consolidated: false,
        };
        assert!(scope.is_consolidated());
        assert!(scope.is_valid());
        assert_eq!(scope.narrowing_dimensions_count(), 0);
    }

    #[test]
    fn metric_scope_with_product_narrows() {
        let scope = MetricScope {
            entity: None,
            product: Some(PathRef("product/portfolio/sample-suite".into())),
            segment: None,
            brand: None,
            geo: None,
            consolidated: false,
        };
        assert!(!scope.is_consolidated());
        assert!(scope.is_valid());
        assert_eq!(scope.narrowing_dimensions_count(), 1);
    }

    #[test]
    fn metric_scope_with_two_narrowers_invalid() {
        let scope = MetricScope {
            entity: Some(PathRef("entity/sample-entity".into())),
            product: Some(PathRef("product/portfolio/demo".into())),
            segment: None,
            brand: None,
            geo: None,
            consolidated: false,
        };
        assert!(!scope.is_valid());
        assert_eq!(scope.narrowing_dimensions_count(), 2);
    }

    #[test]
    fn metric_scope_geo_coexists_with_product() {
        // Geo is orthogonal — does not count toward narrowing limit.
        let scope = MetricScope {
            entity: None,
            product: Some(PathRef("product/portfolio/sample-suite".into())),
            segment: None,
            brand: None,
            geo: Some(IsoCountry("DE".into())),
            consolidated: false,
        };
        assert!(scope.is_valid());
        assert_eq!(scope.narrowing_dimensions_count(), 1);
    }

    #[test]
    fn financial_scope_uses_ref_alias_in_json() {
        let scope = FinancialScope {
            kind: FinancialScopeKind::Entity,
            ref_: Some(PathRef("entity/sample-entity".into())),
            consolidation_method: ConsolidationMethod::Full,
            eliminations: vec![],
        };
        let json = serde_json::to_string(&scope).unwrap();
        // `ref_` field is serialised under JSON key "ref" (avoiding
        // ref-keyword clash in Rust).
        assert!(json.contains("\"ref\":"));
        assert!(!json.contains("ref_"));
    }

    #[test]
    fn financial_scope_consolidated_flag() {
        let scope = FinancialScope {
            kind: FinancialScopeKind::Consolidated,
            ref_: Some(PathRef("entity/consolidation/sample-group".into())),
            consolidation_method: ConsolidationMethod::Full,
            eliminations: vec![],
        };
        assert!(scope.is_consolidated());

        let entity_scope = FinancialScope {
            kind: FinancialScopeKind::Entity,
            ref_: Some(PathRef("entity/sample-entity".into())),
            consolidation_method: ConsolidationMethod::Full,
            eliminations: vec![],
        };
        assert!(!entity_scope.is_consolidated());
    }
}
