//! Accounting period with lifecycle states
//!
//! `open → soft_close → hard_close → reopened` lifecycle. After
//! hard-close no new entries land in the period; corrections post in the
//! current open period as reversing entries.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Period granularity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PeriodKind {
    Month,
    Quarter,
    HalfYear,
    Year,
}

/// Period lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PeriodStatus {
    /// Accepting new journal entries freely.
    Open,
    /// Soft-closed — new entries require approval but are still accepted.
    /// Typical management-reporting state 5-10 days after period end.
    SoftClose,
    /// Hard-closed — no new entries land in this period. Corrections
    /// post in the current open period as reversing entries.
    HardClose,
    /// Reopened after a hard close. Include the justification and a reference
    /// to the business decision record in `reopened_reason`.
    Reopened,
}

impl PeriodStatus {
    /// Whether new journal entries are accepted into this period without
    /// extra approval.
    pub fn accepts_entries_freely(&self) -> bool {
        matches!(self, Self::Open | Self::Reopened)
    }

    /// Whether new entries land at all (i.e. soft-close gates rather than
    /// blocks; hard-close blocks).
    pub fn accepts_entries(&self) -> bool {
        !matches!(self, Self::HardClose)
    }

    /// Whether the period is in a closed (no-free-write) state.
    pub fn is_closed(&self) -> bool {
        matches!(self, Self::SoftClose | Self::HardClose)
    }
}

/// Period record with lifecycle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AccountingPeriod {
    /// PathRef identifier, conventionally
    /// `financials/periods/<entity>-<YYYY-MM>` or `<YYYY-Qn>` or `<YYYY>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Subject entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Period granularity.
    pub kind: PeriodKind,
    /// Start date (inclusive).
    pub start: IsoDate,
    /// End date (inclusive).
    pub end: IsoDate,
    /// Fiscal-year label (typically `"2026"`; diverges from calendar for
    /// non-calendar fiscal years).
    pub fiscal_year: String,
    /// Current status.
    pub status: PeriodStatus,
    /// Roll-up: month → quarter → year. PathRef into the parent
    /// AccountingPeriod record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["accounting-period"])))]
    pub parent_period: Option<PathRef>,
    /// When the period transitioned to soft_close / hard_close.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<IsoDate>,
    /// PathRef into the person who closed the period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub closed_by: Option<PathRef>,
    /// Required when status: Reopened — justification + BDR reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopened_reason: Option<String>,
    /// Period-close adjusting entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub adjusting_entries: Vec<PathRef>,
    /// Target date for moving from soft_close to hard_close.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_close_target: Option<IsoDate>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl AccountingPeriod {
    /// Whether an effective_date falls within this period (inclusive on
    /// both ends; ISO 8601 lexicographic comparison).
    pub fn contains(&self, effective_date: &IsoDate) -> bool {
        self.start.0.as_str() <= effective_date.0.as_str()
            && effective_date.0.as_str() <= self.end.0.as_str()
    }

    /// Whether reopening rules are satisfied: must have reopened_reason
    /// set when status is Reopened. Validator hint L4-PERIOD-3.
    pub fn has_valid_reopen(&self) -> bool {
        match self.status {
            PeriodStatus::Reopened => self.reopened_reason.is_some(),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_period() -> AccountingPeriod {
        AccountingPeriod {
            id: PathRef("financials/periods/sample-entity-2026-05".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: PeriodKind::Month,
            start: IsoDate("2026-05-01".into()),
            end: IsoDate("2026-05-31".into()),
            fiscal_year: "2026".into(),
            status: PeriodStatus::Open,
            parent_period: Some(PathRef("financials/periods/sample-entity-2026-q2".into())),
            closed_at: None,
            closed_by: None,
            reopened_reason: None,
            adjusting_entries: vec![],
            next_close_target: Some(IsoDate("2026-06-10".into())),
            note: None,
        }
    }

    #[test]
    fn period_status_acceptance_partition() {
        assert!(PeriodStatus::Open.accepts_entries_freely());
        assert!(PeriodStatus::Open.accepts_entries());
        assert!(!PeriodStatus::SoftClose.accepts_entries_freely());
        assert!(PeriodStatus::SoftClose.accepts_entries());
        assert!(!PeriodStatus::HardClose.accepts_entries_freely());
        assert!(!PeriodStatus::HardClose.accepts_entries());
        assert!(PeriodStatus::Reopened.accepts_entries_freely());
    }

    #[test]
    fn is_closed_partition() {
        assert!(!PeriodStatus::Open.is_closed());
        assert!(PeriodStatus::SoftClose.is_closed());
        assert!(PeriodStatus::HardClose.is_closed());
        assert!(!PeriodStatus::Reopened.is_closed());
    }

    #[test]
    fn contains_inclusive_at_endpoints() {
        let p = sample_period();
        assert!(p.contains(&IsoDate("2026-05-01".into())));
        assert!(p.contains(&IsoDate("2026-05-15".into())));
        assert!(p.contains(&IsoDate("2026-05-31".into())));
        assert!(!p.contains(&IsoDate("2026-04-30".into())));
        assert!(!p.contains(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn reopen_invariant() {
        let mut p = sample_period();
        p.status = PeriodStatus::Reopened;
        // Without reopened_reason set, invariant fails.
        assert!(!p.has_valid_reopen());

        p.reopened_reason = Some("Adjusting entry for misposted GR/IR".into());
        assert!(p.has_valid_reopen());

        // Non-reopened states always pass.
        p.status = PeriodStatus::Open;
        p.reopened_reason = None;
        assert!(p.has_valid_reopen());
    }
}
