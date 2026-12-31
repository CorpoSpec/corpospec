//! Sales lead
//!
//! Top-of-funnel record before an opportunity is created. A lead may
//! disqualify before becoming an opportunity, or convert into one.
//! Aligned with Forrester / SiriusDecisions demand-waterfall stages
//! (Inquiry → Engaged → MQL → SAL → SQL → Opp). GDPR Art. 6(1)(f)
//! legitimate-interest assessment (LIA) required for outreach when
//! consent (Art. 6(1)(a)) is not yet given.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Lead source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeadSource {
    Inbound,
    OutboundCold,
    Event,
    Webinar,
    Referral,
    Partner,
    /// Imported list (purchased / co-marketing).
    ImportedList,
    /// Existing customer expansion.
    ExistingCustomer,
    /// Public sign-up, such as a free account.
    SelfServiceSignUp,
    Other,
}

/// Lifecycle stage (Forrester demand-waterfall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeadStage {
    /// Raw inquiry, not contacted.
    Inquiry,
    /// First contact attempt made.
    Contacted,
    /// Two-way engagement (reply received).
    Engaged,
    /// Marketing-Qualified Lead.
    MarketingQualified,
    /// Sales-Accepted Lead.
    SalesAccepted,
    /// Sales-Qualified Lead.
    SalesQualified,
    /// Disqualified (firmly).
    Disqualified,
    /// Converted into an opportunity.
    Converted,
}

/// Qualification framework.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum QualificationFramework {
    /// Budget / Authority / Need / Timeline.
    Bant,
    /// Champion / Authority / Money / Prioritisation.
    Champ,
    /// Goals / Plans / Challenges / Timeline / Budget / Authority /
    /// Negative consequences / Positive implications.
    GpcttbanaPi,
    /// Metrics / Economic-buyer / Decision-criteria / Decision-
    /// process / Identify-pain / Champion / Competition.
    Meddpicc,
    /// SPIN selling (Situation / Problem / Implication / Need-payoff).
    Spin,
    Custom,
}

/// Disqualification reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DisqualificationReason {
    /// Not the buyer / wrong persona.
    NotIcp,
    NoBudget,
    NoNeed,
    NoTimeline,
    /// Competitor already chosen.
    LostToCompetitor,
    /// Bad data / junk lead.
    JunkData,
    /// Opted out.
    OptedOut,
    Other,
}

/// Lead record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Lead {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Pseudonymised contact handle (hash of email / phone).
    pub contact_pseudonym: String,
    /// Company name (free-form until linked to a Customer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_name: Option<String>,
    /// Job title (when known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_title: Option<String>,
    pub source: LeadSource,
    /// Campaign that generated the lead (PathRef into campaign.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["campaign"])))]
    pub source_campaign: Option<PathRef>,
    pub stage: LeadStage,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner_sdr: PathRef,
    pub created_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_contacted_at: Option<IsoDate>,
    /// Qualification framework + score (0-100).
    pub qualification_framework: QualificationFramework,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualification_score: Option<f64>,
    /// Lawful basis for processing (Art. 6 GDPR — required for any
    /// EU subject).
    pub lawful_basis: String,
    /// PathRef to consent record (if Art. 6(1)(a) is the basis).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["consent-record"])))]
    pub consent_ref: Option<PathRef>,
    /// PathRef to LIA artefact (if Art. 6(1)(f) is the basis).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub lia_ref: Option<PathRef>,
    /// Set when stage == Converted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["opportunity"])))]
    pub converted_opportunity: Option<PathRef>,
    /// Set when stage == Disqualified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disqualification_reason: Option<DisqualificationReason>,
    pub pii_class: PiiClass,
}

impl Lead {
    /// Whether the lead is still in the funnel (non-terminal).
    pub fn in_funnel(&self) -> bool {
        !matches!(self.stage, LeadStage::Disqualified | LeadStage::Converted)
    }

    /// Whether the lead has crossed the SQL bar.
    pub fn is_sales_ready(&self) -> bool {
        self.stage >= LeadStage::SalesQualified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lead() -> Lead {
        Lead {
            id: PathRef("market/leads/2026-05-eu-sample-cto".into()),
            entity: PathRef("entity/sample-entity".into()),
            contact_pseudonym: "sha256:cto-sample-hash".into(),
            company_name: Some("Sample GmbH".into()),
            job_title: Some("CTO".into()),
            source: LeadSource::Inbound,
            source_campaign: Some(PathRef("market/campaigns/2026-q2-new-release".into())),
            stage: LeadStage::MarketingQualified,
            owner_sdr: PathRef("people/team/sdr".into()),
            created_at: IsoDate("2026-05-05".into()),
            last_contacted_at: Some(IsoDate("2026-05-08".into())),
            qualification_framework: QualificationFramework::Bant,
            qualification_score: Some(72.0),
            lawful_basis:
                "Art. 6(1)(b) — pre-contract enquiry; subject reached out via website form.".into(),
            consent_ref: None,
            lia_ref: None,
            converted_opportunity: None,
            disqualification_reason: None,
            pii_class: PiiClass::Personal,
        }
    }

    #[test]
    fn stage_orderable() {
        assert!(LeadStage::SalesQualified > LeadStage::MarketingQualified);
        assert!(LeadStage::Converted > LeadStage::SalesQualified);
    }

    #[test]
    fn in_funnel_true_for_mql() {
        let l = sample_lead();
        assert!(l.in_funnel());
    }

    #[test]
    fn in_funnel_false_when_converted() {
        let mut l = sample_lead();
        l.stage = LeadStage::Converted;
        assert!(!l.in_funnel());
    }

    #[test]
    fn is_sales_ready_false_before_sql() {
        let l = sample_lead();
        assert!(!l.is_sales_ready());
    }

    #[test]
    fn is_sales_ready_true_at_sql() {
        let mut l = sample_lead();
        l.stage = LeadStage::SalesQualified;
        assert!(l.is_sales_ready());
    }
}
