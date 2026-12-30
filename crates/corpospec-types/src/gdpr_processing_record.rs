//! GDPR Article 30 Records of Processing Activities (ROPA)
//!
//! Art. 30(1) mandates a written record of all processing activities
//! by data **controllers** with ≥250 FTE OR risky processing OR
//! special-category data OR criminal data. Art. 30(2) imposes the
//! same on data **processors**. Records must be made available to
//! the supervisory authority on request (Art. 30(4)).
//!
//! Required content (Art. 30(1) a-g):
//!  a. Controller name + contact (+ joint-controller, representative,
//!     DPO contacts).
//!  b. Processing purposes.
//!  c. Categories of data subjects + categories of personal data.
//!  d. Recipient categories + actual recipients (including 3rd-country
//!     recipients).
//!  e. International transfers (Art. 44–49 instruments).
//!  f. Retention periods.
//!  g. Security measures (Art. 32) — general description.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Role under GDPR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum GdprRole {
    Controller,
    JointController,
    Processor,
    SubProcessor,
    /// Independent third-party data recipient.
    ThirdPartyRecipient,
}

/// Lawful basis under Art. 6(1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LawfulBasis {
    /// Art. 6(1)(a) — consent.
    Consent,
    /// Art. 6(1)(b) — contract.
    Contract,
    /// Art. 6(1)(c) — legal obligation.
    LegalObligation,
    /// Art. 6(1)(d) — vital interests.
    VitalInterests,
    /// Art. 6(1)(e) — public task.
    PublicTask,
    /// Art. 6(1)(f) — legitimate interests (LIA required).
    LegitimateInterests,
}

/// Special-category basis under Art. 9(2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SpecialCategoryBasis {
    /// Art. 9(2)(a) — explicit consent.
    ExplicitConsent,
    /// Art. 9(2)(b) — employment, social security, social protection.
    EmploymentSocial,
    /// Art. 9(2)(c) — vital interests where data subject incapable of
    /// consent.
    VitalInterests,
    /// Art. 9(2)(d) — legitimate activities of a not-for-profit body.
    NonProfit,
    /// Art. 9(2)(e) — data made public by the data subject.
    DataMadePublic,
    /// Art. 9(2)(f) — legal claims / court proceedings.
    LegalClaims,
    /// Art. 9(2)(g) — substantial public interest.
    SubstantialPublicInterest,
    /// Art. 9(2)(h) — preventive / occupational medicine.
    HealthOccupational,
    /// Art. 9(2)(i) — public health.
    PublicHealth,
    /// Art. 9(2)(j) — archiving / scientific / historical research.
    ResearchArchiving,
    /// Not applicable — no special-category processing.
    NotApplicable,
}

/// International-transfer instrument (Art. 44–49).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TransferMechanism {
    /// Art. 45 adequacy decision.
    Adequacy,
    /// Art. 46(2)(c) Standard Contractual Clauses (EU Commission).
    Scc,
    /// Art. 46(2)(b) Binding Corporate Rules.
    Bcr,
    /// Art. 46(2)(a) approved code of conduct.
    CodeOfConduct,
    /// Art. 46(2)(e) approved certification mechanism.
    Certification,
    /// Art. 49 derogation (consent, contract, public interest, etc.).
    Derogation,
    /// EU/US Data Privacy Framework (Adequacy ruling 2023).
    DpFramework,
    /// No third-country transfer.
    NoneApplicable,
}

/// Recipient (internal or third-party).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Recipient {
    pub name: String,
    pub role: GdprRole,
    pub jurisdiction: IsoCountry,
    /// PathRef into the DPA (Art. 28 data-processing agreement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["dpa"])))]
    pub dpa_ref: Option<PathRef>,
    /// Transfer mechanism if third-country.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_mechanism: Option<TransferMechanism>,
}

/// Security measure (Art. 32) reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SecurityMeasure {
    /// e.g. "AES-256 at rest", "TLS 1.3 in transit", "RBAC", "MFA",
    /// "audit logging", "incident response".
    pub measure: String,
    /// PathRef to the control / policy / runbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-control", "policy", "runbook"])))]
    pub control_ref: Option<PathRef>,
}

/// One record of processing activity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GdprProcessingRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub role: GdprRole,
    /// Activity short name (e.g. "Payroll processing").
    pub activity_name: String,
    /// Processing purpose narrative.
    pub purpose: String,
    pub lawful_basis: LawfulBasis,
    /// Special-category basis if Art. 9 data is processed.
    pub special_category_basis: SpecialCategoryBasis,
    /// Categories of data subjects (e.g. ["employees", "candidates",
    /// "customers"]).
    pub data_subject_categories: Vec<String>,
    /// Categories of personal data (e.g. ["identity", "financial",
    /// "health"]).
    pub data_categories: Vec<String>,
    /// Recipients (Art. 30(1)(d)+(e)).
    pub recipients: Vec<Recipient>,
    /// Retention period narrative (e.g. "10 years after employment
    /// ends per HGB § 257").
    pub retention_policy: String,
    /// Security measures (Art. 30(1)(g) + Art. 32).
    pub security_measures: Vec<SecurityMeasure>,
    /// PathRef into the DPIA if Art. 35 triggered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-dpia"])))]
    pub dpia_ref: Option<PathRef>,
    /// PathRef into the controller's DPO contact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub dpo_contact: Option<PathRef>,
    /// PathRef into the controller's representative (Art. 27) when
    /// outside EU.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub eu_representative: Option<PathRef>,
    pub created_at: IsoDate,
    pub last_reviewed: IsoDate,
    pub next_review_due: IsoDate,
    pub confidentiality: Confidentiality,
}

/// ISO 3166-1 alpha-2 codes for the EU/EEA. Used by
/// `GdprProcessingRecord` to identify third-country transfers per
/// GDPR Chapter V.
const EU_EEA: &[&str] = &[
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK", "IS", "LI", "NO",
];

impl GdprProcessingRecord {
    /// Whether the record involves a third-country transfer (any
    /// recipient outside EU/EEA).
    pub fn has_third_country_transfer(&self) -> bool {
        self.recipients
            .iter()
            .any(|r| !EU_EEA.contains(&r.jurisdiction.0.as_str()))
    }

    /// Whether all third-country transfers have a documented
    /// mechanism.
    pub fn third_country_transfers_covered(&self) -> bool {
        self.recipients
            .iter()
            .filter(|r| !EU_EEA.contains(&r.jurisdiction.0.as_str()))
            .all(|r| {
                matches!(
                    r.transfer_mechanism,
                    Some(TransferMechanism::Adequacy)
                        | Some(TransferMechanism::Scc)
                        | Some(TransferMechanism::Bcr)
                        | Some(TransferMechanism::CodeOfConduct)
                        | Some(TransferMechanism::Certification)
                        | Some(TransferMechanism::DpFramework)
                        | Some(TransferMechanism::Derogation)
                )
            })
    }

    /// Whether the review cadence is respected (next_review_due ≥
    /// today).
    pub fn review_current(&self, today: &IsoDate) -> bool {
        today.0.as_str() <= self.next_review_due.0.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> GdprProcessingRecord {
        GdprProcessingRecord {
            id: PathRef("legal/gdpr/ropa/payroll".into()),
            entity: PathRef("entity/sample-entity".into()),
            role: GdprRole::Controller,
            activity_name: "Payroll processing".into(),
            purpose: "Calculate net pay, withhold taxes/social charges, issue payslips".into(),
            lawful_basis: LawfulBasis::Contract,
            special_category_basis: SpecialCategoryBasis::EmploymentSocial,
            data_subject_categories: vec!["employees".into(), "contractors".into()],
            data_categories: vec![
                "identity".into(),
                "financial".into(),
                "tax".into(),
                "social_security".into(),
            ],
            recipients: vec![
                Recipient {
                    name: "Example Payroll Services".into(),
                    role: GdprRole::Processor,
                    jurisdiction: IsoCountry("DE".into()),
                    dpa_ref: Some(PathRef("legal/contracts/payroll-dpa-2026".into())),
                    transfer_mechanism: Some(TransferMechanism::NoneApplicable),
                },
                Recipient {
                    name: "Local tax authority".into(),
                    role: GdprRole::ThirdPartyRecipient,
                    jurisdiction: IsoCountry("DE".into()),
                    dpa_ref: None,
                    transfer_mechanism: Some(TransferMechanism::NoneApplicable),
                },
            ],
            retention_policy: "10 years after end of fiscal year per HGB § 257 / AO § 147".into(),
            security_measures: vec![
                SecurityMeasure {
                    measure: "AES-256 at rest".into(),
                    control_ref: None,
                },
                SecurityMeasure {
                    measure: "RBAC + MFA on payroll system".into(),
                    control_ref: None,
                },
            ],
            dpia_ref: None,
            dpo_contact: Some(PathRef("people/team/dpo".into())),
            eu_representative: None,
            created_at: IsoDate("2026-01-01".into()),
            last_reviewed: IsoDate("2026-04-01".into()),
            next_review_due: IsoDate("2027-04-01".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn detects_no_third_country_transfer() {
        let r = sample_record();
        assert!(!r.has_third_country_transfer());
    }

    #[test]
    fn detects_third_country_transfer() {
        let mut r = sample_record();
        r.recipients.push(Recipient {
            name: "Example Model Provider".into(),
            role: GdprRole::Processor,
            jurisdiction: IsoCountry("US".into()),
            dpa_ref: Some(PathRef("legal/contracts/provider-a-dpa-2026".into())),
            transfer_mechanism: Some(TransferMechanism::DpFramework),
        });
        assert!(r.has_third_country_transfer());
        assert!(r.third_country_transfers_covered());
    }

    #[test]
    fn third_country_transfer_uncovered_fails() {
        let mut r = sample_record();
        r.recipients.push(Recipient {
            name: "Rogue Vendor".into(),
            role: GdprRole::Processor,
            jurisdiction: IsoCountry("US".into()),
            dpa_ref: None,
            transfer_mechanism: None,
        });
        assert!(!r.third_country_transfers_covered());
    }

    #[test]
    fn review_current_true_before_due() {
        let r = sample_record();
        assert!(r.review_current(&IsoDate("2026-12-01".into())));
    }

    #[test]
    fn review_current_false_after_due() {
        let r = sample_record();
        assert!(!r.review_current(&IsoDate("2027-05-01".into())));
    }
}
