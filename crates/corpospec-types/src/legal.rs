use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// Legal custom extension types
// ---------------------------------------------------------------------------

/// Typed custom extension data for `LegalActionItem`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LegalActionItemCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    /// Entity PathRef reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_estimate_eur: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<String>,
}

/// Data processing agreement (DPA) execution status for a processor under Art. 28 GDPR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum DpaStatus {
    /// DPA is executed and in force.
    Signed,
    /// DPA is required and drafted but not yet executed.
    Pending,
    /// DPA is under negotiation with the counterparty.
    InNegotiation,
    /// Controller has determined no DPA is needed (e.g. no personal data exchanged).
    NotRequired,
    /// DPA was executed but has lapsed.
    Expired,
    /// Processor relationship has ended.
    Terminated,
    /// Catch-all for statuses not covered above; prefer a specific variant when possible.
    Other,
}

/// A data processor entry in a data protection policy.
///
/// Represents a sub-processor under Art. 28 GDPR. Name and service identify the
/// vendor; `dpa_status` tracks the Auftragsverarbeitungsvertrag (DPA) lifecycle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataProcessor {
    /// Legal name of the processor (e.g. "Supabase", "Anthropic").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Human-readable description of the service provided (e.g. "auth, database, storage").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// DPA execution status per Art. 28 GDPR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpa_status: Option<DpaStatus>,
    /// Categories of personal data processed (e.g. "user account", "telemetry").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_categories: Vec<String>,
    /// Primary hosting region or country for the processed data (e.g. "EU (Frankfurt)", "US").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosting_region: Option<String>,
}

/// Typed custom extension data for `Policy`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PolicyCustom {
    /// Sub-processors covered by this policy, tracked for Art. 28 GDPR compliance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processors: Vec<DataProcessor>,
}

// ---------------------------------------------------------------------------
// Privacy classification (legal/privacy-classification.yaml)
// ---------------------------------------------------------------------------

/// Method used to gate users by age at sign-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AgeVerificationMethod {
    /// User is asked to enter a date of birth; input is not independently
    /// verified. Acceptable for COPPA-grade age-gating per FTC guidance
    /// when combined with a non-coercive, neutral flow.
    SelfDeclaredDob,
    /// Age range selection from a bucketed dropdown (e.g. 13-17, 18+).
    SelfDeclaredAgeRange,
    /// Third-party age estimation / verification (e.g. Yoti, Incode).
    /// `provider` is the service name.
    ThirdPartyEstimation { provider: String },
    /// Government-ID verification (passport, national id). Required for
    /// some regulated contexts (gambling-adjacent products, high-risk
    /// fintech).
    GovernmentId,
    /// Parental consent flow (verified by a trusted proxy) per COPPA §
    /// 312.5. `flow` is a short label (e.g. `"verified-credit-card"`,
    /// `"signed-consent-form"`, `"video-conference-verification"`).
    ParentalConsent { flow: String },
}

/// Age-gate rules applied at sign-up or first-use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AgeGate {
    /// Minimum age required to use the unrestricted product experience.
    /// Typically 13 (US/COPPA), 16 (EU/GDPR-K), or the jurisdiction-specific
    /// minimum where the product targets children.
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = 21)))]
    pub minimum_age: i64,
    /// How the age is established.
    pub verification: AgeVerificationMethod,
    /// Which product surfaces the age-gate guards (e.g.
    /// `["sign-up", "behavioural-ads", "social-feed"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gated_surfaces: Vec<String>,
    /// Behaviour when a user fails the gate (e.g.
    /// `"redirect to parental-consent flow"`, `"disable in-app purchases"`,
    /// `"show restricted experience"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_behaviour: Option<String>,
}

/// Privacy classification for a B2C product. Aggregates the regulatory flags
/// and store-compliance signals that drive age-gate logic, ad-targeting
/// policy, and store-listing content ratings.
///
/// Scope: one per product (or per tenant for single-product shops). Lives
/// at `legal/privacy-classification.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PrivacyClassification {
    /// PathRef of this record (conventionally `legal/privacy-classification`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Product the classification applies to (PathRef to a `product/*.yaml`).
    /// Optional for single-product tenants where the mapping is implicit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    /// Effective date of this classification.
    pub as_of: IsoDate,
    /// Whether the product is subject to COPPA (Children's Online Privacy
    /// Protection Act, US, 15 U.S.C. §§ 6501–6506). True iff the product
    /// is directed at children under 13 or has actual knowledge that it
    /// collects personal information from children under 13.
    pub coppa: bool,
    /// Whether the product is subject to GDPR-K (Art. 8 GDPR — children's
    /// data). Member-state minimum ages range 13–16; see `gdpr_k_minimum_age`.
    pub gdpr_kids: bool,
    /// Minimum age used for GDPR-K parental-consent branching. Default is
    /// the strictest EU member-state threshold (16). Tenants operating in
    /// member states with lower minimums may override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 13, max = 16)))]
    pub gdpr_k_minimum_age: Option<i64>,
    /// Structured age-gate configuration, when one is applied at sign-up.
    /// `None` means no age gate exists (e.g. B2B products where authors
    /// explicitly declare the audience is adult-only by contract).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_gate: Option<AgeGate>,
    /// App Store / Play Store content rating (e.g. `"4+"`, `"12+"`, `"17+"`,
    /// `"Everyone"`, `"Teen"`, `"Mature"`). Values depend on the store and
    /// rating body (ESRB, PEGI, USK, CERO).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_store_content_rating: Option<String>,
    /// Google AdMob content-filter category (e.g. `"G"`, `"PG"`, `"T"`,
    /// `"MA"`) or the strictest category when multiple surfaces are served.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admob_category_filter: Option<String>,
    /// PathRef to a `legal/policy-docs/*.yaml` privacy / children policy
    /// document that encodes the public-facing prose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["policy-doc"])))]
    pub policy: Option<PathRef>,
    /// PathRefs to BDRs that rationalise the classification
    /// (e.g. `governance/decisions/0011-coppa-posture`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    /// Free-form notes (e.g. "COPPA-safe because behavioural targeting
    /// disabled at the AdMob account level for the under-13 surface").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Control implementation status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ControlStatus {
    Planned,
    Implemented,
    Partial,
    NotApplicable,
}

/// Component type in a control implementation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ComponentType {
    Service,
    Process,
    Policy,
    Hardware,
    Software,
}

/// Component of a control implementation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ControlComponent {
    /// Human-readable identifier of the component (e.g. "Privacy Policy", "Datadog").
    pub name: String,
    /// Component category aligned with OSCAL component definition model.
    #[serde(rename = "type")]
    pub component_type: ComponentType,
    /// How this component contributes to the control — one sentence explaining its role.
    pub role: String,
}

/// Control implementation details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ControlImplementation {
    pub description: String,
    #[serde(default)]
    pub components: Vec<ControlComponent>,
}

/// Evidence type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum EvidenceType {
    Configuration,
    Process,
    Document,
    Screenshot,
    Log,
}

/// Evidence record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Evidence {
    /// Artifact category of the evidence.
    #[serde(rename = "type")]
    pub evidence_type: EvidenceType,
    /// Location of the evidence artifact. Accepts (in order of preference):
    /// a CorpoSpec PathRef (e.g. `legal/policies/privacy-policy`), a repository-relative
    /// filesystem path (e.g. `legal/policies/privacy-policy.md`), a URI, or a content hash.
    pub path: String,
}

/// SOC2 mapping entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Soc2Mapping {
    /// SOC 2 Trust Services Criteria identifier (e.g. `CC6.1`, `CC7.2`).
    pub criteria: String,
    /// Human-readable summary of the criterion and how this control addresses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// ISO 27001 mapping entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Iso27001Mapping {
    /// ISO/IEC 27001:2022 Annex A control identifier (e.g. `A.9.1.1`, `A.18.1.4`).
    pub control: String,
    /// Human-readable summary of the control and how the implementation addresses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// GDPR article mapping entry.
///
/// Stub type — prefer adding structured fields (article, paragraph, subject-right) in a
/// future pass once GDPR mappings are authored in real YAML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GdprMapping {
    /// GDPR article reference (e.g. `Art. 5(1)(c)`, `Art. 32`).
    pub article: String,
    /// Human-readable summary of the article and how the implementation addresses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// NIST Cybersecurity Framework mapping entry.
///
/// Stub type — structured subcategory fields can be added in a future pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NistCsfMapping {
    /// NIST CSF subcategory identifier (e.g. `ID.AM-1`, `PR.AC-4`).
    pub subcategory: String,
    /// Human-readable summary of the subcategory and how the implementation addresses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// CIS Controls mapping entry.
///
/// Stub type — structured safeguard fields can be added in a future pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CisMapping {
    /// CIS Controls v8 safeguard identifier (e.g. `1.1`, `4.2`).
    pub safeguard: String,
    /// Human-readable summary of the safeguard and how the implementation addresses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Control catalog that defines the control identifier space.
///
/// The `control_id` on `SecurityControl` is interpreted against this catalog;
/// e.g. ISO 27001 uses `A.X.Y` identifiers, SOC 2 uses `CCx.y`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ControlCatalog {
    /// ISO/IEC 27001 Annex A (information security management).
    Iso27001,
    /// AICPA SOC 2 Trust Services Criteria.
    Soc2,
    /// EU General Data Protection Regulation (Regulation 2016/679).
    Gdpr,
    /// US Health Insurance Portability and Accountability Act.
    Hipaa,
    /// Payment Card Industry Data Security Standard.
    PciDss,
    /// CIS Controls (Center for Internet Security).
    Cis,
    /// NIST Cybersecurity Framework.
    NistCsf,
    /// NIST Special Publication 800-53.
    Nist80053,
    /// ISACA COBIT framework.
    Cobit,
    /// Catalog not covered by a specific variant. Prefer a specific variant when possible.
    Other,
}

/// Security control implementation aligned with OSCAL component definition model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Security Control"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SecurityControl {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Catalog-specific control identifier. The expected format depends on `catalog`:
    /// ISO 27001 uses `A.X.Y` (e.g. `A.9.1.1`), SOC 2 uses `CCx.y` (e.g. `CC6.1`),
    /// NIST 800-53 uses `AC-1` etc. Free-form string to accommodate any catalog.
    pub control_id: String,
    /// Catalog that defines `control_id`. Use a specific variant when available.
    pub catalog: ControlCatalog,
    /// Short human-readable title of the control (e.g. "Access Control Policy").
    pub title: String,
    pub status: ControlStatus,
    /// Description of how the control is implemented plus the components that realise it.
    /// Controls without an `implementation` are incomplete; populate this once the control
    /// moves beyond `planned`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation: Option<ControlImplementation>,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_assessed: Option<IsoDate>,
    /// Party that assessed the control. Accepts a CorpoSpec PathRef into `people/**`
    /// (e.g. `people/team/alex-chen`) or an RFC 5321 email address for external assessors.
    /// Required for audit trail — omit only for self-attestations that have not yet been reviewed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assessor: Option<String>,
    #[serde(default)]
    pub soc2_mapping: Vec<Soc2Mapping>,
    #[serde(default)]
    pub iso27001_mapping: Vec<Iso27001Mapping>,
    /// GDPR article mappings for controls that address data protection obligations.
    #[serde(default)]
    pub gdpr_mapping: Vec<GdprMapping>,
    /// NIST Cybersecurity Framework subcategory mappings.
    #[serde(default)]
    pub nist_csf_mapping: Vec<NistCsfMapping>,
    /// CIS Controls safeguard mappings.
    #[serde(default)]
    pub cis_mapping: Vec<CisMapping>,
}

/// Contract type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ContractType {
    CustomerAgreement,
    Vendor,
    Employment,
    #[serde(rename = "nda")]
    Nda,
    Partnership,
    Service,
    License,
    Lease,
    Loan,
    Franchise,
    Construction,
    Consulting,
    Government,
    Insurance,
    Supply,
    Distribution,
}

/// Employment contract subtype.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ContractSubtype {
    ManagingDirector,
    Employee,
    Minijob,
    Freelance,
}

/// Social insurance obligation status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum SocialInsuranceStatus {
    Mandatory,
    Exempt,
    Voluntary,
}

/// Tax treatment of a benefit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum TaxTreatment {
    TaxFree,
    FlatRate,
    Taxable,
}

/// Benefit type classification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BenefitType {
    Transport,
    Equipment,
    Internet,
    NonCash,
    Health,
    Recovery,
    Meals,
    Training,
    Pension,
    Other,
}

/// Base salary component of compensation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BaseSalary {
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub amount: f64,
    pub currency: IsoCurrency,
    pub frequency: PaymentFrequency,
}

/// Variable compensation component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VariableCompensation {
    #[serde(rename = "type")]
    pub variable_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub percentage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub cap_percentage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A single employment benefit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Benefit {
    #[serde(rename = "type")]
    pub benefit_type: BenefitType,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<ContractValue>,
    /// Statutory or collective-agreement basis for the benefit — reference the specific
    /// law, paragraph, or collective bargaining provision (e.g. `§ 3 Nr. 45 EStG`,
    /// `§ 40 Abs. 2 EStG`). Leave unset when the benefit is purely contractual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_treatment: Option<TaxTreatment>,
}

/// Structured compensation breakdown for employment contracts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Compensation {
    pub base_salary: BaseSalary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable: Option<VariableCompensation>,
    #[serde(default)]
    pub benefits: Vec<Benefit>,
}

/// Contract status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ContractStatus {
    Draft,
    Active,
    Expired,
    Terminated,
    Disputed,
}

/// Payment frequency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum PaymentFrequency {
    OneTime,
    Monthly,
    Quarterly,
    Annual,
    Weekly,
    BiWeekly,
    Hourly,
    PerMilestone,
    Net30,
    Net60,
    Net90,
}

/// Contract monetary value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContractValue {
    pub amount: f64,
    pub currency: IsoCurrency,
    pub frequency: PaymentFrequency,
}

/// Mechanism agreed in the contract for resolving disputes between the parties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum DisputeResolution {
    /// Binding arbitration (typically per ICC, LCIA, DIS, or AAA rules).
    Arbitration,
    /// Court litigation under the governing law.
    Litigation,
    /// Non-binding mediation by a neutral third party.
    Mediation,
    /// Binding expert determination on technical or valuation questions.
    ExpertDetermination,
    /// Good-faith negotiation between the parties as sole mechanism.
    Negotiation,
    /// Tiered escalation: negotiation → mediation → arbitration or litigation.
    EscalationTree,
    /// Mechanism not covered by a specific variant. Prefer a specific variant when possible.
    Other,
}

/// Contract amendment.
///
/// Records a single post-execution change to the contract. Amendments are append-only —
/// do not mutate existing entries; record a new amendment that supersedes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Amendment {
    /// Date the amendment became effective.
    pub date: IsoDate,
    /// Human-readable summary of what the amendment changes.
    pub description: String,
    /// Net monetary delta introduced by the amendment, expressed in the contract's own
    /// currency (see `Contract.value.currency`). Positive values increase the contract
    /// value, negative values decrease it. For relative changes (e.g. a percentage uplift),
    /// compute the delta and store it here; there is no separate percentage field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_change: Option<f64>,
}

/// Contract document reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DocumentRef {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// Contract record adapted from OCDS party/contract pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Contract {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[serde(rename = "type")]
    pub contract_type: ContractType,
    pub title: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person", "vendor", "customer"])))]
    pub counterparty: PathRef,
    pub status: ContractStatus,
    pub effective_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiration_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_renewal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub renewal_term_months: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub notice_period_days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<ContractValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governing_law: Option<IsoCountry>,
    /// Mechanism agreed for resolving disputes between the parties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dispute_resolution: Option<DisputeResolution>,
    #[serde(default)]
    pub key_terms: Vec<String>,
    #[serde(default)]
    pub amendments: Vec<Amendment>,
    #[serde(default)]
    pub documents: Vec<DocumentRef>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_subtype: Option<ContractSubtype>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensation: Option<Compensation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub working_hours_per_week: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = 60)))]
    pub leave_days_per_year: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub probation_months: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub social_insurance_status: Option<SocialInsuranceStatus>,
}

// ========== Policies ==========

/// Policy lifecycle status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum PolicyStatus {
    Draft,
    Active,
    UnderReview,
    Archived,
}

/// Organizational policy document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Policy {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Short human-readable title (e.g. "Data Retention Policy").
    pub name: String,
    /// One-paragraph summary of the policy's purpose and the obligations it imposes.
    pub description: String,
    pub status: PolicyStatus,
    /// Population and data the policy applies to. Prose description of the in-scope
    /// population (e.g. "All full-time employees"), systems, or data categories.
    /// Common categories include company-wide, engineering, customer-data,
    /// employee-data, and third-party-processors.
    pub scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_date: Option<IsoDate>,
    /// PathRef into `people/**` for the person accountable for this policy — reviewing,
    /// updating, and enforcing it.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    #[serde(default)]
    pub provisions: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<PolicyCustom>,
}

// ========== Legal Action Items ==========

/// Status of a legal action item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum LegalActionItemStatus {
    Pending,
    InProgress,
    Done,
    Deferred,
}

/// Priority level for a legal action item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum LegalActionItemPriority {
    High,
    Medium,
    Low,
}

/// A tracked legal action item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LegalActionItem {
    /// Entity responsible for this action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: Option<PathRef>,
    /// Person accountable for following up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: Option<PathRef>,
    /// Filing associated with the action. Completion requires filing evidence when linked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["regulatory-filing"])))]
    pub filing: Option<PathRef>,
    /// Prerequisite actions for the same entity. Complete them before closing this action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["legal-action-item"])))]
    pub depends_on: Vec<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub item: String,
    pub status: LegalActionItemStatus,
    pub priority: LegalActionItemPriority,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<LegalActionItemCustom>,
}
