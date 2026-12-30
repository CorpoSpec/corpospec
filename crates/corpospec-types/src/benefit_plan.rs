//! Benefit plan + per-person enrollment
//!
//! DE BAV (Betriebliche Altersvorsorge — five §1 BetrAVG channels), VL
//! (Vermögenswirksame Leistungen — 5. VermBG), Job-Ticket / ÖPNV
//! (§3 Nr. 15 EStG tax-exempt). US 401(k) ERISA + IRC §401(k), HSA,
//! FSA, COBRA continuation. UK auto-enrolment per Pensions Act 2008
//! workplace pension.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Benefit category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BenefitCategory {
    /// Pension / retirement (DE BAV, US 401(k), UK workplace pension).
    Pension,
    /// Statutory or private health insurance subsidy.
    Health,
    Dental,
    Vision,
    /// DE VL — Vermögenswirksame Leistungen (asset-building subsidy).
    AssetBuilding,
    /// DE ÖPNV / Job-Ticket / Deutschland-Ticket commuter subsidy.
    Commuter,
    Wellness,
    LifeInsurance,
    DisabilityInsurance,
    Equity,
    StockPurchasePlan,
    EducationStipend,
    /// US HSA — Health Savings Account.
    Hsa,
    /// US FSA — Flexible Spending Account.
    Fsa,
    /// US COBRA continuation right.
    Cobra,
    ChildCare,
    HomeOffice,
    Phone,
    Meal,
    Other,
}

/// Plan funding model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FundingModel {
    EmployerPaid,
    EmployeePaid,
    Shared,
    /// Salary sacrifice / Entgeltumwandlung (DE BAV §1a BetrAVG).
    SalarySacrifice,
}

/// DE BAV channel (§1b BetrAVG).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BavChannel {
    Direktversicherung,
    Pensionskasse,
    Pensionsfonds,
    Unterstuetzungskasse,
    Direktzusage,
}

/// Benefit-plan record (entity-wide rule).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BenefitPlan {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub category: BenefitCategory,
    pub name: String,
    /// Plan administrator / insurance carrier.
    pub carrier: String,
    pub funding: FundingModel,
    /// Employer share pct (only meaningful when funding == Shared).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer_share_pct: Option<f64>,
    /// Optional employer contribution cap per period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer_cap_per_period: Option<f64>,
    pub period_currency: IsoCurrency,
    pub waiting_period_months: i32,
    /// DE BAV channel (only meaningful when category == Pension and
    /// jurisdiction == DE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bav_channel: Option<BavChannel>,
    /// Statutory basis (e.g. "BetrAVG § 1a", "Pensions Act 2008",
    /// "IRC § 401(k)", "EStG § 3 Nr. 15").
    pub statutory_basis: String,
    pub jurisdiction: IsoCountry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub plan_document: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_reference: Option<PathRef>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
}

/// Enrollment status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EnrollmentStatus {
    Pending,
    Active,
    Suspended,
    Cancelled,
    /// Per US COBRA continuation election.
    Cobra,
}

/// Per-person benefit enrollment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BenefitEnrollment {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["benefit-plan"])))]
    pub plan: PathRef,
    pub status: EnrollmentStatus,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    pub employee_contribution_per_period: f64,
    pub employer_contribution_per_period: f64,
    /// Dependents covered (PathRefs into people/family/).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub dependents: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl BenefitPlan {
    /// Employer contribution per period given an employee gross.
    pub fn employer_contribution_for(&self, employee_gross_per_period: f64) -> f64 {
        let raw = match self.funding {
            FundingModel::EmployerPaid => self
                .employer_cap_per_period
                .unwrap_or(employee_gross_per_period),
            FundingModel::EmployeePaid => 0.0,
            FundingModel::Shared => {
                let pct = self.employer_share_pct.unwrap_or(0.0);
                employee_gross_per_period * (pct / 100.0)
            }
            FundingModel::SalarySacrifice => self.employer_cap_per_period.unwrap_or(0.0),
        };
        match self.employer_cap_per_period {
            Some(cap) => raw.min(cap),
            None => raw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn employer_contribution_shared_caps() {
        let mut p = BenefitPlan {
            id: PathRef("people/benefits/plans/health".into()),
            entity: PathRef("entity/sample-entity".into()),
            category: BenefitCategory::Health,
            name: "Health plan".into(),
            carrier: "TK".into(),
            funding: FundingModel::Shared,
            employer_share_pct: Some(50.0),
            employer_cap_per_period: Some(300.0),
            period_currency: IsoCurrency("EUR".into()),
            waiting_period_months: 0,
            bav_channel: None,
            statutory_basis: "SGB V".into(),
            jurisdiction: IsoCountry("DE".into()),
            plan_document: None,
            bdr_reference: None,
            effective_from: IsoDate("2026-05-01".into()),
            effective_to: None,
        };
        assert_eq!(p.employer_contribution_for(1000.0), 300.0); // capped
        p.employer_cap_per_period = None;
        assert_eq!(p.employer_contribution_for(1000.0), 500.0); // uncapped
    }

    #[test]
    fn employer_contribution_employee_paid_zero() {
        let p = BenefitPlan {
            id: PathRef("people/benefits/plans/vl".into()),
            entity: PathRef("entity/sample-entity".into()),
            category: BenefitCategory::AssetBuilding,
            name: "VL voluntary".into(),
            carrier: "DWS".into(),
            funding: FundingModel::EmployeePaid,
            employer_share_pct: None,
            employer_cap_per_period: None,
            period_currency: IsoCurrency("EUR".into()),
            waiting_period_months: 0,
            bav_channel: None,
            statutory_basis: "5. VermBG".into(),
            jurisdiction: IsoCountry("DE".into()),
            plan_document: None,
            bdr_reference: None,
            effective_from: IsoDate("2026-05-01".into()),
            effective_to: None,
        };
        assert_eq!(p.employer_contribution_for(1000.0), 0.0);
    }
}
