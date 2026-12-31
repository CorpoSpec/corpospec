use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// People custom extensions (typed replacement for Custom = serde_json::Value)
// ---------------------------------------------------------------------------

/// Directors & Officers (D&O) insurance details attached to a person.
///
/// Captures whether D&O coverage is contractually required, the coverage
/// ceiling, and an estimate of the annual premium so that compensation
/// reporting can reason about total employer cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DOInsurance {
    /// Whether D&O insurance is contractually required for this person.
    ///
    /// Field name retained for YAML compatibility; the adjacent JSON Schema
    /// keyword `required` on object properties is unrelated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Coverage ceiling in EUR (aggregate, annual).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub coverage_eur: Option<i64>,
    /// Estimated annual premium in EUR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub annual_premium_eur_estimate: Option<i64>,
}

/// Type of contractual relationship between a person and an organisation.
///
/// Includes the German-law specific values (`angestellte`, `geschaeftsfuehrer`,
/// `minijob-520`, `werkstudent`) alongside internationally common categories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum EmploymentType {
    /// Standard German dependent employee (Arbeitsvertrag, § 611a BGB).
    Angestellte,
    /// Managing director of a GmbH (statutory organ under GmbHG).
    Geschaeftsfuehrer,
    /// Full-time salaried employee (generic).
    FullTime,
    /// Part-time salaried employee.
    PartTime,
    /// German Minijob (geringfügige Beschäftigung up to €520 / month).
    #[serde(rename = "minijob-520")]
    Minijob520,
    /// German Werkstudent (tertiary-student employment status).
    Werkstudent,
    /// Independent contractor (Werkvertrag / Dienstvertrag).
    Contractor,
    /// Freelance worker (selbstständig, 1099-equivalent).
    Freelance,
    /// Internship (Praktikum).
    Intern,
    /// Advisor or board observer (non-employee).
    Advisor,
    /// Fallback for contractual arrangements not covered above.
    Other,
}

/// Typed extension fields for Person.
///
/// Holds per-person payroll, insurance, and compliance metadata that does not
/// belong on the W3C-aligned core `Person` record. Every field is optional —
/// companies may omit any field not relevant to their jurisdiction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PersonCustom {
    /// Contractual employment type (see `EmploymentType`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_type: Option<EmploymentType>,
    /// PathRef to the legal template backing this person's contract
    /// (e.g. `legal/templates/geschaeftsfuehrer-anstellungsvertrag`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub employment_contract: Option<PathRef>,
    /// ISO 3166-1 alpha-2 country code of the person's tax residency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_residency: Option<IsoCountry>,
    /// Date on which compensation begins to accrue.
    ///
    /// May differ from `Person.start_date`: a Geschäftsführer may assume the
    /// role on day N but defer paid compensation until pre-seed close on
    /// day N+M. When both are present, `compensation_start_date` wins for
    /// payroll calculations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensation_start_date: Option<IsoDate>,
    /// Annual gross compensation in EUR before the pre-seed trigger fires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub compensation_pre_pre_seed_eur: Option<i64>,
    /// Annual gross compensation in EUR after the pre-seed trigger fires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub compensation_post_pre_seed_eur: Option<i64>,
    /// Health insurance arrangement for this person (prose; German law
    /// distinguishes gesetzliche vs. private Krankenversicherung, with
    /// election rules for Geschäftsführer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_insurance: Option<String>,
    /// Statutory social-insurance (Sozialversicherung) status under German
    /// law. Free-form because real records mix single tokens (`pflichtig`,
    /// `exempt`) with explanatory prose citing § 7a SGB IV statusfeststellung
    /// outcomes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sozialversicherung_status: Option<String>,
    /// Statutory pension (Rentenversicherung) arrangement. Free-form prose
    /// because values range from `pflichtig` to "voluntary (recommended for
    /// long-term tax optimization)" with supporting reasoning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rentenversicherung: Option<String>,
    /// Directors & Officers insurance attached to this person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d_o_insurance: Option<DOInsurance>,
}

/// Event that triggers the post-pre-seed compensation tier to activate.
///
/// Stored as a machine-readable discriminator so downstream tooling can
/// reason about compensation scenarios without parsing prose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum CompensationTrigger {
    /// Closing of a pre-seed funding round.
    PreSeedClose,
    /// Closing of a seed funding round.
    SeedClose,
    /// Achievement of a named revenue threshold.
    RevenueThreshold,
    /// Legal formation of the employing entity.
    Formation,
    /// Any other trigger documented in prose on the role record.
    Custom,
}

/// Compensation schedule for a role.
///
/// Encodes a two-tier plan: an initial (`pre_pre_seed_*`) rate, followed by
/// a higher (`post_pre_seed_*`) rate that activates on a named trigger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompensationSchedule {
    /// ISO 4217 currency of every monetary field below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<IsoCurrency>,
    /// Annual gross compensation in the pre-trigger period (currency units).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub pre_pre_seed_eur: Option<i64>,
    /// ISO date on which the pre-trigger compensation tier starts to accrue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_pre_seed_start_date: Option<IsoDate>,
    /// Annual gross compensation in the post-trigger period (currency units).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub post_pre_seed_eur: Option<i64>,
    /// Event that activates the post-trigger tier (see `CompensationTrigger`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_pre_seed_trigger: Option<CompensationTrigger>,
}

/// Employer social-insurance contribution breakdown (German system).
///
/// All percentages are expressed as a fraction of gross salary, 0.0–100.0.
/// These are employer-side contributions; employee-side is mirrored via
/// deductions on the payslip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EmployerContributions {
    /// Employer share of statutory pension insurance (Rentenversicherung),
    /// percent of gross salary. Scope: Germany (§§ 157–169 SGB VI).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub rentenversicherung_pct: Option<f64>,
    /// Employer share of statutory health insurance (Krankenversicherung),
    /// percent of gross salary. Scope: Germany (§ 249 SGB V).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub krankenversicherung_pct: Option<f64>,
    /// Employer share of unemployment insurance (Arbeitslosenversicherung),
    /// percent of gross salary. Scope: Germany (§ 346 SGB III).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub arbeitslosenversicherung_pct: Option<f64>,
    /// Employer share of long-term care insurance (Pflegeversicherung),
    /// percent of gross salary. Scope: Germany (§ 58 SGB XI).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub pflegeversicherung_pct: Option<f64>,
    /// Estimated employer accident-insurance contribution (Unfallversicherung),
    /// percent of gross salary. Scope: Germany (§ 150 SGB VII). Rate varies
    /// by Berufsgenossenschaft risk class — estimate only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub unfallversicherung_pct_estimate: Option<f64>,
}

/// Time allocation option for a role that splits work across projects or companies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TimeAllocationOption {
    /// Split expressed as `X/Y` where `X` is the employer's share of time
    /// and `Y` is the share for the incumbent's own company (e.g. `70/30`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<String>,
    /// Free-form description of when this split is appropriate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Model governing how a role's time is allocated between competing work
/// streams.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum TimeAllocationModel {
    /// Split between product work for the employer and work for the
    /// incumbent's own company (Forward-Deployed Founder model).
    FdfSplit,
    /// Fixed hours per week (e.g. standard 40h full-time).
    TimeBased,
    /// Allocation drifts with active projects.
    ProjectBased,
    /// Negotiated case-by-case between employer and role incumbent.
    Negotiated,
    /// Any other model documented in prose.
    Other,
}

/// Time allocation plan for a role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TimeAllocation {
    /// Allocation model (see `TimeAllocationModel`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<TimeAllocationModel>,
    /// Default option from `options` (typically the `split` string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Permissible split configurations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<TimeAllocationOption>,
}

/// Role requirements (must-have / nice-to-have skills and traits).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RoleRequirements {
    /// Requirements the incumbent must satisfy to qualify for the role.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub must_have: Vec<String>,
    /// Preferred but not required qualifications.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nice_to_have: Vec<String>,
}

/// Scheinselbstaendigkeit risk safeguards.
///
/// Under German law (§ 7 SGB IV), an apparently self-employed contractor may
/// be reclassified as a dependent employee if integration with the employer
/// is too deep. This record documents the mitigation strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ScheinselbstaendigkeitSafeguards {
    /// Statutory basis cited (e.g. `§ 7 Abs. 4 SGB IV`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<String>,
    /// Prose describing the residual risk after mitigations apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_assessment: Option<String>,
    /// Concrete mitigation clauses — free-form prose because real
    /// mitigations combine legal requirements with operational commitments
    /// (e.g. attestation cadence, revenue-mix thresholds).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_mitigation: Vec<String>,
}

crate::portable::portable_text! {
    "IpBoundaries", employer_work, unstarter_work;
/// IP boundary definitions for a role.
///
/// Relevant when the incumbent performs work for multiple legal entities
/// (e.g. a founder operating a separate company in parallel).
pub struct IpBoundaries {
    /// Describe the work assigned to the employer. Verify the actual
    /// assignment against the contract before relying on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer_work: Option<String>,
    /// Historical spelling of `employer_work`. Supply only one spelling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unstarter_work: Option<String>,
    /// Prose describing what IP remains with the role incumbent's own
    /// company.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_company_work: Option<String>,
    /// Prose describing the separation mechanism (IP-separation clause,
    /// non-compete exclusions, time-logging, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separation: Option<String>,
    /// PathRef to the contract template that encodes these boundaries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub template: Option<PathRef>,
}
}

/// Headcount plan for a role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HeadcountPlan {
    /// Target date for the first hire into this role. Prose is accepted to
    /// carry gating context (e.g. "post pre-seed close") that a pure date
    /// would erase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_hire: Option<String>,
    /// Target count of filled positions at plan horizon. Prose is accepted
    /// to carry ranges (e.g. "2–3 instructors in the first 12 months").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_count: Option<String>,
}

/// Lifecycle status of a `Role` record.
///
/// Distinct from `StatusActive` (which models entities such as companies or
/// products): here we track the hiring lifecycle of an individual seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RoleCustomStatus {
    /// Role exists on the plan but recruiting has not started.
    Planned,
    /// Role is actively recruiting.
    Open,
    /// Recruiting is temporarily paused.
    OnHold,
    /// Role is filled by at least one incumbent.
    Filled,
    /// Role was cancelled before being filled.
    Closed,
    /// Role was filled and later retired; kept for historical reference.
    Archived,
}

/// Typed extension fields for Role.
///
/// Covers employment terms, compensation, hiring plans and work allocation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RoleCustom {
    /// ISO 3166-1 alpha-2 country code of the employing jurisdiction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_jurisdiction: Option<IsoCountry>,
    /// PathRef to the legal entity that employs this role (e.g.
    /// `entity/acme-corp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub employment_entity: Option<PathRef>,
    /// Contractual employment type (see `EmploymentType`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_type: Option<EmploymentType>,
    /// PathRef to the legal template backing this contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub employment_contract: Option<PathRef>,
    /// Two-tier compensation schedule tied to a funding trigger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensation_schedule: Option<CompensationSchedule>,
    /// Midpoint of the compensation band, in EUR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub compensation_midpoint_eur: Option<i64>,
    /// Prose describing conditions tying vesting to continued service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vesting_tie: Option<String>,
    /// Non-cash benefits attached to the role.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub benefits: Vec<String>,
    /// Statutory social-insurance status (see
    /// `PersonCustom.sozialversicherung_status` for rationale on the
    /// free-form type).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sozialversicherung_status: Option<String>,
    /// Aggregate estimate of employer-side social-insurance contributions
    /// as a percentage of gross salary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub employer_contributions_pct_estimate: Option<f64>,
    /// Breakdown of employer-side contributions (German system).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employer_contributions_breakdown: Option<EmployerContributions>,
    /// Prose range of Virtual Stock Option Plan (VSOP) grants for this role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vsop_grant_range: Option<String>,
    /// Prose describing the VSOP vesting schedule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vsop_vesting: Option<String>,
    /// PathRef to the VSOP contract template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub vsop_template: Option<PathRef>,
    /// Target start for hiring into this role.
    ///
    /// Union type: may be a plain ISO date string, a date annotated with
    /// trailing prose (e.g. `"2026-09-01 (post pre-seed close)"`), or a
    /// structured object keying multiple slots (e.g.
    /// `{ hire_1: "2026-09-15", hire_2: "2027-01-15" }`). A stricter type
    /// would truncate real annotations or reject the multi-slot shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hiring_start_target: Option<serde_json::Value>,
    /// Prose note on compliance with the statutory minimum wage
    /// (§ 1 MiLoG, Germany — currently €12.82/hour).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_wage_compliance: Option<String>,
    /// Prose describing IP assignment terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_assignment: Option<String>,
    /// PathRef to the BDR that authorises this role (e.g.
    /// `governance/decisions/0006-hiring-plan`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_reference: Option<PathRef>,
    /// Lifecycle state of the role (see `RoleCustomStatus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<RoleCustomStatus>,
    /// Integer priority ordering within the hiring plan (`1` = highest).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub hiring_priority: Option<i64>,
    /// PathRef to another role that must be filled before this one (or to
    /// a milestone under `governance/`). Observed values are role PathRefs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role", "roadmap-initiative"])))]
    pub hiring_after: Option<PathRef>,
    /// Free-form description of the role's remit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Role-specific requirements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirements: Option<RoleRequirements>,
    /// Time-allocation plan (relevant where a role splits time across
    /// multiple workstreams).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_allocation: Option<TimeAllocation>,
    /// Scheinselbstaendigkeit risk safeguards (Germany-specific).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheinselbstaendigkeit_safeguards: Option<ScheinselbstaendigkeitSafeguards>,
    /// IP boundary rules for multi-entity work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_boundaries: Option<IpBoundaries>,
    /// Multi-hire headcount plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headcount_plan: Option<HeadcountPlan>,
    /// Prose note on how the role scales as the company grows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaling_note: Option<String>,
}

/// Entry in the org-level hiring timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct HiringTimelineEntry {
    /// PathRef to the role being filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: Option<PathRef>,
    /// PathRef to the person filling the role (if known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: Option<PathRef>,
    /// Committed start date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<IsoDate>,
    /// Date at which compensation begins to accrue (may differ from
    /// `start_date`; see `PersonCustom.compensation_start_date`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensation_start_date: Option<IsoDate>,
    /// Short label that disambiguates multiple instances of the same role
    /// (e.g. `Instructor #1`, `Instructor #2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Target start date when `start_date` is not yet committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date_target: Option<IsoDate>,
}

/// Future subsidiary planned by the organization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FutureSubsidiary {
    /// Working name of the planned subsidiary. Required: the record has no
    /// purpose without a named target entity.
    pub name: String,
    /// Lifecycle status — prose because real values combine a state word
    /// with an explanatory clause (e.g. "Deferred — modelling post-pre-seed
    /// close").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Prose describing the strategic purpose of the subsidiary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// Typed extension fields for OrgStructure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OrgCustom {
    /// PathRef to the legal entity that employs everyone in this structure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub employment_entity: Option<PathRef>,
    /// ISO 3166-1 alpha-2 country code of the employing jurisdiction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_jurisdiction: Option<IsoCountry>,
    /// Ordered hiring plan across roles and time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hiring_timeline: Vec<HiringTimelineEntry>,
    /// Planned future subsidiary (currently modelled as singular — upgrade
    /// to `Vec<FutureSubsidiary>` when multi-subsidiary plans appear).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub future_subsidiary: Option<FutureSubsidiary>,
}

// ---------------------------------------------------------------------------

/// Person name.
///
/// `given` and `family` follow RFC 6350 vCard semantics. `full` is stored
/// explicitly rather than derived so that cultures with non-concatenative
/// name formats (e.g. family-name-first, particles, patronymics) can
/// present the preferred display form without rule-based reconstruction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PersonName {
    /// Given (first) name.
    pub given: String,
    /// Family (surname) name.
    pub family: String,
    /// Preferred display form of the full name.
    pub full: String,
}

/// Person employment status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum PersonStatus {
    /// Actively employed.
    Active,
    /// No longer employed.
    Departed,
    /// Employed but temporarily away (parental leave, sabbatical, etc.).
    OnLeave,
    /// Offer accepted but start date is in the future.
    Planned,
}

/// Person record aligned with vCard/jCard (RFC 6350) and W3C ORG Membership.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Person {
    /// PathRef of this record (e.g. `people/team/alex-chen`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// W3C ORG / schema.org type discriminator. Currently always `"Person"`.
    #[serde(rename = "type")]
    pub person_type: String,
    /// Person's name in RFC 6350 vCard form.
    pub name: PersonName,
    /// Primary email address.
    #[cfg_attr(feature = "schema", schemars(extend("format" = "email")))]
    pub email: String,
    /// PathRef to the `Role` this person holds (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: Option<PathRef>,
    /// Organisational unit (id of an `OrgUnit` within `people/org`). This is
    /// a local identifier, not a PathRef — the unit set is defined on
    /// `OrgStructure.units[].id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// PathRef to the legal entity that employs this person (e.g.
    /// `entity/acme-corp`, `entity/acme-eu-gmbh`). Distinct from `unit`,
    /// which names the organisational unit within that entity. Cross-repo
    /// aliases resolve when `Manifest.connected_repos` declares the alias.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub employer: Option<PathRef>,
    /// First day of employment (may precede `compensation_start_date` when
    /// initial service is uncompensated).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<IsoDate>,
    /// Last day of employment. `null` while active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<IsoDate>,
    /// Date of birth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_of_birth: Option<IsoDate>,
    /// Personal (non-work) postal address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personal_address: Option<PostalAddress>,
    /// Primary phone number in E.164-compatible form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(extend("pattern" = "^\\+?[0-9 ()\\-.]{6,20}$"))
    )]
    pub phone: Option<String>,
    /// Lifecycle status.
    pub status: PersonStatus,
    /// PathRef to this person's stakeholder record in the cap table (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder"])))]
    pub equity: Option<PathRef>,
    /// Short prose biography or summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    /// Typed custom extension fields (payroll, insurance, compliance).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<PersonCustom>,
}

/// Role level in the organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RoleLevel {
    /// Executive / C-level (CEO, CTO, CFO, Geschäftsführer).
    CSuite,
    /// Vice President.
    Vp,
    /// Director level — manages managers or a large function.
    Director,
    /// Lead — leads a small team or workstream without a formal management
    /// title.
    Lead,
    /// Individual contributor.
    Ic,
    /// Partner — professional-services or law-firm partnership rank.
    Partner,
    /// Associate — early-career professional-services or legal role.
    Associate,
    /// Principal — senior IC or senior consultant.
    Principal,
    /// Manager — first-line people manager.
    Manager,
    /// Supervisor — shift or small-team supervisor (blue-collar/ops).
    Supervisor,
    /// Foreman — site-level team lead (construction, trades).
    Foreman,
    /// Technician — skilled-trade IC.
    Technician,
    /// Fellow — research or academic appointment.
    Fellow,
    /// Resident — trainee clinical or research appointment.
    Resident,
}

/// Compensation band.
///
/// Callers are expected to ensure `min <= max`. JSON Schema cannot express
/// cross-field numeric inequalities without `allOf`/`oneOf` gymnastics; the
/// invariant is documented here and enforced by `corpospec-validate`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompensationBand {
    /// ISO 4217 currency of `min` and `max`.
    pub currency: IsoCurrency,
    /// Lower bound of the band, in currency units.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub min: f64,
    /// Upper bound of the band, in currency units. Must be `>= min`.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub max: f64,
    /// Equity component of total compensation. Prose because real records
    /// carry single percentages (`"60%"`), ranges (`"0.1-0.3%"`), and
    /// annotated percentages (`"100% (direct personal holding)"`). A
    /// stricter numeric type would truncate or reject every real record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equity_percentage: Option<String>,
    /// Prose annotation (midpoint guidance, market context, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Role definition aligned with W3C ORG Post and Role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Role {
    /// PathRef of this record (e.g. `people/roles/cto`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Human-readable title as it would appear on a business card
    /// (e.g. `"Chief Technology Officer"`).
    pub title: String,
    /// Short uppercase code used in diagrams and cap-table shorthand
    /// (e.g. `"CTO"`, `"GF"`, `"CEO"`). Optional — not every role has a
    /// stable abbreviation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z][A-Za-z0-9-]{0,7}$")))]
    pub abbreviation: Option<String>,
    /// Id of the `OrgUnit` this role lives in. Local identifier (not a
    /// PathRef) because the unit set is defined inline on `OrgStructure`.
    pub unit: String,
    /// PathRef of the role this role reports to. `None` only for the
    /// top-of-hierarchy role (e.g. Geschäftsführer, CEO).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub reports_to: Option<PathRef>,
    /// Seniority level (see `RoleLevel`).
    pub level: RoleLevel,
    /// List of responsibilities owned by this role. Mirrors
    /// `OrgUnit.planned_roles`: a unit's planned roles are realised here.
    pub responsibilities: Vec<String>,
    /// Approved headcount for this role. `0` means "approved but unfilled".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub headcount: Option<i64>,
    /// Compensation band for the role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensation_band: Option<CompensationBand>,
    /// Typed custom extension fields (employment, benefits, hiring plan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<RoleCustom>,
}

/// Organization type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum OrgType {
    /// A legally constituted organization (W3C ORG `FormalOrganization`).
    FormalOrganization,
    /// A sub-unit within a formal organization (W3C ORG `OrganizationalUnit`).
    OrganizationalUnit,
}

/// Work-location model for an `OrgUnit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum OrgUnitSite {
    /// Fully remote.
    Remote,
    /// Hybrid — mix of remote and onsite.
    Hybrid,
    /// Onsite at a physical office.
    Onsite,
    /// Any other arrangement (co-working, client site, etc.).
    Other,
}

/// Organizational unit within the structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OrgUnit {
    /// Local identifier of this unit (e.g. `executive`, `engineering`).
    /// Referenced by `Person.unit` and `Role.unit`.
    pub id: String,
    /// W3C ORG type discriminator. Almost always
    /// `OrgType::OrganizationalUnit` for sub-units.
    #[serde(rename = "type")]
    pub unit_type: OrgType,
    /// Human-readable name of the unit (e.g. `"Engineering"`).
    pub name: String,
    /// PathRef to the role that heads (manages) this unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub head: Option<PathRef>,
    /// Direct reports of the unit head (excluding the head itself).
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role", "person"])))]
    pub members: Vec<PathRef>,
    /// Role PathRefs that are planned but not yet filled in this unit.
    /// Realised by `Role.responsibilities` on the respective role records.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub planned_roles: Vec<PathRef>,
    /// Work-location model of the unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<OrgUnitSite>,
}

/// Organizational structure aligned with W3C ORG ontology.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OrgStructure {
    /// PathRef of this record (conventionally `people/org`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// W3C ORG type discriminator. For the root record this is always
    /// `FormalOrganization`.
    #[serde(rename = "type")]
    pub org_type: OrgType,
    /// Legal / display name of the organization (e.g. `"Acme GmbH"`).
    pub name: String,
    /// PathRef to the legal entity that owns this structure.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Sub-units of the organization.
    #[serde(default)]
    pub units: Vec<OrgUnit>,
    /// Typed custom extension fields (employment defaults, hiring timeline).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<OrgCustom>,
}
