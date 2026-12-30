//! Dividend / distribution record
//!
//! GmbH: §29 GmbHG (allocation of profits) + §46 Nr. 1 GmbHG
//! (shareholder resolution required). UG: §5a Abs. 3 GmbHG mandates
//! 25% statutory reserve allocation before distribution. AG: §174
//! AktG (annual-meeting resolution).
//!
//! Delaware C-Corp: 8 Del. C. §170 (board may declare dividends out
//! of surplus or net profits). UK plc: Companies Act 2006 §830 +
//! §836 (only out of distributable profits). Treats dividends, share
//! buy-backs, capital returns, and return-of-capital uniformly.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Distribution kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DistributionKind {
    /// Cash dividend.
    CashDividend,
    /// Stock dividend / scrip.
    StockDividend,
    /// Return of capital (non-taxable distribution).
    ReturnOfCapital,
    /// Share buy-back (treasury or cancellation).
    ShareBuyback,
    /// Special / one-off dividend.
    SpecialDividend,
    /// Liquidating distribution.
    Liquidating,
    /// Interim dividend (declared mid-fiscal-year).
    InterimDividend,
    /// Profit-participation right pay-out (DE Genussrecht).
    ProfitParticipation,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DistributionStatus {
    /// Proposed by board / management.
    Proposed,
    /// Approved by shareholders / governing body.
    Approved,
    /// Record date passed, payment in flight.
    InPayment,
    /// All recipients paid.
    Paid,
    /// Reversed / unwound.
    Reversed,
    Cancelled,
}

/// Per-recipient line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DistributionLine {
    /// PathRef to shareholder / recipient.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["shareholder", "person", "entity"])))]
    pub recipient: PathRef,
    /// Number of shares / units held at the record date.
    pub units_held: f64,
    /// Gross amount before withholding (in distribution currency).
    pub gross_amount: f64,
    /// Withholding tax (e.g. DE Kapitalertragsteuer 25% + Soli 5.5%
    /// = 26.375%, US backup 24%, UK 8.75% basic for non-residents
    /// when applicable).
    pub withholding_tax: f64,
    /// Net amount paid.
    pub net_amount: f64,
    /// Whether the payment has been wired.
    pub paid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_on: Option<IsoDate>,
}

/// Dividend / distribution record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DividendDistribution {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: DistributionKind,
    pub status: DistributionStatus,
    /// PathRef to the share class affected (None = all classes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub share_class: Option<PathRef>,
    pub currency: IsoCurrency,
    /// Per-share / per-unit amount.
    pub per_unit_amount: f64,
    /// Total gross amount declared (sum of all lines' gross before
    /// withholding).
    pub total_gross: f64,
    /// Total withholding.
    pub total_withholding: f64,
    /// Total net.
    pub total_net: f64,
    /// Date the distribution was declared.
    pub declared_on: IsoDate,
    /// Record date (Stichtag) — shareholders on book at this date
    /// receive.
    pub record_date: IsoDate,
    /// Payment date (Ausschüttungstag).
    pub payment_date: IsoDate,
    /// Fiscal year the distribution is sourced from.
    pub source_fiscal_year: i32,
    /// PathRef to the approving resolution (shareholder / board
    /// minutes).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["resolution"])))]
    pub approving_resolution: PathRef,
    /// Per-recipient lines.
    pub lines: Vec<DistributionLine>,
    /// PathRef to the Kapitalertragsteuer-Anmeldung / 1099-DIV /
    /// equivalent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["tax-return", "regulatory-filing"])))]
    pub withholding_filing_ref: Option<PathRef>,
    /// Whether the §5a UG-Rücklage 25% reserve was respected (only
    /// relevant for UG / haftungsbeschränkt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ug_reserve_compliant: Option<bool>,
    pub confidentiality: Confidentiality,
}

impl DividendDistribution {
    /// Whether the lines reconcile against `total_gross` and
    /// `total_net`.
    pub fn lines_reconcile(&self) -> bool {
        let line_gross: f64 = self.lines.iter().map(|l| l.gross_amount).sum();
        let line_with: f64 = self.lines.iter().map(|l| l.withholding_tax).sum();
        let line_net: f64 = self.lines.iter().map(|l| l.net_amount).sum();
        (line_gross - self.total_gross).abs() < 0.01
            && (line_with - self.total_withholding).abs() < 0.01
            && (line_net - self.total_net).abs() < 0.01
    }

    /// Whether all recipients have been paid.
    pub fn all_recipients_paid(&self) -> bool {
        self.lines.iter().all(|l| l.paid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_distribution() -> DividendDistribution {
        DividendDistribution {
            id: PathRef("financial/distributions/2026-fy-cash".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: DistributionKind::CashDividend,
            status: DistributionStatus::Paid,
            share_class: Some(PathRef("entity/share_classes/common".into())),
            currency: IsoCurrency("EUR".into()),
            per_unit_amount: 5.0,
            total_gross: 100_000.0,
            total_withholding: 26_375.0,
            total_net: 73_625.0,
            declared_on: IsoDate("2027-04-15".into()),
            record_date: IsoDate("2027-04-30".into()),
            payment_date: IsoDate("2027-05-15".into()),
            source_fiscal_year: 2026,
            approving_resolution: PathRef("governance/decisions/0001-sample".into()),
            lines: vec![
                DistributionLine {
                    recipient: PathRef("people/team/member".into()),
                    units_held: 12_000.0,
                    gross_amount: 60_000.0,
                    withholding_tax: 15_825.0,
                    net_amount: 44_175.0,
                    paid: true,
                    paid_on: Some(IsoDate("2027-05-15".into())),
                },
                DistributionLine {
                    recipient: PathRef("entity/sample-entity".into()),
                    units_held: 8_000.0,
                    gross_amount: 40_000.0,
                    withholding_tax: 10_550.0,
                    net_amount: 29_450.0,
                    paid: true,
                    paid_on: Some(IsoDate("2027-05-15".into())),
                },
            ],
            withholding_filing_ref: Some(PathRef("financial/tax_returns/kapesta-q2-2027".into())),
            ug_reserve_compliant: Some(true),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn lines_reconcile_true() {
        let d = sample_distribution();
        assert!(d.lines_reconcile());
    }

    #[test]
    fn lines_break_when_tampered() {
        let mut d = sample_distribution();
        d.lines[0].gross_amount = 50_000.0; // mismatch
        assert!(!d.lines_reconcile());
    }

    #[test]
    fn all_recipients_paid_true() {
        let d = sample_distribution();
        assert!(d.all_recipients_paid());
    }
}
