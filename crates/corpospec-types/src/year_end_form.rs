//! Year-end statement
//!
//! Jurisdiction-specific annual personnel-tax summary:
//!  - DE Lohnsteuerbescheinigung (§41b EStG): employer must issue
//!    electronically by 28 Feb of the following year via ELSTER.
//!  - US Form W-2 (IRC §6051): due to the employee by Jan 31, to the
//!    SSA by Jan 31.
//!  - UK P60 (ITEPA 2003 s.84): due to the employee by 31 May for the
//!    preceding tax year (Apr-Apr).
//!  - FR DSN annual recap (Code de la sécurité sociale Art. L. 133-5-3).
//!  - NL Jaaropgaaf.
//!
//! Retention 10 years (HGB §257 / AO §147 / 26 CFR §31.6001-1).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Year-end form kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum YearEndFormKind {
    /// DE — Lohnsteuerbescheinigung.
    DeLohnsteuerbescheinigung,
    /// US — Form W-2 (Wage and Tax Statement).
    UsW2,
    /// US — Form 1099-NEC (non-employee comp).
    Us1099Nec,
    /// US — Form 1099-MISC.
    Us1099Misc,
    /// UK — P60 End of Year Certificate.
    UkP60,
    /// UK — P11D (benefits in kind).
    UkP11d,
    /// FR — DSN annual recap.
    FrDsnAnnual,
    /// NL — Jaaropgaaf.
    NlJaaropgaaf,
    /// AT — Lohnzettel L16.
    AtLohnzettelL16,
    /// CH — Lohnausweis.
    ChLohnausweis,
    Other,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum YearEndFormStatus {
    Draft,
    Issued,
    /// Filed with the tax authority.
    Filed,
    Reissued,
    Voided,
}

/// One year-end form per person per jurisdiction per year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct YearEndForm {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: YearEndFormKind,
    /// Tax year covered (calendar year for DE/US/NL; Apr-Apr for UK).
    pub tax_year: i32,
    pub jurisdiction: IsoCountry,
    pub currency: IsoCurrency,
    /// Gross taxable wages.
    pub gross_taxable: f64,
    /// Income tax withheld.
    pub income_tax_withheld: f64,
    /// Social security / NIC contributions.
    pub social_contributions_withheld: f64,
    /// Other withholdings (church tax, solidarity, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_withholdings: Option<f64>,
    /// PathRef into the issued document PDF / XML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document_ref: Option<PathRef>,
    /// PathRefs to underlying payroll-run records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["payslip", "payroll-batch"])))]
    pub payroll_runs: Vec<PathRef>,
    pub status: YearEndFormStatus,
    pub issued_on: IsoDate,
    /// Statutory due date (DE: 28 Feb; US W-2: 31 Jan; UK P60: 31 May).
    pub statutory_due_date: IsoDate,
    /// Retention until (10y per HGB §257 / AO §147).
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl YearEndForm {
    /// Whether the form was issued on or before the statutory deadline.
    pub fn issued_on_time(&self) -> bool {
        self.issued_on.0.as_str() <= self.statutory_due_date.0.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_form() -> YearEndForm {
        YearEndForm {
            id: PathRef("people/year_end/2026/member-de".into()),
            person: PathRef("people/team/member".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: YearEndFormKind::DeLohnsteuerbescheinigung,
            tax_year: 2026,
            jurisdiction: IsoCountry("DE".into()),
            currency: IsoCurrency("EUR".into()),
            gross_taxable: 110_000.0,
            income_tax_withheld: 32_000.0,
            social_contributions_withheld: 11_000.0,
            other_withholdings: Some(900.0),
            document_ref: Some(PathRef("people/year_end/2026/member-de.pdf".into())),
            payroll_runs: vec![],
            status: YearEndFormStatus::Issued,
            issued_on: IsoDate("2027-02-15".into()),
            statutory_due_date: IsoDate("2027-02-28".into()),
            retention_until: IsoDate("2037-02-28".into()),
            pii_class: PiiClass::SpecialCategory,
        }
    }

    #[test]
    fn issued_on_time_true() {
        let f = sample_form();
        assert!(f.issued_on_time());
    }

    #[test]
    fn issued_on_time_false_when_late() {
        let mut f = sample_form();
        f.issued_on = IsoDate("2027-03-15".into()); // past 28 Feb
        assert!(!f.issued_on_time());
    }
}
