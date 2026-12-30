//! Convertible instrument document — master terms for SAFE / Wandeldarlehen
//! / KISS / Note / Warrant
//!
//! Distinct from the existing `equity::ConvertibleInstrument` (which is a
//! per-stakeholder line item). The instrument-level document carries the
//! master terms; per-stakeholder allocations link via EquityTransaction
//! records.

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::round::ValuationRange;

/// Interest-rate range for debt-flavoured instruments (Wandeldarlehen, Note).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InterestRateRange {
    /// Minimum rate (e.g. 0.04 = 4%).
    pub min: f64,
    /// Maximum rate.
    pub max: f64,
}

/// Valuation basis for cap mechanics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ValuationBasis {
    /// Pre-money cap (older SAFE convention; founder-friendlier).
    PreMoney,
    /// Post-money cap (YC 2018+ SAFE convention; investor-clearer).
    PostMoney,
}

/// Allocation of a convertible instrument to a single investor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InstrumentAllocation {
    /// PathRef into the investor record (entity / people / legal/parties).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub investor: PathRef,
    /// Principal subscribed.
    pub principal: MonetaryAmount,
    /// Date the allocation was signed (subscription document).
    pub signed_date: IsoDate,
    /// Date funds wired to the issuer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wired_date: Option<IsoDate>,
    /// Certificate number when issued (DE typically uses notarial
    /// reference; US uses certificate numbers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate_no: Option<String>,
    /// PathRef into the EquityTransaction that recorded the issuance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub equity_transaction: Option<PathRef>,
}

/// Lifecycle status of a convertible instrument document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InstrumentStatus {
    Draft,
    Signed,
    Funded,
    Converted,
    Repaid,
    Defaulted,
    Cancelled,
}

/// Convertible-instrument document master record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConvertibleInstrumentDocument {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    /// Instrument family: `"safe"`, `"wandeldarlehen"`, `"convertible_note"`,
    /// `"kiss"`, `"warrant"`, etc. Free-form to allow rare variants.
    pub instrument_type: String,
    /// Target total raise across all allocations.
    pub target_amount: MonetaryAmount,
    pub currency: IsoCurrency,
    /// Valuation cap range (low/anchor/high triple).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valuation_cap_range: Option<ValuationRange>,
    /// Discount rate (e.g. 0.20 = 20% off the priced round).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_rate: Option<f64>,
    /// Interest rate range for debt-flavoured instruments
    /// (Wandeldarlehen, Note).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interest_rate_range: Option<InterestRateRange>,
    /// Most-Favoured-Nation clause (rare for SAFE; common for Notes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mfn: Option<bool>,
    /// Pro-rata rights in the next priced round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pro_rata_rights: Option<bool>,
    /// Pre-money vs post-money cap basis.
    pub valuation_basis: ValuationBasis,
    /// Maturity months for debt-flavoured instruments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_months: Option<i32>,
    /// Free-form conversion-trigger description (qualified financing,
    /// acquisition, IPO).
    pub conversion_trigger: String,
    pub governing_law: IsoCountry,
    pub jurisdiction: IsoCountry,
    /// Notary required at instrument signing (`true` for DE Wandeldarlehen
    /// with conversion to GmbH equity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notary_required_at_signing: Option<bool>,
    /// Notary required at conversion event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notary_required_at_conversion: Option<bool>,
    /// PathRef into a `legal/templates/<slug>` template the instrument was
    /// drafted from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub template_ref: Option<PathRef>,
    /// Parent Round.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["round"])))]
    pub round_ref: PathRef,
    /// Per-investor allocations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allocations: Vec<InstrumentAllocation>,
    pub status: InstrumentStatus,
    /// PathRef into the governing Gesellschafterbeschluss / shareholder
    /// resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["resolution"])))]
    pub governing_resolution: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ConvertibleInstrumentDocument {
    /// Sum of all allocated principal.
    pub fn allocated_total(&self) -> f64 {
        self.allocations.iter().map(|a| a.principal.amount).sum()
    }

    /// Sum of allocations that have wired (have wired_date set).
    pub fn wired_total(&self) -> f64 {
        self.allocations
            .iter()
            .filter(|a| a.wired_date.is_some())
            .map(|a| a.principal.amount)
            .sum()
    }

    /// Whether the allocation total is within ±0.01 of the target.
    pub fn fully_subscribed(&self) -> bool {
        (self.allocated_total() - self.target_amount.amount).abs() < 0.01
    }

    /// Whether this is a debt-flavoured instrument (carries interest +
    /// maturity).
    pub fn is_debt_flavoured(&self) -> bool {
        self.interest_rate_range.is_some() && self.maturity_months.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_doc() -> ConvertibleInstrumentDocument {
        ConvertibleInstrumentDocument {
            id: PathRef("entity/equity/convertibles/wandeldarlehen-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Pre-Seed Wandeldarlehen 2026".into(),
            instrument_type: "wandeldarlehen".into(),
            target_amount: MonetaryAmount {
                amount: 2_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            currency: IsoCurrency("EUR".into()),
            valuation_cap_range: Some(ValuationRange {
                low: MonetaryAmount {
                    amount: 12_000_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
                anchor: MonetaryAmount {
                    amount: 16_500_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
                high: MonetaryAmount {
                    amount: 20_000_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
            }),
            discount_rate: Some(0.20),
            interest_rate_range: Some(InterestRateRange {
                min: 0.04,
                max: 0.08,
            }),
            mfn: Some(true),
            pro_rata_rights: Some(true),
            valuation_basis: ValuationBasis::PreMoney,
            maturity_months: Some(36),
            conversion_trigger: "Qualified financing ≥ €5M, or maturity, whichever earlier".into(),
            governing_law: IsoCountry("DE".into()),
            jurisdiction: IsoCountry("DE".into()),
            notary_required_at_signing: Some(false),
            notary_required_at_conversion: Some(true),
            template_ref: Some(PathRef("legal/templates/wandeldarlehen-de".into())),
            round_ref: PathRef("entity/equity/rounds/pre-seed-2026".into()),
            allocations: vec![InstrumentAllocation {
                investor: PathRef("entity/equity/investors/fund-a".into()),
                principal: MonetaryAmount {
                    amount: 500_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
                signed_date: IsoDate("2026-06-15".into()),
                wired_date: None,
                certificate_no: None,
                equity_transaction: None,
            }],
            status: InstrumentStatus::Signed,
            governing_resolution: None,
            note: None,
        }
    }

    #[test]
    fn allocated_and_wired_totals() {
        let mut d = sample_doc();
        assert_eq!(d.allocated_total(), 500_000.0);
        assert_eq!(d.wired_total(), 0.0);
        assert!(!d.fully_subscribed());

        d.allocations[0].wired_date = Some(IsoDate("2026-07-01".into()));
        assert_eq!(d.wired_total(), 500_000.0);
    }

    #[test]
    fn fully_subscribed_when_allocations_match_target() {
        let mut d = sample_doc();
        d.allocations.push(InstrumentAllocation {
            investor: PathRef("entity/equity/investors/co-investor".into()),
            principal: MonetaryAmount {
                amount: 1_500_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            signed_date: IsoDate("2026-06-20".into()),
            wired_date: None,
            certificate_no: None,
            equity_transaction: None,
        });
        assert_eq!(d.allocated_total(), 2_000_000.0);
        assert!(d.fully_subscribed());
    }

    #[test]
    fn is_debt_flavoured_for_wandeldarlehen() {
        let d = sample_doc();
        assert!(d.is_debt_flavoured());
    }

    #[test]
    fn is_debt_flavoured_false_for_safe() {
        let mut d = sample_doc();
        d.instrument_type = "safe".into();
        d.interest_rate_range = None;
        d.maturity_months = None;
        assert!(!d.is_debt_flavoured());
    }
}
