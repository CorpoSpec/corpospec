//! Termination event
//!
//! DE: KSchG (Kündigungsschutzgesetz) protection ≥6 months tenure +
//! employer ≥10 FTE; §623 BGB written-form requirement;
//! Aufhebungsvertrag (mutual agreement); §1a KSchG statutory severance
//! formula (0.5 × monthly gross × tenure years) when employer waives
//! a §4 KSchG contest; §102 BetrVG works-council consultation required
//! before any dismissal is effective. US: at-will doctrine + WARN Act
//! 60-day notice for mass layoffs (≥100 employees). UK: statutory
//! minimum notice (Employment Rights Act 1996 s.86) + statutory
//! redundancy pay (s.162).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Termination type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TerminationKind {
    Resignation,
    /// Employer notice (ordentliche Kündigung).
    EmployerNotice,
    /// Employer summary dismissal (außerordentliche/fristlose Kündigung).
    SummaryDismissal,
    /// Mutual agreement (Aufhebungsvertrag).
    MutualAgreement,
    /// Redundancy / RIF / Betriebsbedingt.
    Redundancy,
    FixedTermEnd,
    ProbationaryEnd,
    Retirement,
    Death,
}

/// Reason class (HR analytics + ISO 30414 disclosures).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TerminationReasonClass {
    Performance,
    Conduct,
    /// Betriebsbedingt (operational).
    Operational,
    Personenbedingt,
    Restructuring,
    EndOfTerm,
    Voluntary,
    HealthLongTerm,
    NewOpportunity,
    Other,
}

/// Severance / final-pay breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SeverancePackage {
    pub currency: IsoCurrency,
    pub gross_amount: f64,
    /// Calculation basis (e.g. "0.5 × monthly gross × tenure years
    /// (§1a KSchG)", "WARN Act 60-day pay continuation").
    pub basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outplacement_amount: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vacation_cashout: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus_proration: Option<f64>,
}

/// Equity treatment at termination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EquityTreatment {
    /// Unvested forfeited, vested retained.
    GoodLeaver,
    /// Unvested forfeited, vested forfeited.
    BadLeaver,
    /// Special carve-out / accelerated vesting.
    Custom,
    NotApplicable,
}

/// Termination record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Termination {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["employment-contract"])))]
    pub contract: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: TerminationKind,
    pub reason_class: TerminationReasonClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_detail: Option<String>,
    /// Date the notice was issued (DE §623 BGB requires written form).
    pub notice_date: IsoDate,
    /// Last working day (Beendigung).
    pub effective_date: IsoDate,
    /// Notice period ISO 8601 duration (`P3M`).
    pub notice_period: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severance: Option<SeverancePackage>,
    pub equity_treatment: EquityTreatment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garden_leave_days: Option<f64>,
    /// Whether works council was consulted (§102 BetrVG).
    pub works_council_consulted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["works-council"])))]
    pub works_council_record: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub termination_document: Option<PathRef>,
    /// PathRef into the Arbeitszeugnis (DE work reference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub work_reference: Option<PathRef>,
    /// Free-form summary of NDA / non-compete enforcement decisions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_termination_obligations: Option<String>,
    /// Retention 10 years (HGB §257 / AO §147).
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl Termination {
    /// Whether DE KSchG would apply on tenure alone (≥6 months between
    /// `contract_start` and `notice_date`). Callers separately verify
    /// the employer-size requirement (≥10 FTE).
    pub fn meets_kschg_tenure(&self, contract_start: &IsoDate) -> bool {
        let cs = contract_start.0.as_str();
        let nd = self.notice_date.0.as_str();
        if nd <= cs {
            return false;
        }
        let parse = |d: &str| -> (i64, i64, i64) {
            let mut it = d.splitn(3, '-');
            let y = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let m = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let day = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            (y, m, day)
        };
        let (sy, sm, sd) = parse(cs);
        let (ny, nm, nd_) = parse(nd);
        let s_days = sy * 365 + sm * 30 + sd;
        let n_days = ny * 365 + nm * 30 + nd_;
        (n_days - s_days) >= 180
    }

    /// Heuristic — whether DE §1a KSchG severance formula was applied
    /// (recognises both formatted and inline citations).
    pub fn likely_de_1a_severance(&self) -> bool {
        self.severance
            .as_ref()
            .map(|s| s.basis.contains("§ 1a") || s.basis.contains("§1a") || s.basis.contains("0.5"))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_termination() -> Termination {
        Termination {
            id: PathRef("people/terminations/employee-2026".into()),
            person: PathRef("people/team/employee".into()),
            contract: PathRef("people/contracts/employee-eng-2024".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: TerminationKind::MutualAgreement,
            reason_class: TerminationReasonClass::Operational,
            reason_detail: Some("Role redundancy following team restructure".into()),
            notice_date: IsoDate("2026-04-01".into()),
            effective_date: IsoDate("2026-07-31".into()),
            notice_period: "P4M".into(),
            severance: Some(SeverancePackage {
                currency: IsoCurrency("EUR".into()),
                gross_amount: 18_000.0,
                basis: "0.5 × 6000 × 6y tenure (§ 1a KSchG)".into(),
                outplacement_amount: Some(3_000.0),
                vacation_cashout: Some(2_500.0),
                bonus_proration: None,
            }),
            equity_treatment: EquityTreatment::GoodLeaver,
            garden_leave_days: Some(30.0),
            works_council_consulted: true,
            works_council_record: Some(PathRef("legal/works_council/anhoerung-2026-04-01".into())),
            termination_document: Some(PathRef(
                "legal/terminations/employee-aufhebung-2026".into(),
            )),
            work_reference: Some(PathRef("legal/work_references/employee-2026".into())),
            post_termination_obligations: Some("NDA enforced, non-compete waived".into()),
            retention_until: IsoDate("2036-07-31".into()),
            pii_class: PiiClass::SpecialCategory,
        }
    }

    #[test]
    fn meets_kschg_tenure_true() {
        let t = sample_termination();
        let cs = IsoDate("2024-01-01".into());
        assert!(t.meets_kschg_tenure(&cs));
    }

    #[test]
    fn meets_kschg_tenure_false_short() {
        let t = sample_termination();
        let cs = IsoDate("2026-02-01".into()); // 2 months before notice
        assert!(!t.meets_kschg_tenure(&cs));
    }

    #[test]
    fn detects_de_1a_severance() {
        let t = sample_termination();
        assert!(t.likely_de_1a_severance());
    }
}
