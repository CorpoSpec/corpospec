//! Debt + covenant — IFRS 9 / ASC 470 / LMA standards.
//!
//! Captures term loans, revolvers, venture debt, Sample Bank/EXIST grants,
//! shareholder loans, founder loans, factoring, mezzanine, and the
//! debt-phase of convertibles. Covenants tie back to MetricDefinition
//! refs for ongoing testing.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Debt instrument kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DebtInstrument {
    TermLoan,
    Revolver,
    VentureDebt,
    /// US Small Business Administration loan.
    Sba,
    /// DE KfW programme loan.
    Kfw,
    /// DE EXIST start-up grant (often debt-flavoured when repayable).
    Exist,
    ShareholderLoan,
    FounderLoan,
    Factoring,
    /// Debt phase of a convertible (pre-conversion).
    ConvertibleLoanDebtPhase,
    Mezzanine,
    Bond,
    Other,
}

/// Floating-rate index reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RateIndex {
    /// E.g. `"€STR"`, `"SOFR"`, `"SONIA"`, `"EURIBOR-3M"`.
    pub name: String,
    /// Spread over the index in basis points.
    pub spread_bps: i32,
}

/// Fixed or floating rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InterestRate {
    /// Base rate (e.g. 0.04 = 4%). For floating rates, this is the
    /// index reference rate; for fixed, the contractual rate.
    pub base: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread_bps: Option<i32>,
    #[serde(rename = "type")]
    pub kind: InterestRateKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<RateIndex>,
}

/// Fixed vs floating discriminator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InterestRateKind {
    Fixed,
    Floating,
}

/// Amortisation pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DebtPaymentFrequency {
    Monthly,
    Quarterly,
    SemiAnnual,
    Annual,
    Bullet,
    /// French (interest+principal level payment).
    AmortisingFrench,
    /// German (level principal, decreasing interest).
    AmortisingGerman,
}

/// One scheduled payment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ScheduledPayment {
    pub due_date: IsoDate,
    pub principal: f64,
    pub interest: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_date: Option<IsoDate>,
}

/// Payment schedule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PaymentSchedule {
    pub frequency: DebtPaymentFrequency,
    pub payments: Vec<ScheduledPayment>,
}

/// Collateral securing the debt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Collateral {
    pub kind: String,
    /// PathRef into the pledged asset (FixedAsset / CashPosition).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["fixed-asset", "cash-position"])))]
    pub asset_ref: PathRef,
    pub value: MonetaryAmount,
}

/// Subordination rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubordinationRank {
    Senior,
    Junior,
    Mezzanine,
    Equity,
}

/// Subordination terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Subordination {
    pub rank: SubordinationRank,
    /// PathRefs into senior debt instruments this is subordinated to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["debt"])))]
    pub subordinated_to: Vec<PathRef>,
}

/// Prepayment terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PrepaymentTerms {
    pub allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_bps: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lockout_period_months: Option<i32>,
}

/// IFRS 9 financial-instrument classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Ifrs9DebtClass {
    AmortisedCost,
    Fvtoci,
    Fvtpl,
}

/// Debt lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DebtStatus {
    CommittedNotDrawn,
    Outstanding,
    InDefault,
    Repaid,
    Restructured,
    Forgiven,
}

/// Debt instrument and its financing terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Debt {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub instrument_type: DebtInstrument,
    pub principal: MonetaryAmount,
    pub outstanding: MonetaryAmount,
    pub currency: IsoCurrency,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub lender: PathRef,
    pub origination_date: IsoDate,
    pub maturity_date: IsoDate,
    pub interest_rate: InterestRate,
    pub payment_schedule: PaymentSchedule,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collateral: Option<Collateral>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subordination: Option<Subordination>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepayment_terms: Option<PrepaymentTerms>,
    pub governing_law: IsoCountry,
    /// PathRef into `legal/contracts/<slug>` for the loan agreement.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub agreement_ref: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ifrs9_classification: Option<Ifrs9DebtClass>,
    pub status: DebtStatus,
    /// Reference to the convertible instrument document when the debt
    /// represents the debt phase of a convertible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["convertible-instrument-doc"])))]
    pub convertible_doc_ref: Option<PathRef>,
    /// PathRefs into covenant records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["debt"])))]
    pub covenants: Vec<PathRef>,
}

impl Debt {
    /// Whether the loan is in an active outstanding state.
    pub fn is_outstanding(&self) -> bool {
        matches!(self.status, DebtStatus::Outstanding | DebtStatus::InDefault)
    }

    /// Whether scheduled-payment principal sums to the original
    /// principal within tolerance.
    pub fn schedule_reconciles_to_principal(&self) -> bool {
        let scheduled: f64 = self
            .payment_schedule
            .payments
            .iter()
            .map(|p| p.principal)
            .sum();
        (scheduled - self.principal.amount).abs() < 0.01
    }
}

// ---------------------------------------------------------------------------
// Covenant
// ---------------------------------------------------------------------------

/// Covenant kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CovenantType {
    Financial,
    Affirmative,
    Negative,
    Reporting,
}

/// Threshold comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOp {
    Gte,
    Lte,
    Eq,
    Gt,
    Lt,
    Neq,
}

/// Test frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TestFrequency {
    Continuous,
    Monthly,
    Quarterly,
    Annual,
    EventDriven,
}

/// Test result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CovenantTestResult {
    Passed,
    Breached,
    Waived,
    Cured,
}

/// Waiver record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WaiverRecord {
    pub date: IsoDate,
    pub period_waived: String,
    pub conditions: Option<String>,
    /// PathRef into the waiver document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

/// Covenant record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Covenant {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["debt"])))]
    pub debt_ref: PathRef,
    #[serde(rename = "type")]
    pub kind: CovenantType,
    pub description: String,
    /// PathRef into a MetricDefinition (financial covenants only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric_ref: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<ComparisonOp>,
    pub test_frequency: TestFrequency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cure_period_days: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_test_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_test_result: Option<CovenantTestResult>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breach_consequences: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiver_history: Vec<WaiverRecord>,
}

impl Covenant {
    /// Whether the covenant is in breach (most recent test result).
    pub fn is_breached(&self) -> bool {
        matches!(self.last_test_result, Some(CovenantTestResult::Breached))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debt_roundtrip_and_schedule_reconciles() {
        let d = Debt {
            id: PathRef("financials/debt/sample-entity-bank-a-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Sample Bank Startgeld 2026".into(),
            instrument_type: DebtInstrument::Kfw,
            principal: MonetaryAmount {
                amount: 100_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            outstanding: MonetaryAmount {
                amount: 100_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            currency: IsoCurrency("EUR".into()),
            lender: PathRef("legal/parties/bank-a".into()),
            origination_date: IsoDate("2026-07-01".into()),
            maturity_date: IsoDate("2031-07-01".into()),
            interest_rate: InterestRate {
                base: 0.04,
                spread_bps: None,
                kind: InterestRateKind::Fixed,
                index: None,
            },
            payment_schedule: PaymentSchedule {
                frequency: DebtPaymentFrequency::Annual,
                payments: vec![
                    ScheduledPayment {
                        due_date: IsoDate("2027-07-01".into()),
                        principal: 20_000.0,
                        interest: 4_000.0,
                        paid_date: None,
                    },
                    ScheduledPayment {
                        due_date: IsoDate("2028-07-01".into()),
                        principal: 20_000.0,
                        interest: 3_200.0,
                        paid_date: None,
                    },
                    ScheduledPayment {
                        due_date: IsoDate("2029-07-01".into()),
                        principal: 20_000.0,
                        interest: 2_400.0,
                        paid_date: None,
                    },
                    ScheduledPayment {
                        due_date: IsoDate("2030-07-01".into()),
                        principal: 20_000.0,
                        interest: 1_600.0,
                        paid_date: None,
                    },
                    ScheduledPayment {
                        due_date: IsoDate("2031-07-01".into()),
                        principal: 20_000.0,
                        interest: 800.0,
                        paid_date: None,
                    },
                ],
            },
            collateral: None,
            subordination: Some(Subordination {
                rank: SubordinationRank::Senior,
                subordinated_to: vec![],
            }),
            prepayment_terms: Some(PrepaymentTerms {
                allowed: true,
                penalty_bps: None,
                lockout_period_months: Some(6),
            }),
            governing_law: IsoCountry("DE".into()),
            agreement_ref: PathRef("legal/contracts/bank-a-startgeld-2026".into()),
            ifrs9_classification: Some(Ifrs9DebtClass::AmortisedCost),
            status: DebtStatus::Outstanding,
            convertible_doc_ref: None,
            covenants: vec![],
        };
        assert!(d.is_outstanding());
        assert!(d.schedule_reconciles_to_principal());
        let json = serde_json::to_string(&d).unwrap();
        let parsed: Debt = serde_json::from_str(&json).unwrap();
        assert_eq!(d, parsed);
    }

    #[test]
    fn covenant_roundtrip_and_breach_detection() {
        let c = Covenant {
            id: PathRef("financials/covenants/runway-min-12".into()),
            debt_ref: PathRef("financials/debt/sample-entity-venture-debt-2028".into()),
            kind: CovenantType::Financial,
            description: "Minimum 12-month forecast runway".into(),
            metric_ref: Some(PathRef("metrics/definitions/runway-months".into())),
            threshold: Some(12.0),
            comparison: Some(ComparisonOp::Gte),
            test_frequency: TestFrequency::Quarterly,
            cure_period_days: Some(30),
            last_test_date: Some(IsoDate("2028-09-30".into())),
            last_test_result: Some(CovenantTestResult::Breached),
            breach_consequences: vec!["Margin step-up +200 bps".into()],
            waiver_history: vec![WaiverRecord {
                date: IsoDate("2028-04-01".into()),
                period_waived: "2028-Q1".into(),
                conditions: Some("One-time waiver; covenant resumes Q2".into()),
                document: None,
            }],
        };
        assert!(c.is_breached());
        let json = serde_json::to_string(&c).unwrap();
        let parsed: Covenant = serde_json::from_str(&json).unwrap();
        assert_eq!(c, parsed);
    }
}
