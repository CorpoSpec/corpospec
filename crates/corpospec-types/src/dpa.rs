//! Data-Processing Agreement registry — encoding
//! GDPR Art. 28 controller-processor contractual requirements.
//!
//! Art. 28(3) specifies the eight clauses a DPA MUST include:
//!  a. Subject matter and duration.
//!  b. Nature and purpose of processing.
//!  c. Type of personal data.
//!  d. Categories of data subjects.
//!  e. Obligations and rights of the controller.
//!  f. Processor obligations (eight sub-bullets).
//! Sub-processors require prior written authorisation (Art. 28(2));
//! Art. 28(4) extends the same obligations to sub-processors via flow-down.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Sub-processor authorisation regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubprocessorAuthorisation {
    /// Specific authorisation per sub-processor (Art. 28(2) opt-in).
    Specific,
    /// General authorisation with right of objection (Art. 28(2)
    /// flow).
    GeneralWithObjection,
    /// No sub-processors authorised.
    None,
}

/// DPA lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DpaRecordStatus {
    Draft,
    InReview,
    Signed,
    Active,
    Terminated,
    Superseded,
}

/// One contracted sub-processor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Subprocessor {
    pub name: String,
    pub jurisdiction: IsoCountry,
    /// Purpose for engagement.
    pub purpose: String,
    /// PathRef into the flow-down DPA.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["dpa"])))]
    pub flow_down_dpa_ref: Option<PathRef>,
    pub onboarded_at: IsoDate,
}

/// DPA record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataProcessingAgreement {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to controller entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub controller: PathRef,
    /// Processor that delegates this work to a downstream supplier. Omit on
    /// a direct agreement. The controller remains the originating entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub delegating_processor: Option<PathRef>,
    /// Name of processor (counterparty).
    pub processor_name: String,
    pub processor_jurisdiction: IsoCountry,
    /// Art. 28(3)(a) subject matter.
    pub subject_matter: String,
    /// Art. 28(3)(a) duration (free-form, e.g. "during master services
    /// agreement term + 30 days").
    pub duration: String,
    /// Art. 28(3)(b) nature and purpose.
    pub nature_and_purpose: String,
    /// Art. 28(3)(c) types of personal data.
    pub data_categories: Vec<String>,
    /// Art. 28(3)(d) categories of data subjects.
    pub subject_categories: Vec<String>,
    /// Whether the eight Art. 28(3) processor obligations are
    /// contractually present (boolean flag; the artefact is the
    /// authoritative source).
    pub art28_obligations_present: bool,
    /// Sub-processor authorisation regime (Art. 28(2)).
    pub subprocessor_authorisation: SubprocessorAuthorisation,
    pub subprocessors: Vec<Subprocessor>,
    /// Audit rights regime (e.g. "30-day notice; financial audit
    /// independent third party").
    pub audit_rights: String,
    /// International transfer instrument (None when not applicable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_mechanism: Option<String>,
    /// PathRef to the signed DPA PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub signed_document: Option<PathRef>,
    /// Date the DPA was signed.
    pub signed_on: IsoDate,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    pub status: DpaRecordStatus,
    /// Reference to the underlying processing record (Art. 30 ROPA).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-processing-record"])))]
    pub processing_record_ref: Option<PathRef>,
    /// Retention: 10 years (HGB §257) + 3 years from termination
    /// (BGB §195).
    pub retention_until: IsoDate,
    pub confidentiality: Confidentiality,
}

impl DataProcessingAgreement {
    /// Whether the DPA is currently in force.
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            DpaRecordStatus::Active | DpaRecordStatus::Signed
        )
    }

    /// Checks for distinct flow-down references. Resolving each agreement
    /// and matching the parties is a repository validation step.
    pub fn subprocessors_covered(&self) -> bool {
        let mut agreements = std::collections::HashSet::new();
        (self.subprocessors.is_empty()
            || self.subprocessor_authorisation != SubprocessorAuthorisation::None)
            && self.subprocessors.iter().all(|s| {
                s.flow_down_dpa_ref.as_ref().is_some_and(|r| {
                    !r.0.trim().is_empty() && *r != self.id && agreements.insert(&r.0)
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dpa() -> DataProcessingAgreement {
        DataProcessingAgreement {
            id: PathRef("legal/contracts/dpas/provider-a-2026".into()),
            controller: PathRef("entity/sample-entity".into()),
            delegating_processor: None,
            processor_name: "Example Services, Inc.".into(),
            processor_jurisdiction: IsoCountry("US".into()),
            subject_matter: "LLM inference for Editor product".into(),
            duration: "Master services agreement term + 30 days".into(),
            nature_and_purpose: "Inference of natural language prompts; usage and abuse logging.".into(),
            data_categories: vec!["identity".into(), "content".into()],
            subject_categories: vec!["employees".into(), "customers_of_tenants".into()],
            art28_obligations_present: true,
            subprocessor_authorisation: SubprocessorAuthorisation::GeneralWithObjection,
            subprocessors: vec![
                Subprocessor {
                    name: "Example Hosting".into(),
                    jurisdiction: IsoCountry("US".into()),
                    purpose: "Compute + storage infrastructure".into(),
                    flow_down_dpa_ref: Some(PathRef("legal/contracts/dpas/cloud-2026".into())),
                    onboarded_at: IsoDate("2026-01-01".into()),
                },
            ],
            audit_rights: "30-day written notice; independent third-party financial audit per SOC 2 Type II report; on-site audit at processor expense once per 12-month period.".into(),
            transfer_mechanism: Some("EU-US Data Privacy Framework".into()),
            signed_document: Some(PathRef("legal/contracts/signed/provider-a-dpa-2026.pdf".into())),
            signed_on: IsoDate("2026-01-10".into()),
            effective_from: IsoDate("2026-01-10".into()),
            effective_to: None,
            status: DpaRecordStatus::Active,
            processing_record_ref: Some(PathRef("legal/gdpr/ropa/llm-inference".into())),
            retention_until: IsoDate("2036-01-10".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn is_active_when_active() {
        let d = sample_dpa();
        assert!(d.is_active());
    }

    #[test]
    fn subprocessors_covered_true() {
        let d = sample_dpa();
        assert!(d.subprocessors_covered());
    }

    #[test]
    fn subprocessors_uncovered_when_missing_flowdown() {
        let mut d = sample_dpa();
        d.subprocessors[0].flow_down_dpa_ref = None;
        assert!(!d.subprocessors_covered());
    }

    #[test]
    fn delegating_agreement_cannot_supply_its_own_flow_down() {
        let mut d = sample_dpa();
        d.subprocessors.push(d.subprocessors[0].clone());
        assert!(!d.subprocessors_covered());
        d.subprocessors.pop();
        d.subprocessors[0].flow_down_dpa_ref = Some(d.id.clone());
        assert!(!d.subprocessors_covered());
    }
}
