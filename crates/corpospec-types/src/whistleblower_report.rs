//! Whistleblower report register
//!
//! Implements EU Whistleblower Directive (Directive (EU) 2019/1937)
//! and DE Hinweisgeberschutzgesetz (HinSchG, 2023-07-02).
//! Required statutory timelines (Art. 9 EU 2019/1937 / §17 HinSchG):
//!   - **Acknowledgement** within **7 days** of receipt.
//!   - **Feedback / response** within **3 months** (extendable to 6).
//!   - **Investigation outcome** communicated to the reporter.
//!
//! Retaliation against the reporter is prohibited (Art. 19) and any
//! disclosure of the reporter's identity without consent is generally
//! unlawful (Art. 16).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Receipt channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReportChannel {
    /// Internal channel (designated officer / hotline).
    InternalChannel,
    /// External authority (BAFA, BaFin, EU OLAF, etc.).
    ExternalAuthority,
    /// Public disclosure (Art. 15 EU 2019/1937 conditions).
    PublicDisclosure,
    /// Pseudonymous via vendor (EQS Integrity Line, etc.).
    VendorPortal,
}

/// Subject-matter area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReportSubject {
    /// Financial misconduct, fraud.
    Financial,
    /// Money laundering / sanctions (GwG / EU 6AMLD).
    AntiMoneyLaundering,
    /// Bribery & corruption.
    Bribery,
    /// GDPR data-protection breach.
    DataProtection,
    /// Product safety / quality.
    ProductSafety,
    /// Health & safety at work.
    OccupationalSafety,
    /// Environment / pollution.
    Environment,
    /// Workplace harassment, discrimination, bullying.
    Harassment,
    /// Insider trading / market manipulation.
    MarketAbuse,
    /// Sexual misconduct.
    SexualMisconduct,
    /// LkSG / CSDDD supply-chain breach.
    SupplyChain,
    /// Whistleblower-protection breach (retaliation).
    Retaliation,
    Other,
}

/// Report lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WhistleblowerStatus {
    Received,
    Acknowledged,
    UnderInvestigation,
    Substantiated,
    Unsubstantiated,
    /// Closed without conclusion (e.g. inadequate facts).
    ClosedInconclusive,
    /// Forwarded to external authority.
    Escalated,
    Withdrawn,
}

/// Final disposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FinalDisposition {
    /// No action — unsubstantiated.
    NoAction,
    /// Remedial action taken (corrective).
    RemedialAction,
    /// Disciplinary action against responsible party.
    DisciplinaryAction,
    /// Termination of responsible party.
    Termination,
    /// Reported to authority.
    AuthorityNotified,
    /// Settlement / restitution paid.
    Settlement,
    /// Policy / control change.
    SystemicChange,
}

/// Retaliation check (Art. 19 EU 2019/1937 prohibits).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RetaliationCheck {
    pub conducted_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub conducted_by: PathRef,
    pub retaliation_observed: bool,
    /// If observed — corrective action narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corrective_action: Option<String>,
}

/// Whistleblower report record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WhistleblowerReport {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub channel: ReportChannel,
    pub subject: ReportSubject,
    /// Whether the reporter chose to remain anonymous.
    pub reporter_anonymous: bool,
    /// Pseudonymised reporter handle (when anonymous, a stable token
    /// the reporter receives for follow-up).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reporter_pseudonym: Option<String>,
    pub status: WhistleblowerStatus,
    /// Free-form summary (redacted of identifying details).
    pub summary_redacted: String,
    pub received_at: IsoDate,
    /// Statutory acknowledgement deadline (received_at + 7d).
    pub ack_deadline: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acknowledged_on: Option<IsoDate>,
    /// Statutory response deadline (received_at + 3m / extendable to 6m).
    pub response_deadline: IsoDate,
    /// Whether the 3-month deadline was extended to 6 months.
    pub response_extended_to_6m: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub responded_on: Option<IsoDate>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub investigation_owner: PathRef,
    /// PathRefs to evidence collected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_refs: Vec<PathRef>,
    /// PathRefs to follow-up corrective measures / policies updated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["policy-doc", "artefact"])))]
    pub follow_up_refs: Vec<PathRef>,
    /// Disposition + supporting narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_disposition: Option<FinalDisposition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition_narrative: Option<String>,
    /// Retaliation checks (multiple over time per Art. 19).
    pub retaliation_checks: Vec<RetaliationCheck>,
    /// Whether the report involved senior leadership (escalates
    /// reporting line per HinSchG §15 — keeps reporter outside the
    /// org chart of the alleged perpetrator).
    pub leadership_involved: bool,
    /// Retention 3 years after closure (Art. 18 EU 2019/1937 — record
    /// only as long as needed).
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl WhistleblowerReport {
    /// Whether the 7-day acknowledgement deadline was respected.
    pub fn ack_within_7d(&self) -> bool {
        match &self.acknowledged_on {
            Some(ack) => ack.0.as_str() <= self.ack_deadline.0.as_str(),
            None => false,
        }
    }

    /// Whether the 3- or 6-month response deadline was respected.
    pub fn response_within_deadline(&self) -> bool {
        match &self.responded_on {
            Some(res) => res.0.as_str() <= self.response_deadline.0.as_str(),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report() -> WhistleblowerReport {
        WhistleblowerReport {
            id: PathRef("legal/whistleblower/2026-05-001".into()),
            entity: PathRef("entity/sample-entity".into()),
            channel: ReportChannel::VendorPortal,
            subject: ReportSubject::Harassment,
            reporter_anonymous: true,
            reporter_pseudonym: Some("eqs-token-abc123".into()),
            status: WhistleblowerStatus::UnderInvestigation,
            summary_redacted: "Reported pattern of demeaning conduct by a team lead toward direct report; specific incidents named in evidence references.".into(),
            received_at: IsoDate("2026-05-01".into()),
            ack_deadline: IsoDate("2026-05-08".into()),
            acknowledged_on: Some(IsoDate("2026-05-03".into())),
            response_deadline: IsoDate("2026-08-01".into()),
            response_extended_to_6m: false,
            responded_on: None,
            investigation_owner: PathRef("people/team/dpo".into()),
            evidence_refs: vec![PathRef("legal/whistleblower/evidence/2026-05-001-a".into())],
            follow_up_refs: vec![],
            final_disposition: None,
            disposition_narrative: None,
            retaliation_checks: vec![RetaliationCheck {
                conducted_on: IsoDate("2026-05-15".into()),
                conducted_by: PathRef("people/team/dpo".into()),
                retaliation_observed: false,
                corrective_action: None,
            }],
            leadership_involved: false,
            retention_until: IsoDate("2029-05-01".into()),
            pii_class: PiiClass::SpecialCategory,
        }
    }

    #[test]
    fn ack_within_7d_true() {
        let r = sample_report();
        assert!(r.ack_within_7d());
    }

    #[test]
    fn ack_within_7d_false_when_late() {
        let mut r = sample_report();
        r.acknowledged_on = Some(IsoDate("2026-05-15".into()));
        assert!(!r.ack_within_7d());
    }

    #[test]
    fn response_within_deadline_false_when_pending() {
        let r = sample_report();
        assert!(!r.response_within_deadline());
    }

    #[test]
    fn response_within_deadline_true_when_on_time() {
        let mut r = sample_report();
        r.responded_on = Some(IsoDate("2026-07-15".into()));
        assert!(r.response_within_deadline());
    }
}
