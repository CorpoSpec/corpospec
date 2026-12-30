//! Works council + consultation events
//!
//! BetrVG codifies German co-determination. §87 Mitbestimmungsrechte
//! (binding co-decisions on social matters: working time, payment
//! principles, sanctions, holiday plan). §99 Personelle Einzelmaßnahmen
//! — Anhörung before any hire/transfer/classification in ≥21-FTE
//! entities. §102 Kündigungsanhörung — no dismissal is effective
//! without prior works-council consultation. §111 Betriebsänderungen
//! triggers Interessenausgleich + Sozialplan negotiation. Equivalent
//! regimes: Austria Betriebsrat (ArbVG), France CSE, Netherlands
//! Ondernemingsraad (WOR), EU Works Council Directive 2009/38/EC
//! (≥1000 EU FTE + ≥150 in ≥2 member states).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Co-determination regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CoDeterminationRegime {
    DeBetriebsrat,
    AtBetriebsrat,
    /// FR Comité Social et Économique.
    FrCse,
    /// NL Ondernemingsraad.
    NlOndernemingsraad,
    /// IT Rappresentanze Sindacali Unitarie.
    ItRsu,
    EsComiteEmpresa,
    /// EU Works Council Directive 2009/38/EC.
    EuWorksCouncil,
    /// SE Europäische Aktiengesellschaft codetermination.
    SeBeteiligung,
    /// None applicable.
    None,
}

/// Statutory trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ConsultationTrigger {
    /// BetrVG §87 — Mitbestimmungsrechte.
    #[serde(rename = "betr_vg_87")]
    BetrVg87,
    /// BetrVG §90 — Planning of facilities/processes/workplaces.
    #[serde(rename = "betr_vg_90")]
    BetrVg90,
    /// BetrVG §95 — Selection guidelines.
    #[serde(rename = "betr_vg_95")]
    BetrVg95,
    /// BetrVG §99 — Personnel measure (hire/transfer/classify).
    #[serde(rename = "betr_vg_99")]
    BetrVg99,
    /// BetrVG §102 — Dismissal consultation.
    #[serde(rename = "betr_vg_102")]
    BetrVg102,
    /// BetrVG §111 — Operational change.
    #[serde(rename = "betr_vg_111")]
    BetrVg111,
    /// EWC 2009/38/EC information & consultation.
    #[serde(rename = "ewc_2009_38")]
    Ewc2009_38,
    #[serde(rename = "other")]
    Other,
}

/// Consultation outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConsultationOutcome {
    Consented,
    ConsentedConditional,
    Objected,
    /// Silence past statutory deadline (BetrVG §99 Abs. 3: 1 week).
    DeemedConsent,
    Pending,
    Withdrawn,
    /// Einigungsstelle conciliation-board award.
    EinigungsstelleAward,
}

/// Works-council record (per-entity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WorksCouncil {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub regime: CoDeterminationRegime,
    /// Headcount the regime was configured for (BetrVG thresholds:
    /// 5/21/51/101 …).
    pub headcount_at_election: i32,
    pub seats: i32,
    pub elected_on: IsoDate,
    /// Term in years (BetrVG = 4y).
    pub term_years: i32,
    /// PathRefs to people/team/ members.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub members: Vec<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub chair: PathRef,
    /// Standing Betriebsvereinbarungen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub framework_agreements: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub charter_document: Option<PathRef>,
}

/// Consultation / Anhörung event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WorksCouncilConsultation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["works-council"])))]
    pub council: PathRef,
    pub trigger: ConsultationTrigger,
    pub subject: String,
    /// PathRef into the underlying personnel action / termination /
    /// operational-change record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["termination", "person", "change-request"])))]
    pub subject_ref: Option<PathRef>,
    pub notified_on: IsoDate,
    pub deadline: IsoDate,
    pub outcome: ConsultationOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome_date: Option<IsoDate>,
    /// PathRef into signed minutes / position statement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub minutes_document: Option<PathRef>,
    /// Interessenausgleich (for §111 changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub interessenausgleich: Option<PathRef>,
    /// Sozialplan (for §111 changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub sozialplan: Option<PathRef>,
    pub retention_until: IsoDate,
}

impl WorksCouncilConsultation {
    /// Whether outcome is resolved (a downstream action can proceed).
    pub fn resolved(&self) -> bool {
        !matches!(self.outcome, ConsultationOutcome::Pending)
    }

    /// Whether the statutory deadline was respected.
    pub fn met_statutory_deadline(&self) -> bool {
        match &self.outcome_date {
            Some(od) => od.0.as_str() <= self.deadline.0.as_str(),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_explicit_rename() {
        assert_eq!(
            serde_json::to_string(&ConsultationTrigger::BetrVg99).unwrap(),
            "\"betr_vg_99\""
        );
        assert_eq!(
            serde_json::to_string(&ConsultationTrigger::Ewc2009_38).unwrap(),
            "\"ewc_2009_38\""
        );
    }

    #[test]
    fn consultation_roundtrip_and_methods() {
        let c = WorksCouncilConsultation {
            id: PathRef("legal/works_councils/consults/2026-04-01-hire".into()),
            council: PathRef("legal/works_councils/de-2026".into()),
            trigger: ConsultationTrigger::BetrVg99,
            subject: "Hire of new Senior Engineer".into(),
            subject_ref: Some(PathRef("people/team/new-hire".into())),
            notified_on: IsoDate("2026-04-01".into()),
            deadline: IsoDate("2026-04-08".into()),
            outcome: ConsultationOutcome::Consented,
            outcome_date: Some(IsoDate("2026-04-05".into())),
            minutes_document: Some(PathRef("legal/works_councils/minutes/2026-04-05".into())),
            interessenausgleich: None,
            sozialplan: None,
            retention_until: IsoDate("2036-04-01".into()),
        };
        assert!(c.resolved());
        assert!(c.met_statutory_deadline());
        let json = serde_json::to_string(&c).unwrap();
        let parsed: WorksCouncilConsultation = serde_json::from_str(&json).unwrap();
        assert_eq!(c, parsed);
    }

    #[test]
    fn unresolved_when_pending() {
        let c = WorksCouncilConsultation {
            id: PathRef("legal/works_councils/consults/2026-04-02".into()),
            council: PathRef("legal/works_councils/de-2026".into()),
            trigger: ConsultationTrigger::BetrVg102,
            subject: "Termination of Reviewer".into(),
            subject_ref: None,
            notified_on: IsoDate("2026-04-02".into()),
            deadline: IsoDate("2026-04-09".into()),
            outcome: ConsultationOutcome::Pending,
            outcome_date: None,
            minutes_document: None,
            interessenausgleich: None,
            sozialplan: None,
            retention_until: IsoDate("2036-04-02".into()),
        };
        assert!(!c.resolved());
    }

    #[test]
    fn statutory_deadline_missed() {
        let c = WorksCouncilConsultation {
            id: PathRef("legal/works_councils/consults/2026-04-02-late".into()),
            council: PathRef("legal/works_councils/de-2026".into()),
            trigger: ConsultationTrigger::BetrVg102,
            subject: "Termination of Reviewer".into(),
            subject_ref: None,
            notified_on: IsoDate("2026-04-02".into()),
            deadline: IsoDate("2026-04-09".into()),
            outcome: ConsultationOutcome::Objected,
            outcome_date: Some(IsoDate("2026-04-15".into())),
            minutes_document: None,
            interessenausgleich: None,
            sozialplan: None,
            retention_until: IsoDate("2036-04-02".into()),
        };
        assert!(!c.met_statutory_deadline());
    }
}
