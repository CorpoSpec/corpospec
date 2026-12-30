//! Sub-processor registry — GDPR Art. 28(2) + (4).
//!
//! Art. 28(2): "The processor shall not engage another processor
//! without prior **specific** or **general** written authorisation of
//! the controller." Where general authorisation applies, the
//! processor must inform the controller of any intended changes,
//! granting an objection right.
//!
//! Art. 28(4): "Where a processor engages another processor … the
//! same data-protection obligations as set out in the contract … shall
//! be imposed on that other processor by way of a contract …" — i.e.
//! flow-down DPA.
//!
//! This pillar is a *centralised* sub-processor catalogue distinct
//! from the embedded subprocessor lists inside individual DPAs.
//! Publishing the catalogue satisfies the customer-facing
//! transparency expectation for B2B SaaS.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Authorisation regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AuthorisationRegime {
    /// Specific per sub-processor.
    Specific,
    /// General with right of objection.
    GeneralWithObjection,
}

/// Sub-processor onboarding lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubprocessorStatus {
    /// Awaiting authorisation / objection-period running.
    Pending,
    Active,
    /// Controller objected — engagement halted.
    Objected,
    Suspended,
    /// Engagement ended.
    Decommissioned,
}

/// Transfer mechanism (when sub-processor is in a third country).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubprocessorTransferMechanism {
    Adequacy,
    Scc,
    Bcr,
    DpFramework,
    Derogation,
    NoneApplicable,
}

/// Sub-processor entry (one record per (parent processor, sub-
/// processor) pair).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SubprocessorEntry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the parent DPA / processor we engage.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["dpa"])))]
    pub parent_dpa: PathRef,
    /// PathRef to the parent processor vendor record.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub parent_processor: PathRef,
    /// Sub-processor display name.
    pub name: String,
    pub jurisdiction: IsoCountry,
    /// Purpose for engagement.
    pub purpose: String,
    /// Categories of personal data sub-processed.
    pub data_categories: Vec<String>,
    /// Categories of data subjects affected.
    pub subject_categories: Vec<String>,
    /// PathRef to flow-down DPA (Art. 28(4)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["dpa"])))]
    pub flow_down_dpa_ref: Option<PathRef>,
    pub authorisation_regime: AuthorisationRegime,
    /// Authorisation date.
    pub authorised_on: IsoDate,
    /// Objection-period end date (typically authorised_on + 30 days
    /// under general regime).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objection_period_end: Option<IsoDate>,
    /// Whether the controller has objected.
    pub controller_objected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objected_on: Option<IsoDate>,
    /// Transfer mechanism (if applicable).
    pub transfer_mechanism: SubprocessorTransferMechanism,
    pub status: SubprocessorStatus,
    /// When the entry was decommissioned (if applicable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decommissioned_on: Option<IsoDate>,
    /// PathRef to a public catalogue page (for B2B transparency).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub public_listing_ref: Option<PathRef>,
    pub confidentiality: Confidentiality,
}

impl SubprocessorEntry {
    /// Whether the engagement is currently in force.
    pub fn is_active(&self) -> bool {
        matches!(self.status, SubprocessorStatus::Active)
    }

    /// Whether the objection period (for general authorisation
    /// regimes) has lapsed.
    pub fn objection_period_lapsed(&self, today: &IsoDate) -> bool {
        match &self.objection_period_end {
            Some(end) => today.0.as_str() > end.0.as_str(),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> SubprocessorEntry {
        SubprocessorEntry {
            id: PathRef("legal/subprocessors/provider-a-cloud".into()),
            parent_dpa: PathRef("legal/contracts/dpas/provider-a-2026".into()),
            parent_processor: PathRef("vendors/provider-a".into()),
            name: "Example Hosting".into(),
            jurisdiction: IsoCountry("US".into()),
            purpose: "Storage and compute infrastructure for the hosted service".into(),
            data_categories: vec!["identity".into(), "content".into()],
            subject_categories: vec!["employees".into(), "customers_of_tenants".into()],
            flow_down_dpa_ref: Some(PathRef(
                "legal/contracts/dpas/cloud-provider-a-flowdown".into(),
            )),
            authorisation_regime: AuthorisationRegime::GeneralWithObjection,
            authorised_on: IsoDate("2026-01-10".into()),
            objection_period_end: Some(IsoDate("2026-02-09".into())),
            controller_objected: false,
            objected_on: None,
            transfer_mechanism: SubprocessorTransferMechanism::DpFramework,
            status: SubprocessorStatus::Active,
            decommissioned_on: None,
            public_listing_ref: Some(PathRef("public/legal/subprocessors-list-2026".into())),
            confidentiality: Confidentiality::Public,
        }
    }

    #[test]
    fn is_active_when_active() {
        let e = sample_entry();
        assert!(e.is_active());
    }

    #[test]
    fn objection_period_lapsed_after_window() {
        let e = sample_entry();
        assert!(e.objection_period_lapsed(&IsoDate("2026-03-01".into())));
    }

    #[test]
    fn objection_period_not_lapsed_during_window() {
        let e = sample_entry();
        assert!(!e.objection_period_lapsed(&IsoDate("2026-01-20".into())));
    }
}
