//! Litigation register
//!
//! Captures every active dispute, claim, regulatory enforcement, or
//! arbitration. IAS 37 (Provisions, Contingent Liabilities and
//! Contingent Assets) requires the entity to provision when an
//! outflow is probable and reliably estimable; disclose contingent
//! liabilities otherwise. Disclosure threshold for material
//! litigation: "more likely than not" (≥50% probability of adverse
//! outcome).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Dispute / case category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LitigationKind {
    /// Commercial dispute (supplier / customer).
    Commercial,
    /// Employment (wrongful termination, discrimination).
    Employment,
    /// Intellectual property (infringement, opposition).
    IntellectualProperty,
    /// Privacy / data-protection enforcement (Art. 83 GDPR fine).
    PrivacyEnforcement,
    /// Regulatory enforcement (BaFin, FCA, SEC).
    RegulatoryEnforcement,
    /// Antitrust / competition.
    Antitrust,
    /// Tax dispute / audit.
    TaxDispute,
    /// Shareholder / governance dispute.
    Shareholder,
    /// Product liability.
    ProductLiability,
    /// Class action.
    ClassAction,
    /// Investigation (criminal / regulatory).
    Investigation,
    Other,
}

/// Position in the dispute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LitigationRole {
    Claimant,
    Defendant,
    /// Third-party witness / contributor.
    ThirdParty,
}

/// Case lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LitigationStatus {
    /// Pre-action (cease-and-desist / negotiation).
    PreAction,
    /// Formal complaint filed.
    Filed,
    Discovery,
    InTrial,
    InAppeal,
    /// In arbitration / mediation.
    InAdr,
    Settled,
    /// Judgement / decision rendered.
    Judgement,
    Closed,
    Withdrawn,
}

/// Outcome likelihood per IAS 37.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OutcomeLikelihood {
    /// Remote (<10%) — IAS 37: no disclosure required.
    Remote,
    /// Possible (10–50%) — disclose as contingent liability.
    Possible,
    /// Probable (>50%) — provision required if reliably estimable.
    Probable,
    /// Virtually certain (≥95%) — recognise as liability.
    VirtuallyCertain,
}

/// Litigation record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Litigation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: LitigationKind,
    pub role: LitigationRole,
    pub status: LitigationStatus,
    /// Counterparty name (free-form).
    pub counterparty: String,
    /// Counterparty jurisdiction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counterparty_jurisdiction: Option<IsoCountry>,
    /// Court / forum (e.g. "Landgericht Berlin", "ICC arbitration",
    /// "BaFin", "AG Tiergarten").
    pub forum: String,
    pub jurisdiction: IsoCountry,
    /// Case / docket number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case_number: Option<String>,
    pub currency: IsoCurrency,
    /// Claim amount (claimant) or exposure (defendant).
    pub claim_amount: f64,
    /// Accrued provision under IAS 37 (None if not yet provisioned).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accrued_provision: Option<f64>,
    pub outcome_likelihood: OutcomeLikelihood,
    /// External counsel (PathRef to vendor record).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub external_counsel: Option<PathRef>,
    /// Internal sponsor.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub internal_owner: PathRef,
    pub opened_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<IsoDate>,
    /// Whether the case is material enough for IR / board disclosure.
    pub material_for_disclosure: bool,
    /// Description summary.
    pub summary: String,
    /// PathRefs to case-related documents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document_refs: Vec<PathRef>,
    /// PathRef to related security incident, regulatory filing, etc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-incident", "regulatory-filing"])))]
    pub related_ref: Option<PathRef>,
    pub confidentiality: Confidentiality,
}

impl Litigation {
    /// Whether IAS 37 provision is required (Probable / Virtually
    /// Certain — i.e. outflow probable + amount reliably estimable).
    pub fn ias37_provision_required(&self) -> bool {
        matches!(
            self.outcome_likelihood,
            OutcomeLikelihood::Probable | OutcomeLikelihood::VirtuallyCertain
        )
    }

    /// Whether IAS 37 disclosure as a contingent liability is
    /// required (Possible).
    pub fn ias37_contingent_disclosure_required(&self) -> bool {
        matches!(self.outcome_likelihood, OutcomeLikelihood::Possible)
    }

    /// Whether the case is open.
    pub fn is_open(&self) -> bool {
        !matches!(
            self.status,
            LitigationStatus::Settled | LitigationStatus::Closed | LitigationStatus::Withdrawn
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_case() -> Litigation {
        Litigation {
            id: PathRef("legal/litigation/2026-001-sample-payment".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: LitigationKind::Commercial,
            role: LitigationRole::Claimant,
            status: LitigationStatus::PreAction,
            counterparty: "Sample Brake Co. GmbH".into(),
            counterparty_jurisdiction: Some(IsoCountry("DE".into())),
            forum: "Landgericht Berlin".into(),
            jurisdiction: IsoCountry("DE".into()),
            case_number: None,
            currency: IsoCurrency("EUR".into()),
            claim_amount: 24_000.0,
            accrued_provision: None,
            outcome_likelihood: OutcomeLikelihood::Probable,
            external_counsel: Some(PathRef("vendors/lawyers/example-rae".into())),
            internal_owner: PathRef("people/team/general-counsel".into()),
            opened_at: IsoDate("2026-05-01".into()),
            closed_at: None,
            material_for_disclosure: false,
            summary: "Unpaid invoice — formal demand letter sent; awaiting response.".into(),
            document_refs: vec![],
            related_ref: None,
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn likelihood_orderable() {
        assert!(OutcomeLikelihood::VirtuallyCertain > OutcomeLikelihood::Possible);
    }

    #[test]
    fn ias37_provision_required_when_probable() {
        let c = sample_case();
        assert!(c.ias37_provision_required());
    }

    #[test]
    fn ias37_provision_not_required_when_possible() {
        let mut c = sample_case();
        c.outcome_likelihood = OutcomeLikelihood::Possible;
        assert!(!c.ias37_provision_required());
        assert!(c.ias37_contingent_disclosure_required());
    }

    #[test]
    fn is_open_when_pre_action() {
        let c = sample_case();
        assert!(c.is_open());
    }

    #[test]
    fn is_open_false_when_settled() {
        let mut c = sample_case();
        c.status = LitigationStatus::Settled;
        assert!(!c.is_open());
    }
}
