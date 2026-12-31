//! Insurance terms, policy dates and claims.
//!
//! Calendar checks use the recorded coverage window and status. Assess
//! any specific loss against the policy and endorsements separately.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Policy kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InsurancePolicyKind {
    /// Directors & Officers.
    DirectorsOfficers,
    /// Cyber liability + data breach response.
    CyberLiability,
    /// Technology Errors & Omissions / Professional Indemnity.
    TechErrorsOmissions,
    /// Commercial General Liability.
    GeneralLiability,
    /// Employment Practices Liability.
    Epli,
    /// Crime / fidelity (employee theft, social-engineering fraud).
    Crime,
    /// Key person (life / disability of a founder).
    KeyPerson,
    /// Property.
    Property,
    /// Business interruption.
    BusinessInterruption,
    /// Auto.
    Auto,
    /// Health insurance group plan.
    GroupHealth,
    /// Workers' compensation / employers' liability.
    WorkersComp,
    /// Travel.
    Travel,
    /// Umbrella / excess.
    Umbrella,
    Other,
}

/// Policy lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InsurancePolicyStatus {
    Quoted,
    Bound,
    Active,
    Lapsed,
    Cancelled,
    NonRenewed,
}

/// Premium cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PremiumCadence {
    Monthly,
    Quarterly,
    SemiAnnual,
    Annual,
    PaidInFull,
}

/// Claim record (incident under the policy).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ClaimRecord {
    pub claim_number: String,
    pub date_of_loss: IsoDate,
    pub reported_on: IsoDate,
    pub description: String,
    pub claim_amount: f64,
    /// Whether the claim is settled / closed.
    pub settled: bool,
    /// Payout received (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payout: Option<f64>,
    /// PathRef to related security incident, litigation, or claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-incident", "litigation"])))]
    pub related_ref: Option<PathRef>,
}

/// Insurance policy record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InsurancePolicy {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Insured entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub insured: PathRef,
    pub kind: InsurancePolicyKind,
    pub status: InsurancePolicyStatus,
    pub carrier: String,
    /// Carrier jurisdiction (regulatory home).
    pub carrier_jurisdiction: IsoCountry,
    pub policy_number: String,
    /// Broker (PathRef into vendor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub broker: Option<PathRef>,
    pub currency: IsoCurrency,
    /// Total coverage limit / per-occurrence (depends on policy form).
    pub coverage_limit: f64,
    /// Aggregate cap (None ⇒ unlimited / not aggregated).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aggregate_limit: Option<f64>,
    pub deductible: f64,
    /// Self-insured retention (where applicable, e.g. D&O Side A).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_insured_retention: Option<f64>,
    pub premium_per_period: f64,
    pub premium_cadence: PremiumCadence,
    pub effective_from: IsoDate,
    pub expires_at: IsoDate,
    /// Renewal action owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub renewal_owner: Option<PathRef>,
    /// Coverage territory (e.g. "Worldwide except sanctioned countries").
    pub coverage_territory: String,
    /// Exclusions (free-form list).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusions: Vec<String>,
    /// Past claims under this policy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<ClaimRecord>,
    /// PathRef to the policy document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub policy_document: Option<PathRef>,
    pub confidentiality: Confidentiality,
}

impl InsurancePolicy {
    /// The current status must be active or bound and the day must fall
    /// within the recorded policy period, including both endpoints.
    pub fn is_in_force(&self, today: &IsoDate) -> bool {
        matches!(
            self.status,
            InsurancePolicyStatus::Active | InsurancePolicyStatus::Bound
        ) && crate::calendar::contains(&self.effective_from, Some(&self.expires_at), today)
    }

    /// Check the recorded expiry from today through 60 calendar days ahead,
    /// inclusive. This reminder alone cannot establish a renewal.
    pub fn renewal_within_60d(&self, today: &IsoDate) -> bool {
        crate::calendar::within_days(today, &self.expires_at, 60)
    }

    /// Total open claim exposure (sum of un-settled claim amounts).
    pub fn open_claim_exposure(&self) -> f64 {
        self.claims
            .iter()
            .filter(|c| !c.settled)
            .map(|c| c.claim_amount)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_policy() -> InsurancePolicy {
        InsurancePolicy {
            id: PathRef("legal/insurance/d-and-o-2026".into()),
            insured: PathRef("entity/sample-entity".into()),
            kind: InsurancePolicyKind::DirectorsOfficers,
            status: InsurancePolicyStatus::Active,
            carrier: "Example Insurer".into(),
            carrier_jurisdiction: IsoCountry("DE".into()),
            policy_number: "ALLDO-2026-00123".into(),
            broker: Some(PathRef("vendors/broker".into())),
            currency: IsoCurrency("EUR".into()),
            coverage_limit: 5_000_000.0,
            aggregate_limit: Some(10_000_000.0),
            deductible: 25_000.0,
            self_insured_retention: Some(50_000.0),
            premium_per_period: 38_000.0,
            premium_cadence: PremiumCadence::Annual,
            effective_from: IsoDate("2026-01-01".into()),
            expires_at: IsoDate("2026-12-31".into()),
            renewal_owner: Some(PathRef("people/team/general-counsel".into())),
            coverage_territory: "Worldwide excluding sanctioned territories".into(),
            exclusions: vec!["fraud".into(), "intentional acts".into()],
            claims: vec![],
            policy_document: Some(PathRef("legal/insurance/policies/d-and-o-2026.pdf".into())),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn is_in_force_within_window() {
        let p = sample_policy();
        assert!(p.is_in_force(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn is_in_force_false_when_lapsed() {
        let mut p = sample_policy();
        p.status = InsurancePolicyStatus::Lapsed;
        assert!(!p.is_in_force(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn renewal_within_60d_false_when_far() {
        let p = sample_policy();
        assert!(!p.renewal_within_60d(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn renewal_within_60d_true_when_near() {
        let p = sample_policy();
        assert!(p.renewal_within_60d(&IsoDate("2026-11-15".into())));
    }

    #[test]
    fn open_claim_exposure_zero_when_no_open_claims() {
        let p = sample_policy();
        assert_eq!(p.open_claim_exposure(), 0.0);
    }

    #[test]
    fn renewal_window_is_sixty_actual_days_and_excludes_expired_dates() {
        let mut p = sample_policy();
        p.effective_from = IsoDate("2023-12-01".into());
        p.expires_at = IsoDate("2024-03-01".into());
        assert!(!p.renewal_within_60d(&IsoDate("2023-12-31".into())));
        assert!(p.renewal_within_60d(&IsoDate("2024-01-01".into())));
        assert!(p.renewal_within_60d(&p.expires_at));
        assert!(p.is_in_force(&p.expires_at));
        assert!(!p.renewal_within_60d(&IsoDate("2024-03-02".into())));
        assert!(!p.is_in_force(&IsoDate("2024-02-30".into())));
        p.expires_at = IsoDate("2024-02-30".into());
        assert!(!p.is_in_force(&IsoDate("2024-02-29".into())));
        assert!(!p.renewal_within_60d(&IsoDate("2024-02-29".into())));
    }
}
