//! General stakeholder catalogue
//!
//! Broader than `shareholder.rs` (equity-holders only). Covers
//! advisors, community contributors, observers, mentors, regulators,
//! local-authority contacts, journalists, analysts, customers
//! holding governance influence (Strategic tier). AA1000 Stakeholder
//! Engagement Standard informs the engagement-level field.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Stakeholder kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StakeholderKind {
    /// Formal advisor (with or without equity).
    Advisor,
    /// Board observer (non-voting).
    BoardObserver,
    /// Mentor / coach (informal advisory).
    Mentor,
    /// Community contributor (open-source, customer council).
    CommunityContributor,
    /// Subject-matter expert (paid or unpaid).
    SubjectMatterExpert,
    /// Industry analyst (Forrester, Gartner, etc.).
    Analyst,
    /// Journalist / press contact.
    Journalist,
    /// Regulator / supervisory authority point-of-contact.
    Regulator,
    /// Local-authority / municipality liaison.
    LocalAuthority,
    /// Trade-association contact.
    TradeAssociation,
    /// Standards-body collaborator.
    StandardsBody,
    /// Academic / research partner.
    Academic,
    /// Strategic customer with governance role (e.g. design partner).
    StrategicCustomer,
    /// Lead-investor non-voting touch-point.
    InvestorContact,
    /// Other.
    Other,
}

/// Engagement level (AA1000 stages).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EngagementLevel {
    /// Inform — one-way communication.
    Inform,
    /// Consult — gather input.
    Consult,
    /// Involve — work directly through process.
    Involve,
    /// Collaborate — joint problem-solving.
    Collaborate,
    /// Empower — final-decision authority.
    Empower,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StakeholderStatus {
    /// In discussion.
    Discussion,
    /// Active engagement.
    Active,
    /// Inactive (paused / dormant).
    Inactive,
    /// Concluded engagement.
    Concluded,
}

/// Compensation arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StakeholderCompensation {
    /// No compensation (volunteer).
    None,
    /// Equity grant only.
    Equity,
    /// Cash retainer.
    Retainer,
    /// Hybrid (cash + equity).
    Hybrid,
    /// In-kind benefits.
    InKind,
}

/// Stakeholder record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StakeholderProfile {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the person (when known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: Option<PathRef>,
    /// Display name (for external touch-points without a people/ ref).
    pub display_name: String,
    pub kind: StakeholderKind,
    pub status: StakeholderStatus,
    pub engagement_level: EngagementLevel,
    pub compensation: StakeholderCompensation,
    /// PathRef to advisor / contributor agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub agreement_ref: Option<PathRef>,
    /// PathRef to equity grant (when compensation includes equity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub equity_grant_ref: Option<PathRef>,
    /// Sponsor / internal point-of-contact.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub internal_owner: PathRef,
    /// Area of expertise / topic.
    pub topic: String,
    /// Why we engage them (their interest in us + our interest in them).
    pub engagement_rationale: String,
    /// Engagement cadence (ISO 8601 duration).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadence: Option<String>,
    pub engaged_on: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concluded_on: Option<IsoDate>,
    /// Free-form tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub confidentiality: Confidentiality,
}

impl StakeholderProfile {
    /// Whether engagement is in force.
    pub fn is_active(&self) -> bool {
        matches!(self.status, StakeholderStatus::Active)
    }

    /// Whether this stakeholder has any compensation (i.e. requires
    /// engagement / advisor agreement).
    pub fn requires_agreement(&self) -> bool {
        !matches!(self.compensation, StakeholderCompensation::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_stakeholder() -> StakeholderProfile {
        StakeholderProfile {
            id: PathRef("market/stakeholders/sample-advisor-advisor".into()),
            entity: PathRef("entity/sample-entity".into()),
            person: Some(PathRef("people/external/sample-advisor".into())),
            display_name: "Example Advisor".into(),
            kind: StakeholderKind::Advisor,
            status: StakeholderStatus::Active,
            engagement_level: EngagementLevel::Collaborate,
            compensation: StakeholderCompensation::Equity,
            agreement_ref: Some(PathRef(
                "legal/contracts/advisor-agreement-advisor-2026".into(),
            )),
            equity_grant_ref: Some(PathRef("entity/equity/grants/advisor-advisor-2026".into())),
            internal_owner: PathRef("people/team/member".into()),
            topic: "EU GTM + design partner introductions".into(),
            engagement_rationale: "Experience in sales and partnership development.".into(),
            cadence: Some("P1M".into()),
            engaged_on: IsoDate("2026-03-01".into()),
            concluded_on: None,
            tags: vec!["gtm".into(), "dach".into()],
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn engagement_orderable() {
        assert!(EngagementLevel::Empower > EngagementLevel::Inform);
    }

    #[test]
    fn is_active_true() {
        let s = sample_stakeholder();
        assert!(s.is_active());
    }

    #[test]
    fn requires_agreement_for_equity_comp() {
        let s = sample_stakeholder();
        assert!(s.requires_agreement());
    }

    #[test]
    fn no_agreement_when_volunteer() {
        let mut s = sample_stakeholder();
        s.compensation = StakeholderCompensation::None;
        assert!(!s.requires_agreement());
    }
}
