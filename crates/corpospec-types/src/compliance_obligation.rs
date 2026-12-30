//! Compliance-obligation register
//!
//! Single source-of-truth catalogue of every recurring statutory or
//! contractual obligation the entity is subject to. Maps to ISO
//! 27001:2022 A.5.31 (identification of legal, statutory, regulatory
//! and contractual requirements) + A.5.32 (intellectual-property
//! rights), SOC 2 CC2.3 (external communications). Replaces ad-hoc
//! reminder spreadsheets with a typed, queryable record.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Obligation regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ObligationRegime {
    /// GDPR.
    Gdpr,
    /// EU CSRD / ESRS.
    Csrd,
    /// EU NIS2.
    Nis2,
    /// EU DSA (Digital Services Act).
    Dsa,
    /// EU AI Act.
    AiAct,
    /// EU 2023/970 Pay Transparency.
    PayTransparency,
    /// EU 2019/1937 Whistleblower / DE HinSchG.
    Whistleblower,
    /// DE LkSG / EU CSDDD.
    SupplyChain,
    /// DE GoBD / HGB §257 / AO §147 retention.
    GoBdRetention,
    /// DE Transparenzregister / GwG.
    DeTransparency,
    /// US Corporate Transparency Act (FinCEN BOI).
    UsCta,
    /// UK Modern Slavery Act.
    UkModernSlavery,
    /// CA CCPA / CPRA.
    UsCaCcpa,
    /// SOC 2.
    Soc2,
    /// ISO 27001.
    Iso27001,
    /// PCI DSS.
    PciDss,
    /// HIPAA.
    Hipaa,
    /// Internal policy / contractual.
    Internal,
    Other,
}

/// Cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ObligationCadence {
    /// One-off (e.g. CTA initial BOI report).
    OneOff,
    Monthly,
    Quarterly,
    SemiAnnual,
    Annual,
    Biennial,
    Triennial,
    /// Event-triggered (e.g. breach within 72h).
    EventTriggered,
    /// Continuous (always-on, e.g. cookie-banner display).
    Continuous,
}

/// Current state of obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ObligationStatus {
    /// Satisfied for the current cycle.
    Satisfied,
    /// Due in <30 days.
    DueSoon,
    /// Past due / unsatisfied.
    Overdue,
    /// Not in scope (entity below threshold).
    NotApplicable,
    /// Under remediation.
    InRemediation,
}

/// Compliance-obligation record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ComplianceObligation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub regime: ObligationRegime,
    pub jurisdiction: IsoCountry,
    pub title: String,
    /// Full citation (e.g. "GDPR Art. 30", "BDSG-neu § 38", "26 USC §
    /// 6038").
    pub citation: String,
    pub description: String,
    pub cadence: ObligationCadence,
    /// Owner (single accountable).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Next due date.
    pub next_due: IsoDate,
    /// Date last satisfied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_satisfied_on: Option<IsoDate>,
    pub status: ObligationStatus,
    /// PathRefs to evidence of recent satisfaction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["audit-evidence", "artefact"])))]
    pub evidence_refs: Vec<PathRef>,
    /// PathRefs to controls (security_control.rs) that operationalise
    /// this obligation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-control", "control"])))]
    pub control_refs: Vec<PathRef>,
    /// PathRefs to procedures (sop.rs / runbook.rs) that execute it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sop", "runbook"])))]
    pub procedure_refs: Vec<PathRef>,
    /// PathRef to the BDR enacting this obligation (where relevant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_ref: Option<PathRef>,
    /// Penalty exposure if breached (free-form, e.g. "Up to 4% global
    /// turnover (GDPR Art. 83(5))").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_exposure: Option<String>,
    /// Day-of-month / day-of-quarter etc. anchors (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule_anchor: Option<String>,
}

impl ComplianceObligation {
    /// Whether the obligation is currently overdue.
    pub fn is_overdue(&self, today: &IsoDate) -> bool {
        today.0.as_str() > self.next_due.0.as_str()
            && !matches!(self.status, ObligationStatus::Satisfied)
    }

    /// Whether the obligation falls due within N days of `today`.
    pub fn due_within_days(&self, today: &IsoDate, days: i64) -> bool {
        let parse = |d: &str| -> i64 {
            let mut it = d.splitn(3, '-');
            let y: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let m: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let day: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            y * 365 + m * 30 + day
        };
        (parse(self.next_due.0.as_str()) - parse(today.0.as_str())) <= days
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_obligation() -> ComplianceObligation {
        ComplianceObligation {
            id: PathRef("legal/obligations/gdpr-art30-review".into()),
            entity: PathRef("entity/sample-entity".into()),
            regime: ObligationRegime::Gdpr,
            jurisdiction: IsoCountry("DE".into()),
            title: "Annual GDPR Article 30 ROPA review".into(),
            citation: "GDPR Art. 30 (1)".into(),
            description: "Review all records of processing activities at least annually, or upon material change.".into(),
            cadence: ObligationCadence::Annual,
            owner: PathRef("people/team/dpo".into()),
            next_due: IsoDate("2027-04-01".into()),
            last_satisfied_on: Some(IsoDate("2026-04-01".into())),
            status: ObligationStatus::Satisfied,
            evidence_refs: vec![PathRef("legal/gdpr/ropa/2026-review.pdf".into())],
            control_refs: vec![PathRef("security/controls/access-management".into())],
            procedure_refs: vec![PathRef("operations/sops/gdpr-art30-review".into())],
            bdr_ref: Some(PathRef("governance/decisions/0001-sample".into())),
            penalty_exposure: Some("Up to 4% of global annual turnover or €20M (Art. 83(5))".into()),
            schedule_anchor: Some("April 1 each year".into()),
        }
    }

    #[test]
    fn is_overdue_false_when_satisfied() {
        let o = sample_obligation();
        assert!(!o.is_overdue(&IsoDate("2027-05-01".into())));
    }

    #[test]
    fn is_overdue_true_when_due_passed_and_in_remediation() {
        let mut o = sample_obligation();
        o.status = ObligationStatus::InRemediation;
        o.next_due = IsoDate("2026-04-01".into());
        assert!(o.is_overdue(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn due_within_30d_false_when_far() {
        let o = sample_obligation();
        assert!(!o.due_within_days(&IsoDate("2026-06-01".into()), 30));
    }

    #[test]
    fn due_within_30d_true_when_close() {
        let o = sample_obligation();
        assert!(o.due_within_days(&IsoDate("2027-03-15".into()), 30));
    }
}
