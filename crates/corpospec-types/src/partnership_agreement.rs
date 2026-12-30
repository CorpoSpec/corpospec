//! Strategic-partnership agreement
//!
//! Captures non-customer / non-vendor relationships: resellers,
//! referral partners, technology integrations, co-marketing,
//! strategic alliances, channel partnerships. Distinct from
//! `contract.rs` (the legal artefact) in that this pillar tracks
//! the *commercial* side — economics, governance cadence, KPI
//! targets — that drives partner motion. Aligned with Forrester
//! channel-partnership taxonomies + the SaaS GTM "partner ecosystem"
//! conventions.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Partnership kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PartnershipKind {
    /// Reseller (partner sells our product).
    Reseller,
    /// Referral (partner sends leads).
    Referral,
    /// Affiliate (revenue-share on tracked links).
    Affiliate,
    /// Technology / integration (interop only).
    Integration,
    /// Solution / implementation partner.
    Solution,
    /// OEM (embeds our product in theirs).
    Oem,
    /// Co-marketing / co-selling.
    CoMarketing,
    /// Strategic alliance (joint planning).
    StrategicAlliance,
    /// Investor-led partnership.
    InvestorReferral,
    /// Standards body / consortium.
    StandardsConsortium,
}

/// Partnership tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PartnershipTier {
    /// Self-serve / authorised.
    Authorised,
    Silver,
    Gold,
    Platinum,
    /// Custom / strategic.
    Strategic,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PartnershipStatus {
    Discussion,
    PilotInFlight,
    Active,
    Underperforming,
    WoundDown,
    Terminated,
}

/// Compensation model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CompensationModel {
    /// Revenue share on closed deals.
    RevShare,
    /// Flat referral fee per qualified lead.
    PerLead,
    /// Flat fee per closed deal.
    PerClose,
    /// Margin on resold seats.
    Margin,
    /// MDF (marketing development fund) reimbursement.
    Mdf,
    /// No compensation (technology integration only).
    None,
}

/// Performance metric snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PartnershipPerformance {
    pub leads_sourced: i32,
    pub opportunities_created: i32,
    pub closed_won: i32,
    /// Sourced revenue (deal closures attributed to partner).
    pub sourced_revenue: f64,
    /// Influenced revenue (partner played a role but not sole source).
    pub influenced_revenue: f64,
}

impl Default for PartnershipPerformance {
    fn default() -> Self {
        Self {
            leads_sourced: 0,
            opportunities_created: 0,
            closed_won: 0,
            sourced_revenue: 0.0,
            influenced_revenue: 0.0,
        }
    }
}

/// Partnership-agreement record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PartnershipAgreement {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub partner_name: String,
    /// PathRef to the partner entity (when modelled).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub partner_ref: Option<PathRef>,
    pub kind: PartnershipKind,
    pub tier: PartnershipTier,
    pub status: PartnershipStatus,
    pub compensation_model: CompensationModel,
    /// Revenue-share or referral-fee percentage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revenue_share_pct: Option<f64>,
    /// Per-lead or per-close flat fee.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flat_fee_amount: Option<f64>,
    pub currency: IsoCurrency,
    /// Whether the partnership is exclusive in any region or vertical.
    pub exclusive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclusivity_scope: Option<String>,
    /// PathRef to the underlying legal contract.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub contract_ref: PathRef,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    /// Quarterly business review (QBR) cadence — ISO duration.
    pub governance_cadence: String,
    /// Owners on each side.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub our_owner: PathRef,
    pub partner_contact: String,
    /// Performance KPIs / targets.
    pub annual_target_revenue: f64,
    pub performance: PartnershipPerformance,
    /// PathRefs to integration artefacts (API specs, marketplace).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["integration", "artefact"])))]
    pub integration_refs: Vec<PathRef>,
    pub confidentiality: Confidentiality,
}

impl PartnershipAgreement {
    /// Whether the partnership is currently in force.
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            PartnershipStatus::Active | PartnershipStatus::PilotInFlight
        )
    }

    /// Attainment vs annual target (decimal; 1.0 = on target).
    pub fn target_attainment(&self) -> f64 {
        if self.annual_target_revenue == 0.0 {
            return 0.0;
        }
        self.performance.sourced_revenue / self.annual_target_revenue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_partnership() -> PartnershipAgreement {
        PartnershipAgreement {
            id: PathRef("market/partnerships/example-systemintegrator".into()),
            entity: PathRef("entity/sample-entity".into()),
            partner_name: "Example System Integrator GmbH".into(),
            partner_ref: None,
            kind: PartnershipKind::Solution,
            tier: PartnershipTier::Gold,
            status: PartnershipStatus::Active,
            compensation_model: CompensationModel::RevShare,
            revenue_share_pct: Some(20.0),
            flat_fee_amount: None,
            currency: IsoCurrency("EUR".into()),
            exclusive: false,
            exclusivity_scope: None,
            contract_ref: PathRef("legal/contracts/example-si-partnership-2026".into()),
            effective_from: IsoDate("2026-04-01".into()),
            effective_to: Some(IsoDate("2027-03-31".into())),
            governance_cadence: "P3M".into(),
            our_owner: PathRef("people/team/partnerships".into()),
            partner_contact: "contact@example.org".into(),
            annual_target_revenue: 120_000.0,
            performance: PartnershipPerformance {
                leads_sourced: 18,
                opportunities_created: 5,
                closed_won: 2,
                sourced_revenue: 32_000.0,
                influenced_revenue: 12_000.0,
            },
            integration_refs: vec![],
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn tier_orderable() {
        assert!(PartnershipTier::Platinum > PartnershipTier::Gold);
    }

    #[test]
    fn is_active_true() {
        let p = sample_partnership();
        assert!(p.is_active());
    }

    #[test]
    fn target_attainment_at_partial() {
        let p = sample_partnership();
        // 32k / 120k ≈ 0.267
        let att = p.target_attainment();
        assert!((att - (32_000.0 / 120_000.0)).abs() < 1e-9);
    }
}
