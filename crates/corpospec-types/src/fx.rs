//! FX rate table + policy + exposure
//!
//! Replaces the scalar `FxReference.usd_eur_rate` with a typed time
//! series sourced from a declared authority (ECB / Fed / customs /
//! manual). IAS 21 + IFRS 9 + ASC 815 hedging classification + policy
//! thresholds + per-currency exposure measurement.

use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// FxRateTable
// ---------------------------------------------------------------------------

/// Source authority for FX rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FxSource {
    /// European Central Bank Euro Foreign Exchange Reference Rates
    /// (daily ~14:15 CET).
    Ecb,
    /// US Federal Reserve H.10 release.
    FedH10,
    /// Bank of England daily rates.
    Boe,
    /// Swiss National Bank.
    Snb,
    /// German customs (Bundesfinanzministerium Monatsumrechnungskurse).
    CustomsDe,
    /// US customs (CBP daily rates).
    CustomsUs,
    /// Adopter-provided custom source (with attribution in `note`).
    Custom,
}

/// Direct vs indirect quote basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum QuoteBasis {
    /// 1 base = X foreign (ECB convention: 1 EUR = X USD).
    Direct,
    /// 1 foreign = X base (Fed convention for some pairs).
    Indirect,
}

/// Rate-type classification within a feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RateType {
    Mid,
    Bid,
    Ask,
    /// Authority "reference" rate (ECB / Fed reference fixing).
    Reference,
}

/// One date-indexed rate observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxRate {
    pub date: IsoDate,
    pub currency: IsoCurrency,
    pub rate: f64,
    pub rate_type: RateType,
}

/// FX rate table — time series of rates from a single source for a
/// single base currency. Replaces scalar `FxReference.usd_eur_rate`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxRateTable {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub base_currency: IsoCurrency,
    pub source: FxSource,
    pub quote_basis: QuoteBasis,
    pub rates: Vec<FxRate>,
    /// Next scheduled refresh date for automated CI refresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_refresh_due: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl FxRateTable {
    /// Latest rate for a target currency, or None if the table carries
    /// no observations for that currency. ISO date lexicographic
    /// comparison handles the "most recent" semantics.
    pub fn latest_for(&self, target: &IsoCurrency) -> Option<&FxRate> {
        self.rates
            .iter()
            .filter(|r| &r.currency == target)
            .fold(None, |acc: Option<&FxRate>, r| match acc {
                Some(prev) if prev.date.0.as_str() >= r.date.0.as_str() => Some(prev),
                _ => Some(r),
            })
    }

    /// Rate observed at or on a specific date (or the closest earlier
    /// observation when the exact date is missing).
    pub fn rate_at(&self, target: &IsoCurrency, on: &IsoDate) -> Option<&FxRate> {
        self.rates
            .iter()
            .filter(|r| &r.currency == target && r.date.0.as_str() <= on.0.as_str())
            .fold(None, |acc: Option<&FxRate>, r| match acc {
                Some(prev) if prev.date.0.as_str() >= r.date.0.as_str() => Some(prev),
                _ => Some(r),
            })
    }

    /// Whether the next refresh deadline has passed (for CI staleness
    /// check).
    pub fn is_stale(&self, today: &IsoDate) -> bool {
        match &self.next_refresh_due {
            Some(due) => today.0.as_str() > due.0.as_str(),
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------
// FxPolicy
// ---------------------------------------------------------------------------

/// Approved hedging-instrument variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HedgingInstrument {
    Forward,
    /// Non-deliverable forward (offshore currencies).
    Ndf,
    Option,
    Collar,
    Swap,
    /// No derivatives; rely on natural-hedge offsets (matched-currency
    /// inflows and outflows).
    NaturalHedgeOnly,
}

/// Cadence at which non-functional balances are revalued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RevaluationCadence {
    Monthly,
    Quarterly,
    Annual,
}

/// Treasury FX policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxPolicy {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Net exposure above this percentage of revenue triggers hedging.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hedge_threshold_pct_of_revenue: Option<f64>,
    pub instruments_allowed: Vec<HedgingInstrument>,
    pub tenor_max_months: i32,
    /// Minimum counterparty credit rating (e.g. `"A-"` per S&P).
    pub counterparty_credit_min: String,
    /// PathRefs into approving people / governance bodies.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role", "board", "board-committee"])))]
    pub approval_authority: Vec<PathRef>,
    pub revaluation_cadence: RevaluationCadence,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["fx-policy"])))]
    pub superseded_by: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// FxExposure
// ---------------------------------------------------------------------------

/// IFRS 9 hedge classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Ifrs9Classification {
    /// Hedge of fair-value changes on a recognised asset / liability.
    FairValueHedge,
    /// Hedge of cash-flow variability on a forecast transaction.
    CashFlowHedge,
    /// Hedge of net investment in a foreign operation.
    NetInvestmentHedge,
    /// Derivative not designated as a hedge (mark-to-market through
    /// profit / loss).
    NoDesignation,
}

/// Currency pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CurrencyPair {
    pub from: IsoCurrency,
    pub to: IsoCurrency,
}

/// Active derivative hedge instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxDerivative {
    pub instrument: HedgingInstrument,
    pub notional: MonetaryAmount,
    pub currency_pair: CurrencyPair,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike_rate: Option<f64>,
    pub trade_date: IsoDate,
    pub settlement_date: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub counterparty: PathRef,
    /// PathRef into the ISDA Master Agreement when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub isda_master: Option<PathRef>,
    pub mark_to_market: MonetaryAmount,
}

/// FX exposure measurement record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxExposure {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub as_of: IsoDate,
    pub currency_pair: CurrencyPair,
    pub gross_exposure: MonetaryAmount,
    pub net_exposure: MonetaryAmount,
    pub hedged_amount: MonetaryAmount,
    pub unhedged_amount: MonetaryAmount,
    /// 95% one-day Value-at-Risk on the unhedged exposure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub var_95: Option<MonetaryAmount>,
    /// Cumulative FX P&L for the reporting period.
    pub pl_to_date: MonetaryAmount,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub derivatives: Vec<FxDerivative>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ifrs9_classification: Option<Ifrs9Classification>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl FxExposure {
    /// Whether `hedged + unhedged == net` within tolerance.
    pub fn hedge_partition_reconciles(&self) -> bool {
        let sum = self.hedged_amount.amount + self.unhedged_amount.amount;
        (sum - self.net_exposure.amount).abs() < 0.01
    }

    /// Hedge ratio (hedged / net), or None for zero net.
    pub fn hedge_ratio(&self) -> Option<f64> {
        if self.net_exposure.amount.abs() < 0.005 {
            None
        } else {
            Some(self.hedged_amount.amount / self.net_exposure.amount)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_table() -> FxRateTable {
        FxRateTable {
            id: PathRef("financials/fx/ecb-eur".into()),
            base_currency: IsoCurrency("EUR".into()),
            source: FxSource::Ecb,
            quote_basis: QuoteBasis::Direct,
            rates: vec![
                FxRate {
                    date: IsoDate("2026-05-25".into()),
                    currency: IsoCurrency("USD".into()),
                    rate: 1.08,
                    rate_type: RateType::Reference,
                },
                FxRate {
                    date: IsoDate("2026-05-26".into()),
                    currency: IsoCurrency("USD".into()),
                    rate: 1.085,
                    rate_type: RateType::Reference,
                },
                FxRate {
                    date: IsoDate("2026-05-25".into()),
                    currency: IsoCurrency("GBP".into()),
                    rate: 0.86,
                    rate_type: RateType::Reference,
                },
            ],
            next_refresh_due: Some(IsoDate("2026-05-29".into())),
            note: None,
        }
    }

    #[test]
    fn latest_for_picks_most_recent() {
        let t = sample_table();
        let latest = t.latest_for(&IsoCurrency("USD".into())).unwrap();
        assert_eq!(latest.date.0, "2026-05-26");
        assert_eq!(latest.rate, 1.085);
    }

    #[test]
    fn latest_for_missing_currency_returns_none() {
        let t = sample_table();
        assert!(t.latest_for(&IsoCurrency("JPY".into())).is_none());
    }

    #[test]
    fn rate_at_picks_at_or_before_target_date() {
        let t = sample_table();
        let r = t
            .rate_at(&IsoCurrency("USD".into()), &IsoDate("2026-05-25".into()))
            .unwrap();
        assert_eq!(r.rate, 1.08);

        // Future date — picks latest available.
        let r2 = t
            .rate_at(&IsoCurrency("USD".into()), &IsoDate("2026-06-15".into()))
            .unwrap();
        assert_eq!(r2.rate, 1.085);

        // Date before any observation — returns None.
        assert!(
            t.rate_at(&IsoCurrency("USD".into()), &IsoDate("2026-05-20".into()))
                .is_none()
        );
    }

    #[test]
    fn is_stale_when_today_past_refresh() {
        let t = sample_table();
        assert!(!t.is_stale(&IsoDate("2026-05-28".into())));
        assert!(t.is_stale(&IsoDate("2026-05-30".into())));
    }

    #[test]
    fn fx_exposure_hedge_partition() {
        let e = FxExposure {
            id: PathRef("financials/fx-exposures/usd-2026-12-31".into()),
            entity: PathRef("entity/sample-entity".into()),
            as_of: IsoDate("2026-12-31".into()),
            currency_pair: CurrencyPair {
                from: IsoCurrency("USD".into()),
                to: IsoCurrency("EUR".into()),
            },
            gross_exposure: MonetaryAmount {
                amount: 1_000_000.0,
                currency: IsoCurrency("USD".into()),
            },
            net_exposure: MonetaryAmount {
                amount: 800_000.0,
                currency: IsoCurrency("USD".into()),
            },
            hedged_amount: MonetaryAmount {
                amount: 500_000.0,
                currency: IsoCurrency("USD".into()),
            },
            unhedged_amount: MonetaryAmount {
                amount: 300_000.0,
                currency: IsoCurrency("USD".into()),
            },
            var_95: None,
            pl_to_date: MonetaryAmount {
                amount: 12_345.67,
                currency: IsoCurrency("EUR".into()),
            },
            derivatives: vec![],
            ifrs9_classification: Some(Ifrs9Classification::CashFlowHedge),
            note: None,
        };
        assert!(e.hedge_partition_reconciles());
        assert_eq!(e.hedge_ratio(), Some(0.625));
    }
}
