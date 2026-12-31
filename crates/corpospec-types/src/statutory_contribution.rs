//! Statutory contribution rate registry
//!
//! DE Sozialversicherung: KV / RV / AV / PV plus Umlage-1 (sick-pay
//! reimbursement), Umlage-2 (maternity-pay reimbursement),
//! Insolvenzgeldumlage, BG (Berufsgenossenschaft). Each rate has a
//! Beitragsbemessungsgrenze (contribution-assessment ceiling).
//! US FICA (Social Security + Medicare), FUTA, SUTA. UK Class 1 NIC,
//! Class 1A NIC, Apprenticeship Levy.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Statutory contribution kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StatutoryKind {
    /// DE Krankenversicherung (statutory health insurance).
    DeKv,
    /// DE KV Zusatzbeitrag (additional contribution).
    DeKvZusatz,
    /// DE Rentenversicherung (pension).
    DeRv,
    /// DE Arbeitslosenversicherung (unemployment).
    DeAv,
    /// DE Pflegeversicherung (long-term care).
    DePv,
    /// DE Pflegeversicherung Kinderlos-Zuschlag (childless surcharge).
    DePvKinderlosZuschlag,
    /// DE U1 Umlageverfahren — sick-pay reimbursement (≤30 FTE).
    DeU1,
    /// DE U2 Umlageverfahren — maternity-pay reimbursement (all sizes).
    DeU2,
    /// DE Insolvenzgeldumlage.
    DeInsolvenzgeldumlage,
    /// DE Berufsgenossenschaft (statutory accident insurance).
    DeBerufsgenossenschaft,
    /// US Social Security (OASDI / FICA).
    UsSocialSecurity,
    /// US Medicare (FICA).
    UsMedicare,
    /// US Additional Medicare (high-earner 0.9%).
    UsAdditionalMedicare,
    /// US FUTA — Federal Unemployment Tax.
    UsFuta,
    /// US SUTA — State Unemployment Tax.
    UsSuta,
    /// UK Class 1 NIC — primary (employee).
    UkNicClass1Primary,
    /// UK Class 1 NIC — secondary (employer).
    UkNicClass1Secondary,
    /// UK Class 1A NIC (BIK on employer benefits).
    UkNicClass1a,
    /// UK Apprenticeship Levy (≥£3M payroll).
    UkApprenticeshipLevy,
}

/// Who bears the contribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ContributionBearer {
    Employer,
    Employee,
    Shared,
}

/// One statutory contribution rule per kind, jurisdiction, optional subdivision and year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StatutoryContribution {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub jurisdiction: IsoCountry,
    /// Optional country-prefixed subdivision such as US-CA. Distinguishes
    /// separate regional rules in the same employer's reference schedule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(regex(pattern = r"^[A-Z]{2}-[A-Z0-9]{1,3}$"))
    )]
    pub subdivision: Option<String>,
    pub kind: StatutoryKind,
    pub effective_year: i32,
    /// Rate as percentage of assessment base.
    pub rate_pct: f64,
    /// Employer share pct (out of `rate_pct`). For Shared kinds —
    /// `Some(half_or_other_split)`; None ⇒ even split implied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer_share_pct: Option<f64>,
    pub bearer: ContributionBearer,
    /// Beitragsbemessungsgrenze / annual wage-base cap. None ⇒ uncapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_cap: Option<f64>,
    /// Lower threshold (Geringfügigkeitsgrenze, UK Primary Threshold).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_threshold: Option<f64>,
    pub assessment_currency: IsoCurrency,
    /// Statutory basis citation.
    pub statutory_basis: String,
    /// PathRef into the gazette / regulation that fixed this rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub regulation_ref: Option<PathRef>,
}

impl StatutoryContribution {
    /// Employer-portion rate (taking shared splits into account).
    pub fn employer_rate(&self) -> f64 {
        match self.bearer {
            ContributionBearer::Employer => self.rate_pct,
            ContributionBearer::Employee => 0.0,
            ContributionBearer::Shared => self.employer_share_pct.unwrap_or(self.rate_pct / 2.0),
        }
    }

    /// Employee-portion rate.
    pub fn employee_rate(&self) -> f64 {
        match self.bearer {
            ContributionBearer::Employer => 0.0,
            ContributionBearer::Employee => self.rate_pct,
            ContributionBearer::Shared => self.rate_pct - self.employer_rate(),
        }
    }

    /// Employer contribution given gross annual base.
    pub fn employer_amount(&self, annual_base: f64) -> f64 {
        let base = match self.annual_cap {
            Some(cap) => annual_base.min(cap),
            None => annual_base,
        };
        base * (self.employer_rate() / 100.0)
    }

    /// Employee contribution given gross annual base.
    pub fn employee_amount(&self, annual_base: f64) -> f64 {
        let base = match self.annual_cap {
            Some(cap) => annual_base.min(cap),
            None => annual_base,
        };
        base * (self.employee_rate() / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn de_rv_2026() -> StatutoryContribution {
        StatutoryContribution {
            id: PathRef("people/statutory/de-rv-2026".into()),
            jurisdiction: IsoCountry("DE".into()),
            subdivision: None,
            kind: StatutoryKind::DeRv,
            effective_year: 2026,
            rate_pct: 18.6,
            employer_share_pct: Some(9.3),
            bearer: ContributionBearer::Shared,
            annual_cap: Some(96_600.0),
            lower_threshold: None,
            assessment_currency: IsoCurrency("EUR".into()),
            statutory_basis: "SGB VI § 158".into(),
            regulation_ref: None,
        }
    }

    #[test]
    fn de_rv_split_50_50() {
        let r = de_rv_2026();
        assert!((r.employer_rate() - 9.3).abs() < 1e-9);
        assert!((r.employee_rate() - 9.3).abs() < 1e-9);
    }

    #[test]
    fn de_rv_cap_applied() {
        let r = de_rv_2026();
        let amt = r.employer_amount(150_000.0);
        assert!((amt - 96_600.0 * 0.093).abs() < 1e-6);
    }

    #[test]
    fn fully_employer_borne_employee_rate_zero() {
        let r = StatutoryContribution {
            id: PathRef("people/statutory/us-futa-2026".into()),
            jurisdiction: IsoCountry("US".into()),
            subdivision: None,
            kind: StatutoryKind::UsFuta,
            effective_year: 2026,
            rate_pct: 6.0,
            employer_share_pct: None,
            bearer: ContributionBearer::Employer,
            annual_cap: Some(7_000.0),
            lower_threshold: None,
            assessment_currency: IsoCurrency("USD".into()),
            statutory_basis: "FUTA 26 U.S.C. § 3301".into(),
            regulation_ref: None,
        };
        assert_eq!(r.employee_rate(), 0.0);
        assert!((r.employer_amount(100_000.0) - 420.0).abs() < 1e-9);
    }
}
