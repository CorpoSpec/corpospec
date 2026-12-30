//! Tax-return register
//!
//! One record per filing (per jurisdiction × tax kind × period).
//! Encodes EU/global tax obligations: DE Körperschaftsteuer +
//! Gewerbesteuer + Umsatzsteuer; US federal Form 1120 + state income
//! tax + sales tax; UK CT600 + VAT100; OECD BEPS Action 13 Master
//! File / Local File / Country-by-Country Report; OECD Pillar Two
//! GloBE Information Return (GIR) for in-scope groups (≥€750M
//! revenue). HGB §257 + AO §147 require retention for 10 years.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Tax kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TaxKind {
    /// DE Körperschaftsteuer (corporate income).
    DeKoerperschaftsteuer,
    /// DE Gewerbesteuer (trade tax).
    DeGewerbesteuer,
    /// DE Umsatzsteuer / Mehrwertsteuer (VAT).
    DeUmsatzsteuer,
    /// DE Lohnsteuer (payroll withholding).
    DeLohnsteuer,
    /// DE Kapitalertragsteuer (capital-yields withholding).
    DeKapitalertragsteuer,
    /// US Federal Corporate Income Tax (Form 1120).
    UsFederalCit,
    /// US State Corporate Income Tax.
    UsStateCit,
    /// US Sales & Use Tax.
    UsSalesAndUseTax,
    /// US Form 1099 series.
    UsForm1099,
    /// UK Corporation Tax (CT600).
    UkCorporationTax,
    /// UK VAT.
    UkVat,
    /// FR Impôt sur les sociétés.
    FrIs,
    /// FR TVA.
    FrTva,
    /// EU OSS VAT (One-Stop-Shop).
    EuOssVat,
    /// EU IOSS VAT (Import One-Stop-Shop).
    EuIossVat,
    /// OECD BEPS A.13 Master File.
    BepsMasterFile,
    /// OECD BEPS A.13 Local File.
    BepsLocalFile,
    /// OECD BEPS A.13 Country-by-Country Report.
    BepsCbcReport,
    /// OECD Pillar Two GloBE Information Return.
    Pillar2GloBe,
    /// EU CSRD / ESRS reporting.
    EuCsrd,
    Other,
}

/// Filing lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TaxReturnStatus {
    Draft,
    Filed,
    /// Tax authority issued an assessment.
    Assessed,
    /// In dispute / appeal.
    UnderAppeal,
    Settled,
    /// Audit in progress.
    UnderAudit,
    Amended,
    /// Beyond the assessment-window — no longer modifiable.
    Final,
}

/// One tax-return record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxReturn {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub jurisdiction: IsoCountry,
    pub tax_kind: TaxKind,
    /// Period covered by the return.
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub status: TaxReturnStatus,
    pub currency: IsoCurrency,
    /// Pre-deduction gross income / sales / wages base.
    pub gross_base: f64,
    /// Allowable deductions.
    pub deductions: f64,
    /// Taxable base after deductions.
    pub taxable_base: f64,
    /// Effective rate (computed; informational).
    pub effective_rate_pct: f64,
    /// Tax computed.
    pub tax_due: f64,
    /// Tax already paid (prepayments).
    pub tax_paid: f64,
    /// Outstanding balance (due — paid).
    pub balance_outstanding: f64,
    /// Statutory filing deadline.
    pub statutory_due_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filed_on: Option<IsoDate>,
    /// Filing accession / docket number from the authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filing_id: Option<String>,
    /// PathRef to the filed return artefact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: Option<PathRef>,
    /// PathRef to the assessment notice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub assessment_ref: Option<PathRef>,
    /// PathRef to preparing tax advisor / firm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor", "person"])))]
    pub preparer_ref: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub internal_owner: PathRef,
    /// Retention until 10y (HGB §257 / AO §147).
    pub retention_until: IsoDate,
}

impl TaxReturn {
    /// Whether the return was filed on or before its statutory
    /// deadline.
    pub fn filed_on_time(&self) -> bool {
        match &self.filed_on {
            Some(f) => f.0.as_str() <= self.statutory_due_date.0.as_str(),
            None => false,
        }
    }

    /// Whether there is an outstanding payment balance.
    pub fn has_outstanding_balance(&self) -> bool {
        self.balance_outstanding.abs() > 0.005
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_return() -> TaxReturn {
        TaxReturn {
            id: PathRef("financial/tax_returns/de-koerperschaftsteuer-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            jurisdiction: IsoCountry("DE".into()),
            tax_kind: TaxKind::DeKoerperschaftsteuer,
            period_start: IsoDate("2026-01-01".into()),
            period_end: IsoDate("2026-12-31".into()),
            status: TaxReturnStatus::Filed,
            currency: IsoCurrency("EUR".into()),
            gross_base: 500_000.0,
            deductions: 320_000.0,
            taxable_base: 180_000.0,
            effective_rate_pct: 15.825, // KSt 15% + Soli 5.5%
            tax_due: 28_485.0,
            tax_paid: 28_485.0,
            balance_outstanding: 0.0,
            statutory_due_date: IsoDate("2027-07-31".into()),
            filed_on: Some(IsoDate("2027-05-15".into())),
            filing_id: Some("ELSTER-2026-DE-0001".into()),
            artefact_ref: Some(PathRef("financial/tax_returns/2026-kst.xml".into())),
            assessment_ref: None,
            preparer_ref: Some(PathRef("vendors/payroll".into())),
            internal_owner: PathRef("people/team/cfo".into()),
            retention_until: IsoDate("2037-12-31".into()),
        }
    }

    #[test]
    fn filed_on_time_true_when_before_deadline() {
        let r = sample_return();
        assert!(r.filed_on_time());
    }

    #[test]
    fn filed_on_time_false_when_late() {
        let mut r = sample_return();
        r.filed_on = Some(IsoDate("2027-09-15".into()));
        assert!(!r.filed_on_time());
    }

    #[test]
    fn has_outstanding_balance_false_when_zero() {
        let r = sample_return();
        assert!(!r.has_outstanding_balance());
    }

    #[test]
    fn has_outstanding_balance_true_when_unpaid() {
        let mut r = sample_return();
        r.balance_outstanding = 5_000.0;
        assert!(r.has_outstanding_balance());
    }
}
