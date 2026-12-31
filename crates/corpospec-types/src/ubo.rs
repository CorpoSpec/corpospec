//! Beneficial ownership disclosures and filing receipts by regime.
//!
//! The record supplies the declared ownership interest and chain. The
//! caller determines which filing intervals apply. A filing date cannot
//! establish the accuracy or completeness of a disclosure.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Why a natural person crossed the disclosure threshold for the subject
/// entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UboBasis {
    /// Equity holding crosses threshold (typically ≥25%).
    Equity,
    /// Voting rights cross threshold.
    Voting,
    /// Profit interest crosses threshold.
    Profit,
    /// "Substantial control" or "control by other means" — US CTA + UK PSC
    /// catch-all when the equity/voting tests do not apply.
    Control,
    /// Senior managing official fallback (GwG §3(2) fiktiver wirtschaftlich
    /// Berechtigter; UK PSC condition 5).
    SeniorManagingOfficial,
    /// Beneficial owner identified through a nominee chain
    /// (OwnershipInterest.nominee_arrangement chain).
    NomineeLink,
}

/// Per-regime applicability of a beneficial-owner disclosure. One record
/// can cover multiple regimes simultaneously.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UboRegime {
    /// DE Transparenzregister per GwG §§19-24.
    DeTransparenzregister,
    /// EU 5AMLD (Directive 2018/843) generic / national-supplement
    /// registers.
    Eu5amld,
    /// UK Persons with Significant Control register (Companies Act 2006
    /// Part 21A).
    UkPsc,
    /// US Corporate Transparency Act / FinCEN Beneficial Ownership
    /// Information Rule (31 CFR 1010.380).
    UsCta,
    /// France Registre des bénéficiaires effectifs.
    FrBrbe,
    /// Luxembourg Registre des bénéficiaires effectifs.
    LuRbe,
    /// Netherlands UBO-register.
    NlUbo,
    /// Spain Registro de Titulares Reales.
    EsRmbe,
    /// Austria Wirtschaftliche Eigentümer Registergesetz.
    AtWireg,
}

/// Per-regime filing receipt evidencing the UBO disclosure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RegistryFiling {
    pub registry: UboRegime,
    pub reference_number: String,
    pub last_filed: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_review: Option<IsoDate>,
    /// PathRef into a document record (typically encrypted PDF) for the
    /// filing confirmation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

/// Optional disclosure recipient record — banks, auditors, fund
/// administrators that have received the UBO disclosure under their KYC
/// / MLD obligations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DisclosureRecipient {
    /// PathRef into `legal/parties/<slug>` or similar.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub party: PathRef,
    pub disclosed_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// Trust-specific role on a UBO record. Used when the subject entity is a
/// trust (BDR 0064 OpenQuestion 3); captured as a sub-role on
/// `BeneficialOwner.trust_role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TrustRole {
    Settlor,
    Trustee,
    Protector,
    Beneficiary,
    NamedClassOfBeneficiaries,
}

/// Beneficial-owner record per BDR 0064 §2.
///
/// Distinct from `Stakeholder` (the cap-table economic position) and from
/// `Person` (the natural-person record). One `BeneficialOwner` record
/// per `(entity, person)` pair can cover multiple regimes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BeneficialOwner {
    /// PathRef identifier, conventionally
    /// `entity/ubo/<entity-slug>-<person-slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The entity being disclosed (the "subject company").
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// The natural-person beneficial owner. PathRef into `people/**`.
    /// The fiktiver wirtschaftlich Berechtigter (Geschäftsführer fallback
    /// when the chain breaks) is also a Person PathRef.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    /// Why this person crossed the threshold.
    pub threshold_basis: UboBasis,
    /// Aggregated percentage that triggered disclosure. Multiply along the
    /// chain for indirect ownership (a natural person holding 100% of a
    /// HoldCo which holds 100% of an OpCo = 100% effective). Empty when the
    /// holding is direct.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub effective_percentage: f64,
    /// Ordered list of intermediate `OwnershipInterest` edges from `person`
    /// to `entity`. Empty when direct.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub chain: Vec<PathRef>,
    /// Disclosure regimes this record satisfies. A single record can
    /// cover multiple regimes if the underlying facts apply.
    pub regime: Vec<UboRegime>,
    /// Per-regime filing receipts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registry_filings: Vec<RegistryFiling>,
    /// Politically Exposed Person flag per FATF Recommendations 12 / 22.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pep_status: Option<bool>,
    /// High-risk jurisdictions may demand source-of-funds for AML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_of_funds: Option<String>,
    /// Counterparties to whom the UBO disclosure has been provided under
    /// their KYC/MLD obligations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disclosed_to: Vec<DisclosureRecipient>,
    /// Date of last GwG §10/§11 KYC review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_review_date: Option<IsoDate>,
    /// Trust sub-role when the subject entity is a trust.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust_role: Option<TrustRole>,
    /// Sensitivity classification of this record. UBO records are
    /// special-category by default; carries personal data with regulatory
    /// retention.
    pub pii_class: PiiClass,
    /// Confidentiality rendering rule.
    pub confidentiality: Confidentiality,
    /// Default retention is 5 years post-relationship-end per GwG §10.
    pub retention_until: IsoDate,
    /// Status of this disclosure.
    pub status: UboStatus,
    /// Free-form context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Lifecycle status of a BeneficialOwner record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UboStatus {
    Draft,
    Active,
    Superseded,
    /// The underlying ownership chain no longer crosses the threshold;
    /// record retained for audit but no longer driving registry filings.
    NoLongerApplicable,
}

impl BeneficialOwner {
    /// Flag a missing or stale receipt in the selected regime. A filing
    /// counts from its recorded day through `sla_days` later, inclusive.
    /// Future or malformed filings cannot satisfy the window. An invalid
    /// cutoff or negative interval also requires review. The caller chooses
    /// the applicable regimes and intervals.
    pub fn is_overdue_for(&self, regime: UboRegime, today: &IsoDate, sla_days: i64) -> bool {
        !self.registry_filings.iter().any(|filing| {
            filing.registry == regime
                && crate::calendar::within_days(&filing.last_filed, today, sla_days)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_visible_filing_for_the_requested_regime_satisfies_the_interval() {
        let home = UboRegime::UkPsc;
        let other = UboRegime::FrBrbe;
        let filing = |registry, day: &str| RegistryFiling {
            registry,
            reference_number: "example".into(),
            last_filed: IsoDate(day.into()),
            next_review: None,
            document: None,
        };
        let mut owner = BeneficialOwner {
            id: PathRef("entity/ubo/example".into()),
            entity: PathRef("entity/example".into()),
            person: PathRef("people/team/example".into()),
            threshold_basis: UboBasis::Equity,
            effective_percentage: 50.0,
            chain: vec![],
            regime: vec![home, other],
            registry_filings: vec![
                filing(home, "2024-02-29"),
                filing(home, "2024-04-01"),
                filing(other, "2024-03-31"),
                filing(home, "2024-02-30"),
            ],
            pep_status: None,
            source_of_funds: None,
            disclosed_to: vec![],
            legal_review_date: None,
            trust_role: None,
            pii_class: PiiClass::Personal,
            confidentiality: Confidentiality::Restricted,
            retention_until: IsoDate("2030-01-01".into()),
            status: UboStatus::Active,
            note: None,
        };
        let today = IsoDate("2024-03-31".into());
        assert!(owner.is_overdue_for(home, &today, 30));
        assert!(!owner.is_overdue_for(home, &today, 31));
        assert!(!owner.is_overdue_for(other, &today, 0));
        assert!(owner.is_overdue_for(other, &today, -1));
        assert!(owner.is_overdue_for(other, &IsoDate("2024-03-32".into()), 30));
        assert!(!owner.is_overdue_for(home, &IsoDate("2024-04-01".into()), 0));
        owner.registry_filings.clear();
        assert!(owner.is_overdue_for(home, &today, i64::MAX));
    }
}
