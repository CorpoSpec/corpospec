//! Trial balance — derived snapshot
//!
//! Compare a snapshot with the journals for its entity, period and chart
//! using corpospec report trial-balance. Only a declared opening establishes
//! the starting balance for checking a close.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// One trial-balance line per active account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TrialBalanceLine {
    /// Path to the chart of accounts document. Select a row with account_code.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["coa"])))]
    pub account: PathRef,
    /// Exact chart code including leading zeroes. Unkeyed imports cannot establish a ledger tie-out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 128)))]
    pub account_code: Option<String>,
    /// Sum of debits posted to this account in the trial-balance period.
    pub debit_total: f64,
    /// Sum of credits posted to this account in the trial-balance period.
    pub credit_total: f64,
    /// Signed ending balance. Debits are positive and credits negative.
    pub ending_balance: f64,
}

impl TrialBalanceLine {
    /// Net activity in the period (debit minus credit).
    pub fn net_activity(&self) -> f64 {
        self.debit_total - self.credit_total
    }
}

/// Range of JournalEntry PathRefs that fed this trial balance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JournalRange {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub first_entry: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub last_entry: PathRef,
}

/// Trial-balance snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TrialBalance {
    /// PathRef identifier, conventionally
    /// `financials/trial-balances/<entity>-<period>-<as-of>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Subject entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef into the AccountingPeriod this snapshot covers.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["accounting-period"])))]
    pub period: PathRef,
    /// Snapshot date.
    pub as_of: IsoDate,
    /// One line per active GL account with non-zero activity in the
    /// period.
    pub lines: Vec<TrialBalanceLine>,
    /// Range of journal entries that produced this trial balance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from_journal_range: Option<JournalRange>,
    /// SHA-256 of canonicalised payload (excluding this field).
    pub content_hash: String,
    /// When this snapshot was generated.
    pub generated_at: IsoDate,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl TrialBalance {
    /// Sum of all debit_totals across lines.
    pub fn total_debits(&self) -> f64 {
        self.lines.iter().map(|l| l.debit_total).sum()
    }

    /// Sum of all credit_totals across lines.
    pub fn total_credits(&self) -> f64 {
        self.lines.iter().map(|l| l.credit_total).sum()
    }

    /// The trial-balance invariant: Σ debit_totals = Σ credit_totals
    /// within a 0.01 tolerance (sub-cent floats).
    pub fn is_balanced(&self) -> bool {
        (self.total_debits() - self.total_credits()).abs() < 0.01
    }

    /// Number of accounts with non-zero ending balance.
    pub fn non_zero_account_count(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| l.ending_balance.abs() > 0.005)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tb() -> TrialBalance {
        TrialBalance {
            id: PathRef("financials/trial-balances/sample-entity-2026-05-2026-05-31".into()),
            entity: PathRef("entity/sample-entity".into()),
            period: PathRef("financials/periods/sample-entity-2026-05".into()),
            as_of: IsoDate("2026-05-31".into()),
            lines: vec![
                TrialBalanceLine {
                    account: PathRef("financials/chart-of-accounts".into()),
                    account_code: Some("1200".into()),
                    debit_total: 25_000.00,
                    credit_total: 480.00,
                    ending_balance: 24_520.00,
                },
                TrialBalanceLine {
                    account: PathRef("financials/chart-of-accounts".into()),
                    account_code: Some("2010".into()),
                    debit_total: 0.0,
                    credit_total: 25_000.00,
                    ending_balance: -25_000.00,
                },
                TrialBalanceLine {
                    account: PathRef("financials/chart-of-accounts".into()),
                    account_code: Some("2200".into()),
                    debit_total: 480.00,
                    credit_total: 0.0,
                    ending_balance: 480.00,
                },
            ],
            derived_from_journal_range: Some(JournalRange {
                first_entry: PathRef("financials/journal/sample-entity/2026-05-25-001".into()),
                last_entry: PathRef("financials/journal/sample-entity/2026-05-31-007".into()),
            }),
            content_hash: "sha256:beef".into(),
            generated_at: IsoDate("2026-06-05".into()),
            note: None,
        }
    }

    #[test]
    fn line_net_activity() {
        let line = TrialBalanceLine {
            account: PathRef("financials/chart-of-accounts".into()),
            account_code: Some("1200".into()),
            debit_total: 1000.0,
            credit_total: 300.0,
            ending_balance: 700.0,
        };
        assert_eq!(line.net_activity(), 700.0);
    }

    #[test]
    fn is_balanced_for_well_formed_tb() {
        let tb = sample_tb();
        // 25000 + 0 + 480 = 25480 debits
        // 480 + 25000 + 0 = 25480 credits
        assert!(tb.is_balanced());
    }

    #[test]
    fn is_balanced_false_for_mismatched_totals() {
        let mut tb = sample_tb();
        tb.lines[0].debit_total = 24_999.0;
        assert!(!tb.is_balanced());
    }

    #[test]
    fn total_debits_and_credits_match() {
        let tb = sample_tb();
        assert_eq!(tb.total_debits(), 25_480.0);
        assert_eq!(tb.total_credits(), 25_480.0);
    }

    #[test]
    fn non_zero_account_count() {
        let tb = sample_tb();
        assert_eq!(tb.non_zero_account_count(), 3);
    }
}
