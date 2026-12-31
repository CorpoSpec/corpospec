use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Operating expenses breakdown.
///
/// Monetary amounts are in the model's declared `currency`. Sub-totals are
/// non-negative; net values that can be negative belong on `IncomeStatement`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OperatingExpenses {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub research_and_development: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub sales_and_marketing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub general_and_administrative: Option<f64>,
}

impl OperatingExpenses {
    pub fn total(&self) -> f64 {
        self.research_and_development.unwrap_or(0.0)
            + self.sales_and_marketing.unwrap_or(0.0)
            + self.general_and_administrative.unwrap_or(0.0)
    }
}

/// Income statement.
///
/// A "complete" income statement carries `revenue`, `cost_of_revenue`,
/// `operating_expenses`, and `net_income`. `gross_profit` and
/// `operating_income` are derived aggregates and kept optional so
/// stripped-down snapshots (e.g. pre-revenue) can still be expressed.
///
/// `revenue`, `cost_of_revenue`, and operating expense sub-totals are
/// non-negative. `gross_profit`, `operating_income`, and `net_income` may be
/// negative (losses) and therefore carry no range bound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IncomeStatement {
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub revenue: f64,
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub cost_of_revenue: f64,
    /// Derived: `revenue - cost_of_revenue`. May be negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gross_profit: Option<f64>,
    pub operating_expenses: OperatingExpenses,
    /// Derived: `gross_profit - operating_expenses.total()`. May be negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_income: Option<f64>,
    /// May be negative (net loss).
    pub net_income: f64,
}

/// Balance sheet assets.
///
/// Monetary values are in the model's declared `currency` and non-negative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Assets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub cash_and_equivalents: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub accounts_receivable: Option<f64>,
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub total_assets: f64,
}

/// Balance sheet liabilities.
///
/// Monetary values are in the model's declared `currency` and non-negative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Liabilities {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub accounts_payable: Option<f64>,
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub total_liabilities: f64,
}

/// Balance sheet equity.
///
/// `total_equity` may be negative if accumulated losses exceed paid-in
/// capital; therefore no non-negativity constraint is imposed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Equity {
    pub total_equity: f64,
}

/// Balance sheet.
///
/// Invariant (not enforced by JSON Schema): `assets.total_assets ==
/// liabilities.total_liabilities + equity.total_equity`. Consumers should
/// validate this equality at load time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BalanceSheet {
    pub assets: Assets,
    pub liabilities: Liabilities,
    pub equity: Equity,
}

/// Cash flow statement.
///
/// Components may be positive or negative (inflows vs outflows).
/// Invariant (not enforced by JSON Schema): `net_change ≈ operating +
/// investing + financing`. Consumers should verify consistency at load time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CashFlow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub investing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub financing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_change: Option<f64>,
}

/// One full monthly contribution from a local revenue stream. The amount
/// uses the model's currency and must match that stream's dated observation
/// exactly, including zero and any signed adjustments. No FX or proration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RevenueStreamAmount {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["revenue-stream"])))]
    pub stream: PathRef,
    pub amount: crate::foundation::Money,
}

/// Period financial data with concept names aligned to XBRL US-GAAP taxonomy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FinancialModel {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub period: Period,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub currency: IsoCurrency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_statement: Option<IncomeStatement>,
    /// Optional complete explanation of income_statement.revenue for a
    /// single calendar month. List each contributing stream once. Declared
    /// amounts and the source rows must use the same accounting basis as
    /// the statement. A stream without an owner link is attributed here
    /// by the reporting entity, without inferring a channel or product.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub revenue_breakdown: Option<Vec<RevenueStreamAmount>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance_sheet: Option<BalanceSheet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_flow: Option<CashFlow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<FinancialModelCustom>,
}

// ---------------------------------------------------------------------------
// FinancialModel custom extension types
// ---------------------------------------------------------------------------

/// Typed custom extension data for `FinancialModel`.
///
/// Bundles UNSTARTER-specific concerns (German GmbH formation costs,
/// Wandeldarlehen scenarios, German payroll burden, per-employee tool
/// stack). Flagged for future decomposition into separate jurisdiction- or
/// concern-scoped extensions; kept as a single struct in the current schema
/// for pragmatic reasons.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FinancialModelCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_reference: Option<FxReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Company lifecycle stage at the model's period. Typical values:
    /// `pre-formation`, `pre-seed`, `seed`, `post-seed`, `series-a`,
    /// `series-b`, `growth`. Free-form string; not constrained to allow
    /// jurisdiction- or industry-specific stages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incorporation_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founder_contribution: Option<FounderContribution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_recurring_expenses_pre_formation: Option<MonthlyRecurringExpensesPreFormation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_recurring_expenses_post_gmbh: Option<MonthlyRecurringExpensesPostGmbh>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_employee_monthly_costs: Option<PerEmployeeMonthlyCosts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_expenses: Option<OneTimeExpenses>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insurance: Option<InsuranceCosts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub german_payroll_burden: Option<GermanPayrollBurden>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_seed_wandeldarlehen_scenarios: Option<WandeldarlehenScenarios>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<FinancialAssumption>,
    /// Preserve company-specific fields such as cash_split and monthly_breakdown
    /// when a typed reader updates another part of the financial model.
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Foreign exchange reference rates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FxReference {
    /// The base currency against which the `*_rate` fields below are
    /// quoted. ISO 4217 code (e.g. `EUR`, `USD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub usd_eur_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Type of founder contribution at formation.
///
/// Distinct from `AccountType` (bank account category). `FounderContributionType`
/// describes *how* a founder capitalizes an entity; `AccountType` describes
/// *what kind* of bank account holds funds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum FounderContributionType {
    Equity,
    Debt,
    Loan,
    Convertible,
    InKind,
    Cash,
    IpAssignment,
    Other,
}

/// Founder equity contribution details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FounderContribution {
    /// Amount contributed, in the model's declared `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub amount: Option<f64>,
    /// Instrument classifying the contribution (equity, debt, loan, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "type")]
    pub contribution_type: Option<FounderContributionType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub contributor: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "investment-vehicle"])))]
    pub holding_vehicle: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Monthly recurring expenses before GmbH formation.
///
/// Each field is a monthly amount in the model's declared `currency`.
/// Fields suffixed `_amortized` represent annual costs expressed as a
/// monthly equivalent (annual cost / 12) so they can be summed alongside
/// true monthly recurring line items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MonthlyRecurringExpensesPreFormation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub google_workspace: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub claude_code: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub ai_tooling: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub canva: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub steuerberater_retainer_pre_llc: Option<f64>,
    /// Apple Developer Program annual fee expressed as monthly equivalent
    /// (annual / 12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub apple_developer_amortized: Option<f64>,
    /// Sum of the monthly line items above. Informational; consumers may
    /// recompute from siblings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub total: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Monthly recurring expenses after GmbH formation.
///
/// Each field is a monthly amount in the model's declared `currency`.
/// Fields suffixed `_per_user` or `_per_employee` are unit costs, not
/// totals. Fields suffixed `_amortized` represent annual costs expressed
/// as a monthly equivalent (annual / 12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MonthlyRecurringExpensesPostGmbh {
    /// Google Workspace per-user monthly cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub google_workspace_per_user: Option<f64>,
    /// GitHub Enterprise per-user monthly cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub github_enterprise_per_user: Option<f64>,
    /// Claude Max per-user monthly cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub claude_max_per_user: Option<f64>,
    /// Company-wide AI tooling (non-per-seat) monthly cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub ai_tooling: Option<f64>,
    /// Canva (company subscription) monthly cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub canva: Option<f64>,
    /// Steuerberater (tax advisor) monthly retainer post-formation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub steuerberater_retainer_post_llc: Option<f64>,
    /// Lohnbuchhaltung (payroll accounting) per-employee monthly cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub lohnbuchhaltung_per_employee: Option<f64>,
    /// Apple Developer Program annual fee expressed as monthly equivalent
    /// (annual / 12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub apple_developer_amortized: Option<f64>,
    /// D&O insurance annual premium expressed as monthly equivalent
    /// (annual / 12). Canonical annual amount lives on
    /// `InsuranceCosts.d_and_o_annual`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub d_and_o_insurance_amortized: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Per-employee monthly tool costs.
///
/// Each field is a per-employee monthly amount in the model's declared
/// `currency`. `total_per_employee` is an input (stated figure), not a
/// derived computation — consumers may cross-check against the sum of
/// siblings but the field is canonical as recorded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PerEmployeeMonthlyCosts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub google_workspace_business_starter: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub github_enterprise: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub claude_max_5x: Option<f64>,
    /// Stated total per employee per month. Input value; not auto-derived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub total_per_employee: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One-time formation and setup expenses.
///
/// All amounts are paid once, at or around company formation (notarization,
/// Handelsregister filing, Stammkapital deposit, developer-platform
/// registration). These are distinct from `MonthlyRecurringExpensesPost*`
/// (ongoing operational stack) and from product-side costs (COGS, hosting,
/// API tokens), which live on the `IncomeStatement` tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OneTimeExpenses {
    /// Notary + Handelsregister fee, paid at formation (Beurkundung).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub notary_plus_handelsregister: Option<f64>,
    /// Total Stammkapital committed to the GmbH (typically EUR 25,000).
    /// Not an expense in the accounting sense — paid in as equity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub stammkapital_total: Option<f64>,
    /// Stammkapital portion actually paid in at formation (Beurkundung);
    /// balance remains callable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub stammkapital_paid_in_at_formation: Option<f64>,
    /// Google Play Developer one-time registration fee, paid at formation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub google_play_developer: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Insurance cost details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InsuranceCosts {
    /// Directors & Officers (D&O) liability insurance annual premium, in
    /// the model's declared `currency`. Canonical source; the monthly
    /// equivalent may appear on
    /// `MonthlyRecurringExpensesPostGmbh.d_and_o_insurance_amortized`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub d_and_o_annual: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// German employer payroll burden (Sozialversicherung).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GermanPayrollBurden {
    /// Overall employer social contribution rate as a ratio in `[0.0,
    /// 1.0]` (e.g. `0.21` for 21%). Not a percentage value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub employer_social_contribution_rate: Option<f64>,
    /// Free-form map of jurisdiction-specific Sozialversicherung
    /// components keyed by name (e.g. `rentenversicherung`,
    /// `krankenversicherung`, `arbeitslosenversicherung`,
    /// `pflegeversicherung`, `unfallversicherung`). Values are ratios in
    /// `[0.0, 1.0]`. The key set is intentionally open so additional
    /// components or jurisdiction-specific equivalents can be recorded
    /// without schema changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<HashMap<String, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Lohnbuchhaltung (payroll accounting) cost per employee per month,
    /// in the model's declared `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub lohnbuchhaltung_per_employee_monthly: Option<f64>,
}

/// Valuation cap range for a Wandeldarlehen / convertible.
///
/// Both bounds are monetary amounts in the enclosing
/// `WandeldarlehenScenarios.currency`. `min <= max` is expected but not
/// enforced by JSON Schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ValuationCapRange {
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub min: f64,
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub max: f64,
}

/// Pre-seed Wandeldarlehen (convertible loan) scenario modelling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WandeldarlehenScenarios {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub target_amount: Option<f64>,
    /// Valuation cap bounds `{min, max}` in the instrument's `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valuation_cap_range: Option<ValuationCapRange>,
    /// Discount rate applied at conversion, as a ratio in `[0.0, 1.0]`
    /// (e.g. `0.20` for a 20% discount). Not a percentage value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub discount: Option<f64>,
    /// Interest rate accrued on the loan, as an annual ratio in `[0.0,
    /// 1.0]` (e.g. `0.05` for 5% per annum). Not a percentage value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub interest_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<WandeldarlehenScenario>,
}

/// A single Wandeldarlehen dilution scenario.
///
/// `dilution_pct` and `founder_post_conversion_pct` are **percentages**
/// in `[0.0, 100.0]` (e.g. `11.8` means 11.8%), not ratios in `[0, 1]`.
/// This differs from `WandeldarlehenScenarios.discount` and
/// `WandeldarlehenScenarios.interest_rate`, which are ratios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WandeldarlehenScenario {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub raise: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub cap: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub dilution_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub founder_post_conversion_pct: Option<f64>,
    /// Catch-all for additional scenario fields.
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// A financial model assumption.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FinancialAssumption {
    pub id: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalidation_condition: Option<String>,
}

/// Bank account type.
///
/// Categorises the *purpose* of a bank account (operating, savings,
/// escrow, etc.). Distinct from `FounderContributionType`, which describes
/// the instrument of a founder's capital contribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AccountType {
    Operating,
    Savings,
    Escrow,
    TaxReserve,
    Investment,
}

/// Individual bank account entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BankAccount {
    /// Stable key within this registry. Keep it when a bank changes the account name.
    /// Use an opaque identifier, never banking credentials or the full account number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 128)))]
    pub key: Option<String>,
    pub name: String,
    pub bank: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[0-9]{4}$")))]
    pub iban_last4: Option<String>,
    pub currency: IsoCurrency,
    #[serde(rename = "type")]
    pub account_type: AccountType,
    pub status: StatusActive,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<IsoDate>,
}

/// Registry of financial accounts held by an entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Bank Account Registry"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BankAccountRegistry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub accounts: Vec<BankAccount>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_stream_breakdown_preserves_exact_coefficients() {
        let mut input = serde_json::json!({
            "id": "financials/actuals/2028-02",
            "period": {"type":"duration", "start":"2028-02-01", "end":"2028-02-29"},
            "entity":"entity/company", "currency":"USD"
        });
        let legacy: FinancialModel = serde_json::from_value(input.clone()).unwrap();
        assert_eq!(serde_json::to_value(legacy).unwrap(), input);
        input["income_statement"] = serde_json::json!({
            "revenue": 0.1, "cost_of_revenue": 0.0, "operating_expenses": {}, "net_income": 0.1
        });
        input["revenue_breakdown"] = serde_json::json!([{
            "stream": "creator/revenue-streams/shop",
            "amount":{"minor":10, "scale":2, "currency":"USD"}
        }]);
        let declared: FinancialModel = serde_json::from_value(input.clone()).unwrap();
        assert_eq!(serde_json::to_value(declared).unwrap(), input);
        input["revenue_breakdown"][0]["weight"] = serde_json::json!(0.5);
        assert!(serde_json::from_value::<FinancialModel>(input).is_err());
    }

    #[test]
    fn additional_model_fields_survive_the_first_typed_read() {
        let original = serde_json::json!({
            "description": "Quarterly review",
            "cash_split": {"operating": 6000, "restricted": 4000},
            "monthly_breakdown": [{"month":"2026-01", "ending_cash":10000}],
            "extra": {"kept": true}
        });
        let model: FinancialModelCustom = serde_json::from_value(original.clone()).unwrap();
        assert_eq!(serde_json::to_value(model).unwrap(), original);
    }

    // --- OperatingExpenses::total() ------------------------------------

    #[test]
    fn operating_expenses_total_all_present() {
        let oe = OperatingExpenses {
            research_and_development: Some(10_000.0),
            sales_and_marketing: Some(5_000.0),
            general_and_administrative: Some(3_000.0),
        };
        assert!((oe.total() - 18_000.0).abs() < 1e-9);
    }

    #[test]
    fn operating_expenses_total_all_none_is_zero() {
        let oe = OperatingExpenses {
            research_and_development: None,
            sales_and_marketing: None,
            general_and_administrative: None,
        };
        assert_eq!(oe.total(), 0.0);
    }

    #[test]
    fn operating_expenses_total_partial() {
        // Only G&A populated — typical pre-revenue snapshot.
        let oe = OperatingExpenses {
            research_and_development: None,
            sales_and_marketing: None,
            general_and_administrative: Some(518.25),
        };
        assert!((oe.total() - 518.25).abs() < 1e-9);
    }

    #[test]
    fn operating_expenses_total_treats_zero_and_none_equivalently() {
        let with_zero = OperatingExpenses {
            research_and_development: Some(0.0),
            sales_and_marketing: Some(0.0),
            general_and_administrative: Some(100.0),
        };
        let with_none = OperatingExpenses {
            research_and_development: None,
            sales_and_marketing: None,
            general_and_administrative: Some(100.0),
        };
        assert_eq!(with_zero.total(), with_none.total());
    }

    #[test]
    fn operating_expenses_total_is_deterministic() {
        let oe = OperatingExpenses {
            research_and_development: Some(1.1),
            sales_and_marketing: Some(2.2),
            general_and_administrative: Some(3.3),
        };
        let a = oe.total();
        let b = oe.total();
        assert_eq!(a, b);
    }

    // --- OperatingExpenses serde --------------------------------------

    #[test]
    fn operating_expenses_serde_skips_none_fields() {
        let oe = OperatingExpenses {
            research_and_development: None,
            sales_and_marketing: None,
            general_and_administrative: Some(518.25),
        };
        let json = serde_json::to_string(&oe).unwrap();
        // Only the populated field is serialised.
        assert!(json.contains("general_and_administrative"));
        assert!(!json.contains("research_and_development"));
        assert!(!json.contains("sales_and_marketing"));
    }

    #[test]
    fn operating_expenses_deserialise_empty_object() {
        // All fields are optional — `{}` is valid.
        let oe: OperatingExpenses = serde_json::from_str("{}").unwrap();
        assert_eq!(oe.total(), 0.0);
    }

    // --- IncomeStatement: derived fields may be absent and net may be < 0

    #[test]
    fn income_statement_pre_revenue_negative_net_is_valid() {
        let is = IncomeStatement {
            revenue: 0.0,
            cost_of_revenue: 0.0,
            gross_profit: None,
            operating_expenses: OperatingExpenses {
                research_and_development: None,
                sales_and_marketing: None,
                general_and_administrative: Some(1_000.0),
            },
            operating_income: None,
            net_income: -1_000.0,
        };
        let json = serde_json::to_string(&is).unwrap();
        let back: IncomeStatement = serde_json::from_str(&json).unwrap();
        assert_eq!(back.net_income, -1_000.0);
        assert!(back.gross_profit.is_none());
        assert!(back.operating_income.is_none());
    }

    // --- BalanceSheet equity-may-be-negative invariant

    #[test]
    fn balance_sheet_negative_equity_roundtrips() {
        let bs = BalanceSheet {
            assets: Assets {
                cash_and_equivalents: Some(1_000.0),
                accounts_receivable: None,
                total_assets: 1_000.0,
            },
            liabilities: Liabilities {
                accounts_payable: None,
                total_liabilities: 1_500.0,
            },
            equity: Equity {
                total_equity: -500.0,
            },
        };
        let json = serde_json::to_string(&bs).unwrap();
        let back: BalanceSheet = serde_json::from_str(&json).unwrap();
        assert_eq!(back.equity.total_equity, -500.0);
    }

    // --- CashFlow optionality invariant

    #[test]
    fn cash_flow_all_none_roundtrips() {
        let cf = CashFlow {
            operating: None,
            investing: None,
            financing: None,
            net_change: None,
        };
        let json = serde_json::to_string(&cf).unwrap();
        // Skip-if-none keeps payload empty.
        assert_eq!(json, "{}");
        let back: CashFlow = serde_json::from_str(&json).unwrap();
        assert_eq!(back.operating, None);
    }

    // --- FounderContributionType / AccountType wire format invariants

    #[test]
    fn founder_contribution_type_kebab_case() {
        // The serde rename is kebab-case, so InKind -> in-kind, IpAssignment -> ip-assignment.
        assert_eq!(
            serde_json::to_string(&FounderContributionType::InKind).unwrap(),
            "\"in-kind\""
        );
        assert_eq!(
            serde_json::to_string(&FounderContributionType::IpAssignment).unwrap(),
            "\"ip-assignment\""
        );
        let parsed: FounderContributionType = serde_json::from_str("\"convertible\"").unwrap();
        assert_eq!(parsed, FounderContributionType::Convertible);
    }

    #[test]
    fn account_type_kebab_case_tax_reserve() {
        // TaxReserve must serialise as `tax-reserve` (kebab-case) not
        // `taxreserve`. Catches accidental renaming-rule changes.
        assert_eq!(
            serde_json::to_string(&AccountType::TaxReserve).unwrap(),
            "\"tax-reserve\""
        );
        let parsed: AccountType = serde_json::from_str("\"escrow\"").unwrap();
        assert_eq!(parsed, AccountType::Escrow);
    }

    #[test]
    fn founder_contribution_renames_type_field() {
        // `contribution_type` is wire-named `type` via #[serde(rename = "type")].
        let fc = FounderContribution {
            amount: Some(25_000.0),
            contribution_type: Some(FounderContributionType::Equity),
            contributor: None,
            holding_vehicle: None,
            note: None,
        };
        let json = serde_json::to_string(&fc).unwrap();
        assert!(
            json.contains("\"type\":\"equity\""),
            "expected wire field 'type', got {json}"
        );
        assert!(
            !json.contains("contribution_type"),
            "internal field name leaked: {json}"
        );
    }

    // --- ValuationCapRange is documented `min <= max` but not enforced

    #[test]
    fn valuation_cap_range_inverted_is_accepted_at_type_level() {
        // The doc comment says `min <= max` is *expected* but not enforced.
        // Confirm the type-level deserialisation does NOT reject min > max,
        // documenting the invariant for downstream consumers (e.g. validate).
        let json = r#"{"min": 1000.0, "max": 500.0}"#;
        let r: ValuationCapRange = serde_json::from_str(json).unwrap();
        assert!(r.min > r.max);
    }

    // --- WandeldarlehenScenario.extra catches unknown fields

    #[test]
    fn wandeldarlehen_scenario_flatten_captures_extra() {
        let json = r#"{"raise": 100000.0, "cap": 5000000.0, "custom_field": "foo"}"#;
        let s: WandeldarlehenScenario = serde_json::from_str(json).unwrap();
        assert_eq!(s.raise, Some(100_000.0));
        assert!(s.extra.contains_key("custom_field"));
    }

    // --- BankAccount + BankAccountRegistry round-trip

    #[test]
    fn bank_account_minimal_roundtrip() {
        let acc = BankAccount {
            key: None,
            name: "Operating".to_string(),
            bank: "Example Savings Bank".to_string(),
            iban_last4: Some("1234".to_string()),
            currency: IsoCurrency("EUR".to_string()),
            account_type: AccountType::Operating,
            status: StatusActive::Active,
            opened: Some(IsoDate("2024-01-01".to_string())),
            closed: None,
        };
        let json = serde_json::to_string(&acc).unwrap();
        // Wire field is `type`, not `account_type`.
        assert!(json.contains("\"type\":\"operating\""));
        let back: BankAccount = serde_json::from_str(&json).unwrap();
        assert_eq!(back, acc);
    }
}
