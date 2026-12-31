use serde::{Deserialize, Serialize};

use crate::common::*;

/// Representation authority type for German managing directors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RepresentationType {
    Sole,
    Joint,
}

/// German commercial register (Handelsregister) entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Handelsregister {
    pub court: String,
    pub number: String,
    /// European Unique Identifier (EUID) from the Business Registers
    /// Interconnection System (BRIS). Format: `DE.HRB<number>`-like.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub euid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_registration: Option<IsoDate>,
    /// Local approved incorporation filing for this register number and first entry date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["regulatory-filing"])))]
    pub incorporation_filing: Option<PathRef>,
}

/// German managing director (Geschaeftsfuehrer) entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Geschaeftsfuehrer {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    pub representation: RepresentationType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgb_181_exempt: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appointed: Option<IsoDate>,
}

/// A single share in the registered capital (Geschaeftsanteil).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Geschaeftsanteil {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub holder: PathRef,
    /// Nominal value of the share in the Stammkapital currency (EUR for GmbH/UG).
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub nominal_value: f64,
    /// Share of total Stammkapital this Geschaeftsanteil represents, 0-100.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub percentage: f64,
}

/// Registered share capital (Stammkapital) of a German GmbH/UG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Stammkapital {
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub amount: f64,
    pub currency: IsoCurrency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fully_paid: Option<bool>,
    #[serde(default)]
    pub shares: Vec<Geschaeftsanteil>,
}

/// German employer registration number (Betriebsnummer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Betriebsnummer {
    /// German Federal Employment Agency 8-digit employer number
    /// (Bundesagentur fuer Arbeit).
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[0-9]{8}$")))]
    pub number: String,
    /// Customer number assigned by the Bundesagentur fuer Arbeit for
    /// employer communication.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kundennummer: Option<String>,
}

/// German statutory accident insurance (Berufsgenossenschaft) registration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Berufsgenossenschaft {
    pub carrier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unternehmensnummer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kundennummer: Option<String>,
}

/// German economic activity classification (Wirtschaftsunterklasse / WZ code).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Wirtschaftsunterklasse {
    #[cfg_attr(
        feature = "schema",
        schemars(extend("pattern" = "^[0-9]{2}(?:\\.[0-9]{1,2}(?:\\.[0-9])?)?$"))
    )]
    pub code: String,
    /// Human-readable description of the WZ sub-class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Document retention period per German commercial/tax law.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RetentionPeriod {
    pub document_type: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 30)))]
    pub years: i64,
    /// Statutory basis for the retention requirement (e.g. Paragraph 147 AO,
    /// Paragraph 257 HGB).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<String>,
}

/// German UG/GmbH jurisdiction profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Germany Jurisdiction Profile"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JurisdictionProfileDe {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub handelsregister: Handelsregister,
    /// Managing directors. Each entry is a Geschaeftsfuehrer record whose
    /// `person` field is a PathRef into `people/**`.
    #[serde(default)]
    pub geschaeftsfuehrer: Vec<Geschaeftsfuehrer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stammkapital: Option<Stammkapital>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub betriebsnummer: Option<Betriebsnummer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub berufsgenossenschaft: Option<Berufsgenossenschaft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wirtschaftsunterklasse: Option<Wirtschaftsunterklasse>,
    #[serde(default)]
    pub retention_periods: Vec<RetentionPeriod>,
}

// ---------------------------------------------------------------------------
// US jurisdiction profile — §10
// ---------------------------------------------------------------------------

/// US tax election for a Delaware LLC / Corporation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UsTaxElection {
    /// Default C-corp taxation.
    CCorpDefault,
    /// S-Corporation election (Form 2553).
    SCorp,
    /// Partnership taxation (default for multi-member LLCs absent election).
    Partnership,
    /// Disregarded entity (default for single-member LLCs absent election).
    DisregardedEntity,
    /// Qualified Subchapter S Subsidiary.
    Qsub,
}

/// Delaware franchise-tax computation method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DeFranchiseMethod {
    /// Authorised Shares method (default; capped at $200,000 plus $250
    /// filing fee).
    AuthorizedShares,
    /// Assumed Par Value Capital method (often lower for VC-backed C-corps).
    AssumedParValue,
}

/// One annual franchise-tax filing record per state per year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FranchiseTaxFiling {
    pub year: i32,
    pub state: String,
    pub amount_usd: f64,
    pub filed_date: IsoDate,
    pub method: DeFranchiseMethod,
}

/// Per-state sales-tax nexus declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NexusDeclaration {
    /// Two-letter US state code (e.g. `CA`, `NY`, `TX`).
    pub state: String,
    /// Economic nexus — sales exceed Wayfair-style thresholds.
    pub economic_nexus: bool,
    /// Physical nexus — office, employees, inventory, agents in the state.
    pub physical_nexus: bool,
    /// Revenue threshold the state's economic-nexus rule applies (typically
    /// $100k or $500k).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_revenue_usd: Option<f64>,
    /// Transaction-count threshold (typically 200 transactions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_transactions: Option<i32>,
    /// When the entity registered for sales-tax collection in this state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_on: Option<IsoDate>,
}

/// FinCEN Beneficial Ownership Information (BOI) filing record under the
/// US Corporate Transparency Act (31 USC §5336, FinCEN Rule effective
/// 2024-01-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FincenBoi {
    /// Initial filing date (within 30 days of formation for entities
    /// formed 2024-01-01 or later).
    pub initial_filed: IsoDate,
    /// FinCEN-assigned filing identifier.
    pub fincen_id: String,
    /// Most recent update filing date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_updated: Option<IsoDate>,
    /// Number of beneficial owners reported (per BeneficialOwner
    /// PathRef cross-reference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beneficial_owner_count: Option<i32>,
    /// Reporting-company classification (small / large operating company).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reporting_classification: Option<String>,
}

/// US jurisdiction profile
///
/// Carries Delaware-specific fields by default (most VC-backed entities
/// register in Delaware) but the `state` field accepts any US state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "US Jurisdiction Profile"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JurisdictionProfileUs {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// State of formation (two-letter US state code).
    pub state: String,
    /// State filing number issued at formation.
    pub file_number: String,
    /// Date of formation (state-acceptance date).
    pub formation_date: IsoDate,
    /// Registered agent for service of process.
    pub agent_for_service: PostalAddress,
    /// US Federal Employer Identification Number (`XX-XXXXXXX`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[0-9]{2}-[0-9]{7}$")))]
    pub ein: Option<String>,
    /// Annual franchise-tax filings (Delaware + other states with franchise tax).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub franchise_tax_filings: Vec<FranchiseTaxFiling>,
    /// Tax election; defaults absent are inferred from entity_type +
    /// member structure (single-member LLC → DisregardedEntity by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_election: Option<UsTaxElection>,
    /// Per-state sales-tax nexus declarations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sales_tax_nexus: Vec<NexusDeclaration>,
    /// FinCEN CTA BOI filing record. Required for entities formed
    /// 2024-01-01+; pre-2024 entities had until 2025-01-01 to file the
    /// initial report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fincen_boi_filing: Option<FincenBoi>,
    /// Delaware franchise-tax computation method (when state = `DE`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delaware_franchise_tax_method: Option<DeFranchiseMethod>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// UK jurisdiction profile — §10
// ---------------------------------------------------------------------------

/// UK R&D-tax-relief regime classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UkRdStatus {
    /// Research and Development Expenditure Credit (large companies).
    Rdec,
    /// SME R&D Tax Relief (small/medium enterprises).
    Sme,
    /// Merged R&D scheme (HMRC unified from FY 2024-04-01).
    Merged,
    /// Not claiming R&D relief.
    NotClaiming,
}

/// UK accounts-filing size category per Companies Act 2006.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UkAccountsSize {
    Micro,
    Small,
    Medium,
    Large,
}

/// UK Persons with Significant Control (PSC) register snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PscRegister {
    /// Date of last update.
    pub last_updated: IsoDate,
    /// PathRefs into BeneficialOwner records covering the PSC
    /// regime.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["ubo"])))]
    pub psc_refs: Vec<PathRef>,
    /// Statement on file when no PSC identified (e.g. "No PSC", "PSC not
    /// confirmed").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statement: Option<String>,
}

/// UK Companies House jurisdiction profile
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "UK Jurisdiction Profile"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JurisdictionProfileGb {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Companies House number (8 digits, or 2 letters + 6 digits for
    /// Northern Ireland / Scotland / Limited Partnerships).
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^([0-9]{8}|[A-Z]{2}[0-9]{6})$")))]
    pub companies_house_number: String,
    /// HMRC Unique Taxpayer Reference (10 digits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[0-9]{10}$")))]
    pub utr: Option<String>,
    /// VAT registration number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^GB[0-9]{9}([0-9]{3})?$|^GB(GD|HA)[0-9]{3}$")))]
    pub vat_number: Option<String>,
    /// UK SIC 2007 codes (up to 4 per Companies House filing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sic_codes: Vec<String>,
    /// PSC register snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub psc_register: Option<PscRegister>,
    /// Date of last Confirmation Statement filing (CS01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmation_statement_last_filed: Option<IsoDate>,
    /// Size category determining accounts-filing requirements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounts_filing_size: Option<UkAccountsSize>,
    /// R&D-tax-relief regime classification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rd_status: Option<UkRdStatus>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod gb_tests {
    use super::*;

    #[test]
    fn psc_register_with_empty_psc_refs_serialises() {
        let psc = PscRegister {
            last_updated: IsoDate("2026-09-01".into()),
            psc_refs: vec![],
            statement: Some("No PSC identified.".into()),
        };
        let json = serde_json::to_string(&psc).unwrap();
        let parsed: PscRegister = serde_json::from_str(&json).unwrap();
        assert_eq!(psc, parsed);
    }
}
