//! Compensation history ledger — per-person pay
//! evolution feeding pay-equity audits and supporting EU 2023/970
//! Art. 7 (worker right-to-information).
//!
//! Art. 7 obliges employers to disclose to each worker on request the
//! worker's individual pay level + the average pay levels broken down
//! by sex for categories of workers performing the same work or work
//! of equal value. The history struct is the authoritative source for
//! that disclosure.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Compensation event reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CompChangeReason {
    Hire,
    Promotion,
    AnnualReview,
    MarketAdjustment,
    /// Cost-of-living adjustment.
    Cola,
    RoleChange,
    /// Pay-equity audit corrective adjustment (EU 2023/970 Art. 10).
    EquityCorrection,
    Retention,
    Demotion,
    /// FTE % change (parental, partial leave).
    FteChange,
    Other,
}

/// Component being changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CompComponentKind {
    BaseSalary,
    VariableTargetPct,
    EquityGrant,
    SigningBonus,
    /// One-off cash (spot bonus).
    OneOffCash,
    HousingAllowance,
    EducationStipend,
    FtePct,
}

/// One compensation event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompensationEvent {
    pub effective_date: IsoDate,
    pub reason: CompChangeReason,
    pub component: CompComponentKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<IsoCurrency>,
    /// Value prior to the event (None for first-event hire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_value: Option<f64>,
    pub new_value: f64,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub approver: PathRef,
    /// PathRef into the decision / review record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["performance-review", "bdr"])))]
    pub decision_ref: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Per-person compensation history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompensationHistory {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub events: Vec<CompensationEvent>,
    /// Retention 10 years past last entry (HGB §257).
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl CompensationHistory {
    /// Latest value of a given component (chronologically last event
    /// matching `component`).
    pub fn latest_value(&self, component: CompComponentKind) -> Option<f64> {
        self.events
            .iter()
            .filter(|e| e.component == component)
            .fold(None, |acc: Option<&CompensationEvent>, e| match acc {
                None => Some(e),
                Some(prev) if e.effective_date.0.as_str() > prev.effective_date.0.as_str() => {
                    Some(e)
                }
                Some(prev) => Some(prev),
            })
            .map(|e| e.new_value)
    }

    /// Cumulative base-salary growth pct (first base event → last base
    /// event).
    pub fn cumulative_base_growth_pct(&self) -> Option<f64> {
        let mut base_events: Vec<&CompensationEvent> = self
            .events
            .iter()
            .filter(|e| e.component == CompComponentKind::BaseSalary)
            .collect();
        base_events.sort_by_key(|e| e.effective_date.0.clone());
        let first = base_events.first()?.new_value;
        let last = base_events.last()?.new_value;
        if first == 0.0 {
            None
        } else {
            Some((last / first - 1.0) * 100.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_history() -> CompensationHistory {
        CompensationHistory {
            id: PathRef("people/comp_history/member".into()),
            person: PathRef("people/team/member".into()),
            entity: PathRef("entity/sample-entity".into()),
            events: vec![
                CompensationEvent {
                    effective_date: IsoDate("2024-01-01".into()),
                    reason: CompChangeReason::Hire,
                    component: CompComponentKind::BaseSalary,
                    currency: Some(IsoCurrency("EUR".into())),
                    prior_value: None,
                    new_value: 80_000.0,
                    approver: PathRef("people/team/board".into()),
                    decision_ref: None,
                    notes: None,
                },
                CompensationEvent {
                    effective_date: IsoDate("2025-01-01".into()),
                    reason: CompChangeReason::AnnualReview,
                    component: CompComponentKind::BaseSalary,
                    currency: Some(IsoCurrency("EUR".into())),
                    prior_value: Some(80_000.0),
                    new_value: 90_000.0,
                    approver: PathRef("people/team/cto".into()),
                    decision_ref: None,
                    notes: None,
                },
                CompensationEvent {
                    effective_date: IsoDate("2026-01-01".into()),
                    reason: CompChangeReason::Promotion,
                    component: CompComponentKind::BaseSalary,
                    currency: Some(IsoCurrency("EUR".into())),
                    prior_value: Some(90_000.0),
                    new_value: 110_000.0,
                    approver: PathRef("people/team/ceo".into()),
                    decision_ref: Some(PathRef("people/reviews/2025-promo-member".into())),
                    notes: None,
                },
            ],
            retention_until: IsoDate("2036-01-01".into()),
            pii_class: PiiClass::SpecialCategory,
        }
    }

    #[test]
    fn latest_value_returns_most_recent_base() {
        let h = sample_history();
        assert_eq!(
            h.latest_value(CompComponentKind::BaseSalary),
            Some(110_000.0)
        );
    }

    #[test]
    fn latest_value_none_when_missing_component() {
        let h = sample_history();
        assert!(h.latest_value(CompComponentKind::EquityGrant).is_none());
    }

    #[test]
    fn cumulative_base_growth() {
        let h = sample_history();
        let g = h.cumulative_base_growth_pct().unwrap();
        // (110/80 - 1) × 100 = 37.5
        assert!((g - 37.5).abs() < 1e-9);
    }
}
