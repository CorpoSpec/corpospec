//! Vehicle kind — the role an entity plays in the group, orthogonal to
//! legal form (`EntityType`) and hierarchy role (`EntityClass`).
//!
//! An SPV is a `Corporation` (legal form) of class
//! `LegalEntity` (hierarchy role) playing the `vehicle_kind: Spv`. The
//! same Delaware LLC can be `vehicle_kind: OperatingCompany` in one
//! corpus and `vehicle_kind: Spv` in another.
//!
//! `EntityType::JointVenture` is retired at v1.0 in favour of an explicit
//! `vehicle_kind: JointVenture` field on `Entity` with the underlying
//! legal form (Corporation / Llc / Partnership) preserved separately.

use serde::{Deserialize, Serialize};

/// Vehicle kind — the role an entity plays in the group.
///
/// Distinct from `EntityType` (legal form like Corporation/LLC/GmbH) and from
/// `EntityClass` (hierarchy role like legal-entity/brand/sub-brand). See
/// BDR 0064 §4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VehicleKind {
    /// Default for most legal entities — actively operating a business.
    OperatingCompany,
    /// Owns controlling stakes in operating subsidiaries; IFRS 10 consolidation
    /// applies. A HoldCo owning one or more OpCos is the canonical example.
    HoldingCompany,
    /// Wholly-owned intermediate in a chain (often for tax or regulatory
    /// reasons). Distinct from `HoldingCompany` by intent — intermediate-
    /// holdcos do not consolidate independent reporting.
    IntermediateHoldco,
    /// Jointly controlled per IFRS 11. Replaces the retired
    /// `EntityType::JointVenture` discriminator.
    JointVenture,
    /// Single-purpose vehicle — typically a Delaware LLC or DE GmbH used for
    /// a narrowly-defined transaction, asset holding, or risk isolation.
    Spv,
    /// General partner of a fund. Manages the fund; typically holds a small
    /// economic stake.
    FundGp,
    /// Limited partnership fund itself — the vehicle that pools LP capital.
    FundLp,
    /// Family office — multi-generational wealth management vehicle.
    FamilyOffice,
    /// Search fund — operator-investors raising capital to acquire a target.
    SearchFund,
    /// Mission-driven entity with no equity holders. Surplus retained or
    /// distributed to a defined social mission.
    Foundation,
    /// Trust — beneficial-owner record carries trustee / settlor /
    /// beneficiary roles (BDR 0064 OpenQuestion 3).
    Trust,
    /// Segregated Portfolio Company structure (Cayman, BVI).
    SegregatedPortfolio,
    /// Protected Cell Company structure (Guernsey, Jersey, Isle of Man).
    ProtectedCell,
    /// HGB §13 Zweigniederlassung or equivalent — no separate legal
    /// personality from the parent.
    Branch,
    /// Marketing / liaison office with no commercial activity.
    RepresentativeOffice,
    /// OECD Model Tax Convention Art. 5 permanent establishment in a
    /// foreign jurisdiction. No separate legal personality but distinct
    /// tax presence.
    PermanentEstablishment,
}

impl VehicleKind {
    /// Iterate every variant in declaration order.
    pub fn all() -> &'static [VehicleKind] {
        &[
            Self::OperatingCompany,
            Self::HoldingCompany,
            Self::IntermediateHoldco,
            Self::JointVenture,
            Self::Spv,
            Self::FundGp,
            Self::FundLp,
            Self::FamilyOffice,
            Self::SearchFund,
            Self::Foundation,
            Self::Trust,
            Self::SegregatedPortfolio,
            Self::ProtectedCell,
            Self::Branch,
            Self::RepresentativeOffice,
            Self::PermanentEstablishment,
        ]
    }

    /// Wire identifier (snake_case).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OperatingCompany => "operating_company",
            Self::HoldingCompany => "holding_company",
            Self::IntermediateHoldco => "intermediate_holdco",
            Self::JointVenture => "joint_venture",
            Self::Spv => "spv",
            Self::FundGp => "fund_gp",
            Self::FundLp => "fund_lp",
            Self::FamilyOffice => "family_office",
            Self::SearchFund => "search_fund",
            Self::Foundation => "foundation",
            Self::Trust => "trust",
            Self::SegregatedPortfolio => "segregated_portfolio",
            Self::ProtectedCell => "protected_cell",
            Self::Branch => "branch",
            Self::RepresentativeOffice => "representative_office",
            Self::PermanentEstablishment => "permanent_establishment",
        }
    }

    /// Whether this vehicle kind triggers IFRS 10 / HGB §290 consolidation by
    /// the parent. Useful for layer-7 hints when ownership > 50% but the
    /// parent has not declared a `ConsolidationGroup` covering this entity.
    pub fn triggers_consolidation(&self) -> bool {
        matches!(
            self,
            Self::OperatingCompany | Self::HoldingCompany | Self::IntermediateHoldco | Self::Spv
        )
    }

    /// Whether this vehicle kind is exempt from consolidation under IFRS 10.27
    /// (investment-entity exception). Couples to `BusinessType::InvestmentVehicle`.
    pub fn is_investment_vehicle_exception(&self) -> bool {
        matches!(self, Self::FundGp | Self::FundLp | Self::FamilyOffice)
    }
}

impl std::fmt::Display for VehicleKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vehicle_kind_as_str_matches_serialization() {
        for kind in VehicleKind::all() {
            let json = serde_json::to_string(kind).unwrap();
            let stripped = json.trim_matches('"');
            assert_eq!(stripped, kind.as_str());
        }
    }

    #[test]
    fn vehicle_kind_all_returns_sixteen() {
        assert_eq!(VehicleKind::all().len(), 16);
    }

    #[test]
    fn vehicle_kind_all_variants_unique() {
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for kind in VehicleKind::all() {
            assert!(seen.insert(kind.as_str()), "duplicate variant {kind}");
        }
        assert_eq!(seen.len(), 16);
    }

    #[test]
    fn triggers_consolidation_returns_expected_set() {
        assert!(VehicleKind::OperatingCompany.triggers_consolidation());
        assert!(VehicleKind::HoldingCompany.triggers_consolidation());
        assert!(VehicleKind::Spv.triggers_consolidation());
        assert!(!VehicleKind::FundLp.triggers_consolidation());
        assert!(!VehicleKind::Branch.triggers_consolidation());
    }

    #[test]
    fn investment_vehicle_exception_returns_expected_set() {
        assert!(VehicleKind::FundGp.is_investment_vehicle_exception());
        assert!(VehicleKind::FundLp.is_investment_vehicle_exception());
        assert!(VehicleKind::FamilyOffice.is_investment_vehicle_exception());
        assert!(!VehicleKind::OperatingCompany.is_investment_vehicle_exception());
    }
}
