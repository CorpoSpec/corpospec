//! Accrual schedule — deferred revenue, prepaid expense, accrued revenue,
//! accrued expense
//!
//! Drives IFRS 15 / ASC 606 deferred-revenue release for SaaS contracts
//! and IAS 1 matching-principle prepaid amortisation (annual D&O
//! insurance, prepaid rent, etc.). Each release period spawns a journal
//! entry with source: AccrualRelease.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Direction of the accrual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccrualKind {
    /// Expense incurred but not yet paid (utilities, payroll accrual).
    AccruedExpense,
    /// Revenue received but not yet earned (SaaS prepaid term, annual
    /// subscription). IFRS 15 §B47 deferred revenue.
    DeferredRevenue,
    /// Expense paid but not yet incurred (annual insurance, prepaid
    /// rent). IAS 1 matching principle.
    PrepaidExpense,
    /// Revenue earned but not yet billed (over-time contract revenue).
    AccruedRevenue,
}

/// How the accrual releases over its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RecognitionPattern {
    /// Equal recognition per period across the life.
    StraightLine,
    /// Recognition tracks usage (consumption-based SaaS).
    UsageBased,
    /// Recognition triggered by named milestones.
    Milestone,
    /// Recognition tracks percent-complete (long-term projects).
    PercentComplete,
}

/// Lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccrualStatus {
    Active,
    Released,
    Reversed,
    PartiallyReleased,
}

/// One period's release.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReleasePeriod {
    /// PathRef into AccountingPeriod for this release.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["accounting-period"])))]
    pub period: PathRef,
    /// Amount released this period.
    pub amount: f64,
    /// PathRef into the JournalEntry that released this period's amount,
    /// when posted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub gl_entry: Option<PathRef>,
}

/// Accrual-schedule record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AccrualSchedule {
    /// PathRef identifier, conventionally `financials/accruals/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Subject entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Direction (deferred revenue / prepaid expense / accrued).
    pub kind: AccrualKind,
    /// Optional counterparty (customer for deferred revenue, vendor for
    /// prepaid).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor", "customer"])))]
    pub counterparty: Option<PathRef>,
    /// Source document (invoice, contract).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract", "invoice-issued", "invoice-received"])))]
    pub source_document: Option<PathRef>,
    /// Total amount to recognise over the life.
    pub total_amount: MonetaryAmount,
    /// Recognition pattern.
    pub recognition_pattern: RecognitionPattern,
    /// Recognition window start.
    pub start: IsoDate,
    /// Recognition window end.
    pub end: IsoDate,
    /// Per-period release schedule.
    pub release_periods: Vec<ReleasePeriod>,
    /// Current outstanding balance (total_amount minus releases so far).
    /// Recomputed on read; persisted for audit.
    pub current_balance: f64,
    /// Status.
    pub status: AccrualStatus,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl AccrualSchedule {
    /// Sum of release amounts (the planned total).
    pub fn scheduled_total(&self) -> f64 {
        self.release_periods.iter().map(|r| r.amount).sum()
    }

    /// Sum of amounts released so far (releases with a gl_entry set).
    pub fn released_total(&self) -> f64 {
        self.release_periods
            .iter()
            .filter(|r| r.gl_entry.is_some())
            .map(|r| r.amount)
            .sum()
    }

    /// Whether the scheduled release amounts sum to the total amount
    /// (L4-ACC-1 invariant).
    pub fn schedule_sums_to_total(&self) -> bool {
        (self.scheduled_total() - self.total_amount.amount).abs() < 0.01
    }

    /// Whether the schedule is fully released.
    pub fn is_fully_released(&self) -> bool {
        self.release_periods.iter().all(|r| r.gl_entry.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_accrual() -> AccrualSchedule {
        AccrualSchedule {
            id: PathRef("financials/accruals/d-o-insurance-2026-2027".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: AccrualKind::PrepaidExpense,
            counterparty: Some(PathRef("legal/vendors/insurer".into())),
            source_document: Some(PathRef("legal/contracts/d-o-insurance-2026-2027".into())),
            total_amount: MonetaryAmount {
                amount: 1200.0,
                currency: IsoCurrency("EUR".into()),
            },
            recognition_pattern: RecognitionPattern::StraightLine,
            start: IsoDate("2026-07-01".into()),
            end: IsoDate("2027-06-30".into()),
            release_periods: (1..=12)
                .map(|m| ReleasePeriod {
                    period: PathRef(format!(
                        "financials/periods/sample-entity-2026-{:02}",
                        m + 6
                    )),
                    amount: 100.0,
                    gl_entry: None,
                })
                .collect(),
            current_balance: 1200.0,
            status: AccrualStatus::Active,
            note: None,
        }
    }

    #[test]
    fn schedule_sums_to_total_true() {
        let a = sample_accrual();
        assert!(a.schedule_sums_to_total());
    }

    #[test]
    fn schedule_sums_to_total_false_when_off() {
        let mut a = sample_accrual();
        a.release_periods[0].amount = 50.0; // sums to 1150 not 1200
        assert!(!a.schedule_sums_to_total());
    }

    #[test]
    fn released_total_initially_zero() {
        let a = sample_accrual();
        assert_eq!(a.released_total(), 0.0);
    }

    #[test]
    fn released_total_after_partial_release() {
        let mut a = sample_accrual();
        a.release_periods[0].gl_entry = Some(PathRef("financials/journal/x".into()));
        a.release_periods[1].gl_entry = Some(PathRef("financials/journal/y".into()));
        assert_eq!(a.released_total(), 200.0);
        assert!(!a.is_fully_released());
    }

    #[test]
    fn is_fully_released_true_when_all_have_gl_entry() {
        let mut a = sample_accrual();
        for r in &mut a.release_periods {
            r.gl_entry = Some(PathRef("financials/journal/x".into()));
        }
        assert!(a.is_fully_released());
    }
}
