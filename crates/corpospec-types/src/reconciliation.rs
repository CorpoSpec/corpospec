//! Reconciliation of bank balances against the accounting ledger.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Kind of reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReconKind {
    Bank,
    Ar,
    Ap,
    Intercompany,
    Payroll,
    Tax,
    Inventory,
}

/// Item-level classification of a reconciling item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReconcilingItemKind {
    /// Timing difference (in-transit, GR/IR, etc.).
    Timing,
    /// Posting error requiring correction.
    Error,
    /// Item not yet recorded in books.
    Unrecorded,
    /// Foreign-exchange revaluation difference.
    Fx,
    /// Other / explanatory.
    Other,
}

/// One reconciling line item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReconcilingItem {
    pub description: String,
    pub amount: f64,
    pub kind: ReconcilingItemKind,
    /// Target action — e.g. "post correcting JE in May", "follow up with
    /// vendor", "await bank settlement".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_action: Option<String>,
    /// PathRef into a JournalEntry that resolves this item, when posted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub resolving_entry: Option<PathRef>,
}

/// Outer reconciliation status (overall workflow stage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReconcStatus {
    /// Open — variance not yet cleared.
    Open,
    /// Cleared — variance reconciled to zero or to a documented residual.
    Cleared,
    /// Escalated — variance requires management attention.
    Escalated,
}

/// Reconciliation record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Reconciliation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: ReconKind,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["accounting-period"])))]
    pub period: PathRef,
    pub as_of: IsoDate,
    /// Per-GL expected balance (the company's books).
    pub expected_balance: MonetaryAmount,
    /// Per-external-statement actual balance (bank / vendor / tax
    /// authority).
    pub actual_balance: MonetaryAmount,
    /// Computed variance (`actual - expected`).
    pub variance: MonetaryAmount,
    /// Reconciling line items that explain the variance.
    pub reconciling_items: Vec<ReconcilingItem>,
    pub status: ReconcStatus,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub prepared_by: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub reviewed_by: Option<PathRef>,
    pub prepared_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_at: Option<IsoDate>,
    /// Statement PDFs, screenshots — typically PathRefs into encrypted
    /// document storage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Reconciliation {
    /// Sum of reconciling-item amounts (signed; should equal variance for
    /// a well-formed reconciliation).
    pub fn reconciling_total(&self) -> f64 {
        self.reconciling_items.iter().map(|r| r.amount).sum()
    }

    /// Whether the reconciling items fully explain the variance within
    /// 0.01 tolerance.
    pub fn fully_explains_variance(&self) -> bool {
        (self.reconciling_total() - self.variance.amount).abs() < 0.01
    }

    /// Whether the reconciliation has been reviewed (4-eye check).
    pub fn is_reviewed(&self) -> bool {
        self.reviewed_by.is_some() && self.reviewed_at.is_some()
    }

    /// Whether the reconciliation can move to "cleared" (variance fully
    /// explained AND reviewed).
    pub fn can_clear(&self) -> bool {
        self.fully_explains_variance() && self.is_reviewed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_reconciliation() -> Reconciliation {
        Reconciliation {
            id: PathRef("financials/reconciliations/sample-entity/bank-2026-05".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: ReconKind::Bank,
            period: PathRef("financials/periods/sample-entity-2026-05".into()),
            as_of: IsoDate("2026-05-31".into()),
            expected_balance: MonetaryAmount {
                amount: 24_520.00,
                currency: IsoCurrency("EUR".into()),
            },
            actual_balance: MonetaryAmount {
                amount: 24_620.00,
                currency: IsoCurrency("EUR".into()),
            },
            variance: MonetaryAmount {
                amount: 100.00,
                currency: IsoCurrency("EUR".into()),
            },
            reconciling_items: vec![ReconcilingItem {
                description: "Bank interest credited 2026-05-31, posting expected June 1".into(),
                amount: 100.00,
                kind: ReconcilingItemKind::Timing,
                target_action: Some("Post interest JE on 2026-06-01".into()),
                resolving_entry: None,
            }],
            status: ReconcStatus::Open,
            prepared_by: PathRef("people/team/member".into()),
            reviewed_by: None,
            prepared_at: IsoDate("2026-06-03".into()),
            reviewed_at: None,
            evidence: vec![],
            note: None,
        }
    }

    #[test]
    fn fully_explains_variance_true_for_well_formed() {
        let r = sample_reconciliation();
        assert!(r.fully_explains_variance());
    }

    #[test]
    fn fully_explains_variance_false_when_items_short() {
        let mut r = sample_reconciliation();
        r.reconciling_items[0].amount = 50.0; // explains 50 of 100
        assert!(!r.fully_explains_variance());
    }

    #[test]
    fn is_reviewed_false_without_reviewer() {
        let r = sample_reconciliation();
        assert!(!r.is_reviewed());
        assert!(!r.can_clear());
    }

    #[test]
    fn can_clear_true_when_reviewed_and_explained() {
        let mut r = sample_reconciliation();
        r.reviewed_by = Some(PathRef("people/team/member".into()));
        r.reviewed_at = Some(IsoDate("2026-06-04".into()));
        assert!(r.is_reviewed());
        assert!(r.can_clear());
    }

    #[test]
    fn reconciling_total_matches_items() {
        let r = sample_reconciliation();
        assert_eq!(r.reconciling_total(), 100.0);
    }
}
