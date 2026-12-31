//! Cash position snapshot
//!
//! Use account keys and dated exchange rates to roll account balances up
//! by currency. An explicit trial balance connects cash classifications to
//! closing ledger balances for the same reporting date and entity.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Classification of cash held in an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CashClassification {
    Operating,
    Restricted,
    Escrow,
    TaxReserve,
    Investment,
    Collateral,
}

/// One-line balance for a single bank account in the position snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AccountBalance {
    /// PathRef into a BankAccount record.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bank-account"])))]
    pub account_ref: PathRef,
    /// Key of the referenced registry account. Legacy imports can omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 128)))]
    pub account_key: Option<String>,
    pub ledger_currency: IsoCurrency,
    pub ledger_balance: f64,
    pub reporting_currency: IsoCurrency,
    pub fx_rate: f64,
    /// PathRef into the FxRateTable entry that sourced the rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["fx-rate-table"])))]
    pub fx_rate_source: Option<PathRef>,
    pub reporting_balance: f64,
    pub classification: CashClassification,
}

/// Per-currency total for the snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CurrencyTotal {
    pub currency: IsoCurrency,
    pub amount: f64,
}

/// Liquidity ratios snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LiquidityRatios {
    pub quick_ratio: f64,
    pub current_ratio: f64,
    pub cash_ratio: f64,
}

/// Cash position snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CashPosition {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub as_of: IsoDate,
    /// Closing trial balance for checking cash by classification at this date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["trial-balance"])))]
    pub trial_balance: Option<PathRef>,
    /// Refined intraday instant when applicable (for intraday treasury
    /// reporting).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_instant: Option<IsoDate>,
    pub reporting_currency: IsoCurrency,
    pub balances: Vec<AccountBalance>,
    pub total_by_currency: Vec<CurrencyTotal>,
    pub total_reporting_currency: MonetaryAmount,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_cash_policy_floor: Option<MonetaryAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liquidity_ratios: Option<LiquidityRatios>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restricted_cash_total: Option<MonetaryAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runway_months_at_position: Option<f64>,
    /// PathRefs into BDR 0066 journal entries since the previous
    /// snapshot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub journal_entries: Vec<PathRef>,
    pub content_hash: String,
    pub generated_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl CashPosition {
    /// Whether per-currency totals sum to the reporting-currency total
    /// (each currency converted at its `fx_rate`) within 0.01 tolerance.
    pub fn balances_reconcile(&self) -> bool {
        let reporting_sum: f64 = self.balances.iter().map(|b| b.reporting_balance).sum();
        (reporting_sum - self.total_reporting_currency.amount).abs() < 0.01
    }

    /// Whether the position is above the minimum-cash floor.
    pub fn above_floor(&self) -> Option<bool> {
        self.minimum_cash_policy_floor
            .as_ref()
            .map(|f| self.total_reporting_currency.amount >= f.amount)
    }

    /// Count of accounts in restricted classifications.
    pub fn restricted_account_count(&self) -> usize {
        self.balances
            .iter()
            .filter(|b| {
                matches!(
                    b.classification,
                    CashClassification::Restricted
                        | CashClassification::Escrow
                        | CashClassification::TaxReserve
                        | CashClassification::Collateral
                )
            })
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cash_position_roundtrip_and_helpers() {
        let p = CashPosition {
            id: PathRef("financials/cash-positions/sample-entity-2026-05-25".into()),
            entity: PathRef("entity/sample-entity".into()),
            trial_balance: None,
            as_of: IsoDate("2026-05-25".into()),
            as_of_instant: None,
            reporting_currency: IsoCurrency("EUR".into()),
            balances: vec![
                AccountBalance {
                    account_key: None,
                    account_ref: PathRef("integrations/assets/demo-eur-account".into()),
                    ledger_currency: IsoCurrency("EUR".into()),
                    ledger_balance: 20_000.0,
                    reporting_currency: IsoCurrency("EUR".into()),
                    fx_rate: 1.0,
                    fx_rate_source: None,
                    reporting_balance: 20_000.0,
                    classification: CashClassification::Operating,
                },
                AccountBalance {
                    account_key: None,
                    account_ref: PathRef("integrations/assets/demo-usd-account".into()),
                    ledger_currency: IsoCurrency("USD".into()),
                    ledger_balance: 5_400.0,
                    reporting_currency: IsoCurrency("EUR".into()),
                    fx_rate: 1.08,
                    fx_rate_source: Some(PathRef("financials/fx/ecb-eur".into())),
                    reporting_balance: 5_000.0,
                    classification: CashClassification::Operating,
                },
                AccountBalance {
                    account_key: None,
                    account_ref: PathRef("integrations/assets/demo-tax-reserve".into()),
                    ledger_currency: IsoCurrency("EUR".into()),
                    ledger_balance: 4_520.0,
                    reporting_currency: IsoCurrency("EUR".into()),
                    fx_rate: 1.0,
                    fx_rate_source: None,
                    reporting_balance: 4_520.0,
                    classification: CashClassification::TaxReserve,
                },
            ],
            total_by_currency: vec![
                CurrencyTotal {
                    currency: IsoCurrency("EUR".into()),
                    amount: 24_520.0,
                },
                CurrencyTotal {
                    currency: IsoCurrency("USD".into()),
                    amount: 5_400.0,
                },
            ],
            total_reporting_currency: MonetaryAmount {
                amount: 29_520.0,
                currency: IsoCurrency("EUR".into()),
            },
            minimum_cash_policy_floor: Some(MonetaryAmount {
                amount: 15_000.0,
                currency: IsoCurrency("EUR".into()),
            }),
            liquidity_ratios: None,
            restricted_cash_total: Some(MonetaryAmount {
                amount: 4_520.0,
                currency: IsoCurrency("EUR".into()),
            }),
            runway_months_at_position: Some(5.3),
            journal_entries: vec![],
            content_hash: "sha256:cafe".into(),
            generated_at: IsoDate("2026-05-26".into()),
            note: None,
        };
        assert!(p.balances_reconcile());
        assert_eq!(p.above_floor(), Some(true));
        assert_eq!(p.restricted_account_count(), 1);
        let json = serde_json::to_string(&p).unwrap();
        let parsed: CashPosition = serde_json::from_str(&json).unwrap();
        assert_eq!(p, parsed);
    }
}
