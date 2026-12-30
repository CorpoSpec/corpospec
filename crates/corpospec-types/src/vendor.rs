//! Vendor master record
//!
//! Captures every third-party supplier, processor, or strategic
//! partner. Maps to the GDPR Art. 28 processor relationship via
//! `gdpr_role`. Maps to the Art. 30 ROPA via `processing_record_refs`.
//! Spend data feeds the BEPS Action 13 country-by-country report and
//! the EU LkSG / CSDDD supply-chain due-diligence assessment.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Vendor category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VendorCategory {
    /// SaaS / cloud / IT.
    Technology,
    /// External legal counsel.
    Legal,
    /// Accountants / tax advisors.
    Financial,
    /// Recruitment / staffing.
    Recruiting,
    /// Marketing / agencies.
    Marketing,
    /// Office / facilities.
    Facilities,
    /// Logistics / shipping.
    Logistics,
    /// Insurance.
    Insurance,
    /// Banking / payments.
    Banking,
    /// AI / ML model vendor.
    AiModel,
    /// Independent contractor / freelancer.
    Contractor,
    /// Goods supplier.
    Materials,
    /// Government / authority (statutory).
    Government,
    Other,
}

/// Relationship category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VendorRelationship {
    /// Buys from us only.
    CustomerOnly,
    /// Sells to us only.
    VendorOnly,
    /// Both.
    Mutual,
    /// Strategic partnership (co-marketing, integration, etc.).
    StrategicPartner,
    /// Investor / financier.
    Investor,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VendorStatus {
    Onboarding,
    Active,
    Probation,
    Suspended,
    Terminated,
    /// Banned (do not engage).
    Blacklisted,
}

/// Primary contact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VendorContact {
    pub name: String,
    pub role: String,
    /// Pseudonymised email reference (hash) — actual address held in a
    /// separate PII-class document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email_pseudonym: Option<String>,
}

/// Vendor master record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Vendor {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub legal_name: String,
    pub display_name: String,
    pub jurisdiction: IsoCountry,
    pub category: VendorCategory,
    pub relationship: VendorRelationship,
    pub status: VendorStatus,
    /// Tax identification number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_id: Option<String>,
    /// LEI per ISO 17442.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lei: Option<Lei>,
    /// Wikidata QID for public identification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wikidata_qid: Option<WikidataQid>,
    /// Parent vendor (LEI Level-2 relationship).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub parent_vendor: Option<PathRef>,
    /// Registered address.
    pub registered_address: PostalAddress,
    /// Primary contact (often KAM / partner-success manager).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_contact: Option<VendorContact>,
    /// PathRef to active master service / framework agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub master_agreement: Option<PathRef>,
    /// PathRef to active DPA (Art. 28).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["dpa"])))]
    pub dpa_ref: Option<PathRef>,
    /// GDPR role assigned to this vendor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gdpr_role: Option<String>,
    /// Processing records this vendor participates in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-processing-record"])))]
    pub processing_record_refs: Vec<PathRef>,
    /// Last risk-assessment record (vendor_risk_assessment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor-risk-assessment"])))]
    pub last_risk_assessment: Option<PathRef>,
    /// Annual spend currency + amount (latest closed FY).
    pub spend_currency: IsoCurrency,
    pub spend_per_year: f64,
    /// PathRef to the internal owner (sponsor / KAM).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub internal_owner: PathRef,
    pub onboarded_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminated_at: Option<IsoDate>,
}

impl Vendor {
    /// Whether this vendor is currently engaged.
    pub fn is_active(&self) -> bool {
        matches!(self.status, VendorStatus::Active | VendorStatus::Probation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vendor() -> Vendor {
        Vendor {
            id: PathRef("vendors/provider-a".into()),
            legal_name: "Example Services, Inc.".into(),
            display_name: "Example Services".into(),
            jurisdiction: IsoCountry("US".into()),
            category: VendorCategory::AiModel,
            relationship: VendorRelationship::VendorOnly,
            status: VendorStatus::Active,
            tax_id: None,
            lei: None,
            wikidata_qid: None,
            parent_vendor: None,
            registered_address: PostalAddress {
                street: Some("1 Example Street".into()),
                postal_code: Some("94104".into()),
                city: Some("San Francisco".into()),
                state: Some("CA".into()),
                country: IsoCountry("US".into()),
            },
            primary_contact: None,
            master_agreement: Some(PathRef("legal/contracts/provider-a-msa-2026".into())),
            dpa_ref: Some(PathRef("legal/contracts/dpas/provider-a-2026".into())),
            gdpr_role: Some("processor".into()),
            processing_record_refs: vec![PathRef("legal/gdpr/ropa/llm-inference".into())],
            last_risk_assessment: Some(PathRef("vendors/risk_assessments/provider-a-2026".into())),
            spend_currency: IsoCurrency("USD".into()),
            spend_per_year: 84_000.0,
            internal_owner: PathRef("people/team/cto".into()),
            onboarded_at: IsoDate("2026-01-01".into()),
            terminated_at: None,
        }
    }

    #[test]
    fn is_active_true_when_active() {
        let v = sample_vendor();
        assert!(v.is_active());
    }

    #[test]
    fn is_active_false_when_terminated() {
        let mut v = sample_vendor();
        v.status = VendorStatus::Terminated;
        assert!(!v.is_active());
    }
}
