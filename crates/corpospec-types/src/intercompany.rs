//! Transactions between entities, including the underlying agreement, valuation method and supporting evidence.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Kind of inter-company arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InterCoKind {
    /// Service agreement (consulting, R&D, marketing, IT).
    ServiceAgreement,
    /// Intellectual-property licence (trademark, patent, copyright,
    /// know-how, brand).
    IpLicence,
    /// Inter-company loan.
    Loan,
    /// Guarantee provided by one entity for another's debt or obligation.
    Guarantee,
    /// Cost-sharing arrangement (R&D, marketing, infrastructure).
    CostSharing,
    /// Employee secondment between group entities.
    Secondment,
    /// Distribution arrangement (resale, commissionaire, agent).
    Distribution,
    /// Cash-pooling arrangement.
    CashPool,
}

/// OECD Transfer Pricing Guidelines Chapter II arm's-length method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TpMethod {
    /// Comparable Uncontrolled Price.
    Cup,
    /// Resale Price Method.
    ResalePrice,
    /// Cost Plus Method.
    CostPlus,
    /// Transactional Net Margin Method.
    Tnmm,
    /// Profit Split Method.
    ProfitSplit,
}

/// BEPS Action 13 documentation tier this transaction is in scope for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TpDocTier {
    /// Group-level Master File documentation.
    MasterFile,
    /// Per-entity Local File documentation.
    LocalFile,
    /// Country-by-Country Report (group revenue ≥€750M threshold).
    CbcReport,
}

/// Typed inter-company relationship record.
///
/// Note: this is the *relationship* record (continuous over time). For
/// the per-year transaction-summary record used in BDR 0072
/// TransferPricingDocs.controlled_transactions[], a separate
/// `ControlledTransaction` type is referenced from there. Both coexist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InterCompanyRelationship {
    /// PathRef identifier, conventionally
    /// `entity/intercompany/<from-slug>-to-<to-slug>-<kind>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The providing / lending / licensing entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub from: PathRef,
    /// The receiving entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub to: PathRef,
    /// Kind of arrangement.
    pub kind: InterCoKind,
    /// PathRef into `legal/contracts/<slug>` for the agreement.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub agreement: PathRef,
    /// Date the arrangement took effect.
    pub effective_from: IsoDate,
    /// Date the arrangement ended (null when active).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    /// Arm's-length method per OECD TPG Ch. II. Required for TP-applicable
    /// kinds (services, IP licence, distribution).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arms_length_method: Option<TpMethod>,
    /// Latest annual transaction value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_value: Option<MonetaryAmount>,
    /// PathRef into a benchmarking-study artifact establishing the arm's-
    /// length range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub benchmarking_study: Option<PathRef>,
    /// BEPS Action 13 documentation-tier flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation_tier: Option<TpDocTier>,
    /// Free-form description / rationale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl InterCompanyRelationship {
    /// Whether this relationship is currently active.
    pub fn is_active(&self) -> bool {
        self.effective_to.is_none()
    }

    /// Whether this relationship requires an arm's-length method
    /// declaration under OECD TPG.
    pub fn requires_arms_length_method(&self) -> bool {
        matches!(
            self.kind,
            InterCoKind::ServiceAgreement
                | InterCoKind::IpLicence
                | InterCoKind::Distribution
                | InterCoKind::Loan
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_relationship() -> InterCompanyRelationship {
        InterCompanyRelationship {
            id: PathRef("entity/intercompany/sample-entity-to-sample-entity-service".into()),
            from: PathRef("entity/sample-entity".into()),
            to: PathRef("entity/sample-entity".into()),
            kind: InterCoKind::ServiceAgreement,
            agreement: PathRef("legal/contracts/inter-co-services-2026".into()),
            effective_from: IsoDate("2026-06-01".into()),
            effective_to: None,
            arms_length_method: Some(TpMethod::CostPlus),
            annual_value: Some(MonetaryAmount {
                amount: 24_000.0,
                currency: IsoCurrency("EUR".into()),
            }),
            benchmarking_study: None,
            documentation_tier: Some(TpDocTier::LocalFile),
            description: Some("Founder service-time charge per cost-plus 10%".into()),
        }
    }

    #[test]
    fn is_active_returns_true_when_no_end_date() {
        let rel = sample_relationship();
        assert!(rel.is_active());
    }

    #[test]
    fn is_active_returns_false_when_terminated() {
        let mut rel = sample_relationship();
        rel.effective_to = Some(IsoDate("2027-12-31".into()));
        assert!(!rel.is_active());
    }

    #[test]
    fn requires_arms_length_for_tp_applicable_kinds() {
        let mut rel = sample_relationship();
        rel.kind = InterCoKind::ServiceAgreement;
        assert!(rel.requires_arms_length_method());

        rel.kind = InterCoKind::IpLicence;
        assert!(rel.requires_arms_length_method());

        rel.kind = InterCoKind::Loan;
        assert!(rel.requires_arms_length_method());

        rel.kind = InterCoKind::Secondment;
        assert!(!rel.requires_arms_length_method());

        rel.kind = InterCoKind::Guarantee;
        assert!(!rel.requires_arms_length_method());
    }
}
