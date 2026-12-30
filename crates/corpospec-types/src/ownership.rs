//! Multi-entity ownership graph — typed directed edges between entities.
//!
//! Replaces the prose `OwnershipChain` (equity.rs) with a
//! first-class edge record carrying equity / voting / economic percentages
//! and an IFRS 10/11/IAS 28 control-type discriminator. The validator
//! enforces graph integrity at layer 4 (sum of equity percentages per
//! subject = 100.0 ± 0.01, edges back parent_organization / subsidiaries
//! PathRefs, no cycles in direct/indirect control).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Type of control held over the subject entity per IFRS 10/11/IAS 28.
///
/// - `Direct` — the holder controls the subject through equity / voting
///   majority. Triggers IFRS 10 full consolidation.
/// - `Indirect` — the holder controls the subject *through* one or more
///   intermediate entities. Same consolidation treatment but the chain is
///   walked via the `OwnershipInterest` graph.
/// - `Joint` — jointly controlled per IFRS 11. Triggers proportional or
///   equity-method consolidation depending on classification.
/// - `SignificantInfluence` — IAS 28 ≥20% rebuttable presumption.
/// - `None` — minority financial interest with no control or significant
///   influence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ControlType {
    Direct,
    Indirect,
    Joint,
    SignificantInfluence,
    None,
}

/// GLEIF LEI Level 2 parent relationship type. Exports cleanly to GLEIF's
/// Relationship Record per ISO 17442-2:2020.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeiRelationshipType {
    IsDirectParent,
    IsUltimateParent,
    IsBranchOf,
}

/// Typed directed edge between two entities in the ownership graph.
///
/// Every `Entity.parent_organization` PathRef and every entry in
/// `Entity.subsidiaries` must be backed by exactly one `OwnershipInterest`
/// record with the matching `holder` / `subject`. The validator enforces
/// this invariant at layer 4 (L4-OWNGRAPH-2 / L4-OWNGRAPH-3 from ownership rules).
///
/// Multiple edges with the same `(holder, subject)` are allowed only when
/// `divested` differs — historical edges remain for audit; the current
/// state is computed from the set with `divested: None`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OwnershipInterest {
    /// PathRef identifier for this edge, conventionally
    /// `entity/ownership/<holder-slug>-to-<subject-slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef into `entity/**` or `people/**` (founder direct holdings are
    /// valid edges).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub holder: PathRef,
    /// PathRef into `entity/**` (only entities can be the subject of an
    /// ownership interest — natural persons hold, they are not held).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub subject: PathRef,
    /// Economic equity share, in percent (0.0 to 100.0).
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub equity_percentage: f64,
    /// Voting share, in percent. May differ from `equity_percentage` for
    /// dual-class shares, preferred-veto rights, etc.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub voting_percentage: f64,
    /// Economic interest (dividend right). When absent, defaults to
    /// `equity_percentage`. Diverges for participating preferred and profit
    /// interests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub economic_percentage: Option<f64>,
    /// Control type per IFRS 10/11/IAS 28.
    pub control_type: ControlType,
    /// PathRef into the instrument that grants the interest — typically
    /// `entity/equity/stock-classes/<slug>` or
    /// `entity/equity/convertibles/<slug>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class", "convertible-instrument-doc"])))]
    pub instrument: Option<PathRef>,
    /// `true` when the holder is a nominee for an undisclosed beneficial
    /// owner. Triggers UBO disclosure path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nominee_arrangement: Option<bool>,
    /// Effective date the interest came into existence.
    pub acquired: IsoDate,
    /// Effective date of divestiture. When set, the edge is historical and
    /// excluded from current-state queries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divested: Option<IsoDate>,
    /// GLEIF Level 2 parent-relationship classification when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lei_relationship_type: Option<LeiRelationshipType>,
    /// Free-form context (e.g. "Nominee for the Member family trust"). Prose
    /// is allowed *next to* the typed fields, never instead of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl OwnershipInterest {
    /// Whether this edge is currently active (not divested).
    pub fn is_active(&self) -> bool {
        self.divested.is_none()
    }

    /// Whether this edge triggers IFRS 10 consolidation by the holder.
    /// Direct control with >50% equity OR explicit Direct/Indirect control_type.
    pub fn triggers_consolidation(&self) -> bool {
        matches!(
            self.control_type,
            ControlType::Direct | ControlType::Indirect
        ) && self.equity_percentage > 50.0
    }

    /// Effective economic percentage — defaults to `equity_percentage` when
    /// `economic_percentage` is unset.
    pub fn effective_economic_percentage(&self) -> f64 {
        self.economic_percentage.unwrap_or(self.equity_percentage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_edge() -> OwnershipInterest {
        OwnershipInterest {
            id: PathRef("entity/ownership/sample-entity-to-sample-llc".into()),
            holder: PathRef("entity/sample-entity".into()),
            subject: PathRef("entity/sample-entity".into()),
            equity_percentage: 100.0,
            voting_percentage: 100.0,
            economic_percentage: None,
            control_type: ControlType::Direct,
            instrument: Some(PathRef(
                "entity/equity/stock-classes/sample-entity-stammkapital".into(),
            )),
            nominee_arrangement: None,
            acquired: IsoDate("2026-05-25".into()),
            divested: None,
            lei_relationship_type: Some(LeiRelationshipType::IsDirectParent),
            note: None,
        }
    }

    #[test]
    fn is_active_returns_true_when_not_divested() {
        let edge = sample_edge();
        assert!(edge.is_active());
    }

    #[test]
    fn is_active_returns_false_when_divested() {
        let mut edge = sample_edge();
        edge.divested = Some(IsoDate("2027-06-01".into()));
        assert!(!edge.is_active());
    }

    #[test]
    fn triggers_consolidation_for_direct_majority() {
        let edge = sample_edge();
        assert!(edge.triggers_consolidation());
    }

    #[test]
    fn does_not_trigger_consolidation_for_minority() {
        let mut edge = sample_edge();
        edge.equity_percentage = 30.0;
        assert!(!edge.triggers_consolidation());
    }

    #[test]
    fn does_not_trigger_consolidation_for_joint_control() {
        let mut edge = sample_edge();
        edge.control_type = ControlType::Joint;
        assert!(!edge.triggers_consolidation());
    }

    #[test]
    fn effective_economic_percentage_defaults_to_equity() {
        let edge = sample_edge();
        assert_eq!(edge.effective_economic_percentage(), 100.0);
    }

    #[test]
    fn effective_economic_percentage_uses_override() {
        let mut edge = sample_edge();
        edge.economic_percentage = Some(75.0);
        assert_eq!(edge.effective_economic_percentage(), 75.0);
    }
}
