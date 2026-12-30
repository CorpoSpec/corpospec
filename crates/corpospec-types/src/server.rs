use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::financial::{BalanceSheet, CashFlow, IncomeStatement, PerEmployeeMonthlyCosts};

/// Forecast data for a specific quarter.
/// Shares the same financial statement structure as `FinancialModel`
/// (income_statement, balance_sheet, cash_flow, custom) plus
/// projection-specific fields (revenue, expenses, headcount projections).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Forecast {
    pub id: PathRef,
    pub period: Period,
    pub entity: PathRef,
    pub currency: IsoCurrency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_statement: Option<IncomeStatement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance_sheet: Option<BalanceSheet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_flow: Option<CashFlow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<ForecastCustom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revenue: Option<RevenueProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expenses: Option<ExpenseProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headcount: Option<HeadcountProjection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<Assumption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RevenueProjection {
    pub monthly: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ExpenseProjection {
    pub monthly: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HeadcountProjection {
    pub monthly: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Assumption {
    pub id: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalidation_condition: Option<String>,
}

// ---------------------------------------------------------------------------
// Forecast custom extension types
// ---------------------------------------------------------------------------

/// Typed custom extension data for `Forecast`.
///
/// Forecast custom fields vary across quarters (e.g. founding_timeline only
/// appears in Q2, revenue_breakdown appears from Q4 onward, seed_round only
/// in H1 2027). All fields are optional to accommodate this variance.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ForecastCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headcount_plan: Option<HeadcountForecast>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_employee_tool_costs: Option<PerEmployeeMonthlyCosts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founding_timeline: Option<FoundingTimeline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monthly_breakdown: Vec<MonthlyBreakdownEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_movement_reconciliation: Option<CashReconciliation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opex_classification: Option<OpexClassification>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub financing: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_of_revenue_breakdown: Option<CostOfRevenueBreakdown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_placeholders: Option<TaxPlaceholders>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_metrics_projected: Option<KeyMetricsProjected>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revenue_breakdown: Option<RevenueBreakdown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_round: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<Assumption>,
}

/// Per-month headcount forecast with hiring details.
///
/// Named `HeadcountForecast` (not `HeadcountPlan`) to disambiguate from the
/// canonical `people::HeadcountPlan` — that one is per-role with
/// `first_hire` / `target_count`, whereas this one is per-month-across-roles
/// with a flexible month map. Both types are `#[derive(ts_rs::TS)]`; giving
/// them distinct Rust names gives ts-rs distinct `.ts` output filenames
/// (previously both wrote to `HeadcountPlan.ts`, last-write-wins).
///
/// Month headcounts use a flexible map (keys are month names like "april",
/// "january") rather than a fixed schema, since the set of months varies
/// per forecast period.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HeadcountForecast {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<HeadcountDetail>,
    /// Per-month headcount counts (keys are lowercase month names).
    #[serde(flatten)]
    pub months: HashMap<String, serde_json::Value>,
}

/// Hiring detail for a single role within a headcount plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HeadcountDetail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salary_start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_salary_eur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_salary: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sozialversicherung_applicable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer_soc_monthly: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lohnbuchhaltung_monthly: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Catch-all for role-specific fields that vary between forecasts
    /// (e.g. `annual_salary_eur_pre_close`, `monthly_salary_sep_prorated`).
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// GmbH founding timeline milestones.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FoundingTimeline {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notary_beurkundung: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stammkapital_paid_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handelsregister_filing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steuernummer_expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_seed_wire_earliest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A single month's breakdown entry within a forecast.
///
/// Expense line items vary significantly between months and quarters
/// (different salary lines, one-time costs, etc.). The `expenses` field
/// uses `serde_json::Value` to accommodate this variance without
/// enumerating every possible expense key.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MonthlyBreakdownEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headcount: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revenue: Option<f64>,
    /// Expense line items. Keys vary per month (salary lines, one-time costs,
    /// tool bundles, etc.) so this uses a flexible JSON value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expenses: Option<serde_json::Value>,
    /// Cost of revenue breakdown for the month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_of_revenue: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_inflow: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starting_cash: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending_cash: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Cash movement reconciliation for a forecast period.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CashReconciliation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starting_cash: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_cash_opex: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending_cash: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Operating expense classification (R&D, G&A, S&M).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OpexClassification {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research_and_development: Option<OpexCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub general_and_administrative: Option<OpexCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sales_and_marketing: Option<OpexCategory>,
}

/// A single opex category with itemized breakdown.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OpexCategory {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Cost of revenue breakdown for a forecast period.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CostOfRevenueBreakdown {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gross_margin: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_margin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_cost_assumptions: Option<TokenCostAssumptions>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monthly: Vec<serde_json::Value>,
    /// Catch-all for quarter-specific total fields (e.g. `q2_actual`, `q3_actual`, `h1_total`).
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Token cost assumptions for cost-of-revenue modelling.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TokenCostAssumptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_mix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average_per_customer_eur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_hit_rate_target: Option<f64>,
}

/// German corporate tax placeholders.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxPlaceholders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub koerperschaftsteuer: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solidaritaetszuschlag: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gewerbesteuer: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Key metrics projected for a forecast period.
///
/// Metric categories (burn_rate, runway, customers, mrr, arr_run_rate)
/// vary between forecast periods and contain ad-hoc month-level fields.
/// Uses `serde_json::Value` per metric to accommodate this variance.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KeyMetricsProjected {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burn_rate: Option<MetricProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runway: Option<MetricProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customers: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mrr: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arr_run_rate: Option<serde_json::Value>,
}

/// A projected metric with a PathRef metric reference and per-month values.
///
/// Per-month values use ad-hoc keys (e.g. `april`, `january`, `at_quarter_end`)
/// that vary per forecast period, captured via `extra`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MetricProjection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Per-month or per-period values (e.g. `april: -4104`, `at_quarter_end: 9`).
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Revenue breakdown with pricing tiers and monthly customer counts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RevenueBreakdown {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pricing: Option<RevenueBreakdownPricing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monthly: Vec<RevenueBreakdownMonth>,
}

/// Pricing tier definitions within a revenue breakdown.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RevenueBreakdownPricing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_tier_monthly_eur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leadership_tier_monthly_eur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Monthly revenue breakdown entry with customer counts and tier revenue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RevenueBreakdownMonth {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_customers: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leadership_customers: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_revenue: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leadership_revenue: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_mrr: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A single metric snapshot at a point in time.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MetricSnapshot {
    pub metric: PathRef,
    pub date: IsoDate,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Journal entry metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JournalEntry {
    pub date: IsoDate,
    pub slug: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<JournalSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum JournalSource {
    Manual,
    VoiceMemo,
    AgentGenerated,
}

/// A 1-3-1 briefing produced by the night shift.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Briefing {
    pub date: IsoDate,
    pub issue: String,
    pub severity: IssueSeverity,
    pub situation: String,
    pub options: Vec<BriefingOption>,
    pub recommendation: BriefingRecommendation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IssueSeverity {
    Critical,
    Important,
    Informational,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BriefingOption {
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub risks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_requirements: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BriefingRecommendation {
    pub option_index: usize,
    pub reasoning: String,
}
