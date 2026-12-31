//! Payslip + PayrollRun
//!
//! HGB §257 + AO §147 require 10-year retention of payroll records.
//! Per DE SGB IV §28a Lohnabrechnung, US FLSA recordkeeping, and ELSTER
//! monthly Lohnsteuer-Anmeldung. PayrollRun aggregates Payslips across a
//! period and posts summary entries into the GL via journal_entries[]
//! PathRefs.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Pay cycle frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PayCycle {
    Monthly,
    BiWeekly,
    Weekly,
    SemiMonthly,
}

/// Lifecycle status of a payroll run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PayrollStatus {
    Draft,
    Calculated,
    Approved,
    Posted,
    Reversed,
}

/// Employee-side deduction kind on a payslip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DeductionKind {
    /// DE wage tax.
    Lohnsteuer,
    /// DE Solidaritätszuschlag.
    Solz,
    /// DE Kirchensteuer.
    Kirchensteuer,
    /// DE Krankenversicherung — employee share.
    KvEmployee,
    /// DE Rentenversicherung — employee share.
    RvEmployee,
    /// DE Arbeitslosenversicherung — employee share.
    AvEmployee,
    /// DE Pflegeversicherung — employee share.
    PvEmployee,
    /// DE Unfallversicherung — employee share (rare; usually employer-borne).
    UvEmployee,
    /// US Federal Insurance Contributions Act — employee share.
    FicaEe,
    /// UK National Insurance — employee share.
    NiEe,
    Other,
}

/// Employer-side contribution kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EmployerContributionKind {
    KvEmployer,
    RvEmployer,
    AvEmployer,
    PvEmployer,
    UvEmployer,
    /// US FICA — employer share.
    FicaEr,
    /// US Federal Unemployment Tax Act.
    Futa,
    /// US State Unemployment Tax.
    Suta,
    /// UK National Insurance — employer share.
    NiEr,
    Other,
}

/// One employee-side deduction line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Deduction {
    pub kind: DeductionKind,
    pub amount: MonetaryAmount,
    /// Statute citation (e.g. `"§ 38 EStG"`, `"SGB IV § 28a"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statute: Option<String>,
}

/// One employer-side contribution line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EmployerContribution {
    pub kind: EmployerContributionKind,
    pub amount: MonetaryAmount,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statute: Option<String>,
}

/// Per-person payslip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Payslip {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    /// Published payroll batch for the person, currency and pay period.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["payroll-batch"])))]
    pub run: PathRef,
    pub gross: MonetaryAmount,
    pub deductions: Vec<Deduction>,
    pub net: MonetaryAmount,
    pub employer_contributions: Vec<EmployerContribution>,
    pub total_employer_cost: MonetaryAmount,
    /// PathRef into the encrypted PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
    /// Default pay_date + 10 years per §257 HGB.
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl Payslip {
    /// Sum of deductions.
    pub fn total_deductions(&self) -> f64 {
        self.deductions.iter().map(|d| d.amount.amount).sum()
    }

    /// Whether gross − deductions == net within 0.01 tolerance.
    pub fn net_reconciles(&self) -> bool {
        let derived = self.gross.amount - self.total_deductions();
        (derived - self.net.amount).abs() < 0.01
    }

    /// Sum of employer contributions.
    pub fn total_employer_contributions(&self) -> f64 {
        self.employer_contributions
            .iter()
            .map(|c| c.amount.amount)
            .sum()
    }

    /// Whether total_employer_cost == gross + employer_contributions
    /// within tolerance.
    pub fn employer_cost_reconciles(&self) -> bool {
        let derived = self.gross.amount + self.total_employer_contributions();
        (derived - self.total_employer_cost.amount).abs() < 0.01
    }

    /// Whether every monetary field shares the same currency.
    /// Replaces the prior redundant top-level `currency` field —
    /// the canonical currency is the one on every `MonetaryAmount`.
    pub fn currencies_consistent(&self) -> bool {
        let c = &self.gross.currency;
        c == &self.net.currency
            && c == &self.total_employer_cost.currency
            && self.deductions.iter().all(|d| &d.amount.currency == c)
            && self
                .employer_contributions
                .iter()
                .all(|e| &e.amount.currency == c)
    }
}

/// Per-entity, per-period payroll run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PayrollRun {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub pay_date: IsoDate,
    pub cycle: PayCycle,
    /// Name of the payroll provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    pub total_gross: MonetaryAmount,
    pub total_net: MonetaryAmount,
    pub total_employer_cost: MonetaryAmount,
    pub status: PayrollStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub posted_by: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub approved_by: Option<PathRef>,
    /// PathRefs into Payslip records.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["payslip"])))]
    pub payslips: Vec<PathRef>,
    /// PathRefs into JournalEntry records that posted the
    /// payroll into the GL.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub journal_entries: Vec<PathRef>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payslip_roundtrip_and_reconcile() {
        let p = Payslip {
            id: PathRef("people/payroll/payslips/member-2026-06".into()),
            person: PathRef("people/team/member".into()),
            run: PathRef("people/payroll/batches/2026-06".into()),
            gross: MonetaryAmount {
                amount: 8_333.0,
                currency: IsoCurrency("EUR".into()),
            },
            deductions: vec![
                Deduction {
                    kind: DeductionKind::Lohnsteuer,
                    amount: MonetaryAmount {
                        amount: 1_500.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    statute: Some("§ 38 EStG".into()),
                },
                Deduction {
                    kind: DeductionKind::KvEmployee,
                    amount: MonetaryAmount {
                        amount: 333.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    statute: Some("SGB V".into()),
                },
            ],
            net: MonetaryAmount {
                amount: 6_500.0,
                currency: IsoCurrency("EUR".into()),
            },
            employer_contributions: vec![EmployerContribution {
                kind: EmployerContributionKind::KvEmployer,
                amount: MonetaryAmount {
                    amount: 333.0,
                    currency: IsoCurrency("EUR".into()),
                },
                statute: Some("SGB V".into()),
            }],
            total_employer_cost: MonetaryAmount {
                amount: 8_666.0,
                currency: IsoCurrency("EUR".into()),
            },
            document: None,
            retention_until: IsoDate("2036-06-30".into()),
            pii_class: PiiClass::SpecialCategory,
        };
        assert!(p.net_reconciles());
        assert!(p.employer_cost_reconciles());
        assert!(p.currencies_consistent());
        let json = serde_json::to_string(&p).unwrap();
        let parsed: Payslip = serde_json::from_str(&json).unwrap();
        assert_eq!(p, parsed);
    }

    #[test]
    fn net_reconcile_false_when_off() {
        let p = Payslip {
            id: PathRef("people/payroll/payslips/x".into()),
            person: PathRef("people/team/x".into()),
            run: PathRef("people/payroll/batches/2026-06".into()),
            gross: MonetaryAmount {
                amount: 1000.0,
                currency: IsoCurrency("EUR".into()),
            },
            deductions: vec![Deduction {
                kind: DeductionKind::Lohnsteuer,
                amount: MonetaryAmount {
                    amount: 200.0,
                    currency: IsoCurrency("EUR".into()),
                },
                statute: None,
            }],
            net: MonetaryAmount {
                amount: 750.0, // should be 800
                currency: IsoCurrency("EUR".into()),
            },
            employer_contributions: vec![],
            total_employer_cost: MonetaryAmount {
                amount: 1000.0,
                currency: IsoCurrency("EUR".into()),
            },
            document: None,
            retention_until: IsoDate("2036-06-30".into()),
            pii_class: PiiClass::SpecialCategory,
        };
        assert!(!p.net_reconciles());
    }
}
