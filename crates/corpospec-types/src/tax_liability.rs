//! Tax liability accrual
//!
//! Distinct from tax_return.rs (the filed artefact). This pillar
//! records the period-end **accrued** liability per IAS 12 (Income
//! Taxes) / ASC 740 (Income Taxes) — current tax payable + deferred
//! tax assets/liabilities. Tracked monthly during close so the
//! balance-sheet reconciles before the formal return is filed.

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::tax_return::TaxKind;

/// Tax bucket per IAS 12 / ASC 740.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TaxBucket {
    /// Current (payable within 12 months).
    Current,
    /// Deferred tax liability (future tax payable from temp diff).
    DeferredLiability,
    /// Deferred tax asset (future tax saving from temp diff).
    DeferredAsset,
    /// Uncertain tax position (FIN 48 / IFRIC 23 reserve).
    UncertainPosition,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LiabilityStatus {
    /// Estimated (pre-close).
    Estimated,
    /// Accrued (post-close monthly).
    Accrued,
    /// Provisionally paid (Vorauszahlung).
    PartiallyPaid,
    /// Fully paid.
    Paid,
    /// Settled (assessment vs accrual reconciled).
    Settled,
    /// Refund expected / received.
    Refunded,
}

/// Tax-liability record (per period × jurisdiction × kind).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxLiability {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub jurisdiction: IsoCountry,
    pub tax_kind: TaxKind,
    pub bucket: TaxBucket,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub status: LiabilityStatus,
    pub currency: IsoCurrency,
    /// Accrued amount at period end.
    pub accrued_amount: f64,
    /// Pre-payments / withholding credits.
    pub prepayments: f64,
    /// Cash paid against this period.
    pub paid_amount: f64,
    /// Net outstanding balance (accrued − prepayments − paid).
    pub outstanding_balance: f64,
    /// Effective tax rate pct (computed).
    pub effective_rate_pct: f64,
    /// Recognised in the GL on this date.
    pub recognised_on: IsoDate,
    /// PathRef to the matching tax_return.rs record (when filed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["tax-return"])))]
    pub tax_return_ref: Option<PathRef>,
    /// PathRef to the GL journal recognising the accrual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub journal_ref: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
}

impl TaxLiability {
    /// Whether outstanding_balance reconciles against the inputs.
    pub fn reconciles(&self) -> bool {
        let computed = self.accrued_amount - self.prepayments - self.paid_amount;
        (computed - self.outstanding_balance).abs() < 0.01
    }

    /// Whether the liability is fully settled.
    pub fn is_settled(&self) -> bool {
        matches!(
            self.status,
            LiabilityStatus::Paid | LiabilityStatus::Settled
        ) && self.outstanding_balance.abs() < 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_liability() -> TaxLiability {
        TaxLiability {
            id: PathRef("financial/tax_liabilities/de-kst-2026-q2".into()),
            entity: PathRef("entity/sample-entity".into()),
            jurisdiction: IsoCountry("DE".into()),
            tax_kind: TaxKind::DeKoerperschaftsteuer,
            bucket: TaxBucket::Current,
            period_start: IsoDate("2026-04-01".into()),
            period_end: IsoDate("2026-06-30".into()),
            status: LiabilityStatus::Accrued,
            currency: IsoCurrency("EUR".into()),
            accrued_amount: 9_500.0,
            prepayments: 7_000.0,
            paid_amount: 0.0,
            outstanding_balance: 2_500.0,
            effective_rate_pct: 15.825,
            recognised_on: IsoDate("2026-06-30".into()),
            tax_return_ref: None,
            journal_ref: Some(PathRef("financial/journals/2026-06-close".into())),
            owner: PathRef("people/team/cfo".into()),
        }
    }

    #[test]
    fn reconciles_true_when_balance_matches() {
        let l = sample_liability();
        assert!(l.reconciles());
    }

    #[test]
    fn reconciles_false_when_balance_inconsistent() {
        let mut l = sample_liability();
        l.outstanding_balance = 999.0; // mismatch
        assert!(!l.reconciles());
    }

    #[test]
    fn is_settled_true_only_when_paid_and_balanced() {
        let mut l = sample_liability();
        l.status = LiabilityStatus::Paid;
        l.paid_amount = 2_500.0;
        l.outstanding_balance = 0.0;
        assert!(l.is_settled());
    }

    #[test]
    fn is_settled_false_when_outstanding() {
        let l = sample_liability();
        assert!(!l.is_settled());
    }
}
