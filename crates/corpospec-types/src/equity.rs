use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// Equity custom extensions (typed replacement for Custom = serde_json::Value)
// ---------------------------------------------------------------------------

/// Ownership chain description for a stakeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OwnershipChain {
    /// Free-form prose summary of the ownership chain (e.g. "Founder → HoldCo → OpCo").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// PathRef of the entity that legally holds the GmbH Geschäftsanteile on
    /// behalf of the natural-person stakeholder. GmbH-jurisdiction-specific:
    /// applies to German GmbH structures where a holding vehicle (e.g. UG)
    /// holds shares on behalf of a founder. Leave unset for jurisdictions
    /// where the stakeholder holds shares directly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_holder_of_gmbh_shares: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Founder equity position details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FounderEquity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_pre_seed_percentage: Option<f64>,
    /// Expected founder ownership range after the pre-seed round closes.
    /// Represents an inclusive `[low, high]` band expressed as two percentages
    /// (0.0–100.0) capturing valuation-cap and discount-rate sensitivity, or
    /// a descriptive string when the range cannot be narrowed to two values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_pre_seed_percentage_range: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dilution_model: Option<String>,
}

/// Vesting details for a stakeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StakeholderVestingDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cliff_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_vest_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tied_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mechanism: Option<String>,
}

/// Tax structure details for a stakeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StakeholderTaxStructure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participation_exemption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dba_reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Typed extension fields for Stakeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StakeholderCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ownership_chain: Option<OwnershipChain>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founder_equity: Option<FounderEquity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vesting_details: Option<StakeholderVestingDetails>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_structure: Option<StakeholderTaxStructure>,
}

/// Holder at formation of a stock class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FormationHolder {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shareholder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shares: Option<i64>,
    /// Percentage of this stock class held at formation, expressed as a
    /// number between 0.0 and 100.0 (inclusive). Across all formation
    /// holders of a given stock class the percentages should sum to 100.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub percentage: Option<f64>,
}

/// Dilution model for a stock class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DilutionModel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_seed_instrument: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dilution_timing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion: Option<String>,
}

/// Typed extension fields for StockClass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StockClassCustom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stammkapital_eur: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_in_before_filing_eur: Option<i64>,
    /// Holders at the moment the stock class was formed. The `shareholder`
    /// field is currently a free-form string; consumers should prefer
    /// PathRefs (e.g. `entity/equity/stakeholders/<id>`) so these rows stay
    /// aligned with the cap table. Migrating the field type to `PathRef` is
    /// tracked as a follow-up refactor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holders_at_formation: Vec<FormationHolder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dilution_model: Option<DilutionModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_pool_strategy: Option<String>,
}

// ---------------------------------------------------------------------------

/// Stakeholder type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum StakeholderType {
    Founder,
    Employee,
    Investor,
    Advisor,
    BoardMember,
}

/// Stakeholder relationship status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum RelationshipStatus {
    Active,
    Departed,
}

/// Vesting acceleration type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum Acceleration {
    None,
    SingleTrigger,
    DoubleTrigger,
}

/// Vesting schedule details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VestingSchedule {
    pub schedule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub cliff_months: Option<i64>,
    pub start_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acceleration: Option<Acceleration>,
}

/// A single stock holding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StockHolding {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acquisition_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vesting: Option<VestingSchedule>,
}

/// Stock option grant aligned with OCF stock plan model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StockOption {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub quantity: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exercise_price: Option<MonetaryAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiration_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vesting: Option<VestingSchedule>,
}

/// Category of convertible instrument, aligned with OCF convertible issuance
/// types and common European variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum InstrumentType {
    /// Simple Agreement for Future Equity (Y Combinator SAFE).
    Safe,
    /// Interest-bearing note that converts to equity on a trigger event.
    ConvertibleNote,
    /// Right to purchase equity at a defined price within a defined window.
    Warrant,
    /// German convertible loan (Wandeldarlehen / Wandelanleihe).
    Wandeldarlehen,
    /// Keep It Simple Security (500 Startups).
    Kiss,
    /// Advisor-variant KISS used for advisor compensation.
    AdvisorKiss,
    /// Generic simple-agreement variant that does not fit the above.
    SimpleAgreement,
    /// Any instrument not covered by the above variants.
    Other,
}

/// Event that causes a convertible instrument to convert into equity or to
/// otherwise settle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ConversionTrigger {
    /// Conversion triggered by investment from a qualified investor meeting
    /// a defined threshold (amount and/or investor type).
    QualifiedInvestor,
    /// Conversion at the next priced funding round.
    FundingRound,
    /// Conversion tied to the company hitting a defined revenue milestone.
    RevenueTarget,
    /// Conversion forced at the instrument's maturity date.
    MaturityDate,
    /// Conversion triggered by a change-of-control event (acquisition,
    /// merger, or similar).
    ChangeOfControl,
    /// Conversion on an initial public offering.
    Ipo,
    /// Conversion on the sale of the company (overlaps with change-of-control
    /// when asset rather than share sale is intended).
    SaleOfCompany,
    /// Any trigger not covered by the above variants. Describe the precise
    /// mechanic in an adjacent `notes` or `custom` field.
    Custom,
}

/// Convertible instrument (SAFE, convertible note, etc.) aligned with OCF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConvertibleInstrument {
    pub instrument_type: InstrumentType,
    pub investment_amount: MonetaryAmount,
    /// Event that causes the instrument to convert. Use `custom` when the
    /// governing document defines a mechanic not captured by the enum, and
    /// document the specifics in a `notes` or `custom` field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_trigger: Option<ConversionTrigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub valuation_cap: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub discount_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<IsoDate>,
}

#[cfg(feature = "schema")]
fn stakeholder_identity(schema: &mut schemars::Schema) {
    let identities = ["person", "organization", "organization_name"].map(|field| {
        serde_json::json!({"required": [field], "properties": {(field): {"type":"string","pattern":"\\S"}}})
    });
    schema.insert("oneOf".to_owned(), serde_json::json!(identities));
}

/// A holding belongs to one person, a local organization, or an outside
/// institution identified by this stakeholder's ID.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields, transform = stakeholder_identity))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Stakeholder {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "investment-vehicle"])))]
    pub organization: Option<PathRef>,
    /// Display name only. Never match institutions by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_name: Option<String>,
    #[serde(rename = "type")]
    pub stakeholder_type: StakeholderType,
    pub relationship_status: RelationshipStatus,
    /// Issued shares held by this stakeholder, keyed by stock class.
    #[serde(default)]
    pub stock_holdings: Vec<StockHolding>,
    /// Stock-option grants held by this stakeholder.
    #[serde(default)]
    pub options: Vec<StockOption>,
    /// Outstanding convertible instruments (SAFEs, convertible notes,
    /// Wandeldarlehen, etc.) attributed to this stakeholder. Typically only
    /// populated for non-founder stakeholders (investors, advisors); empty
    /// for founders whose equity is represented via `stock_holdings`. At
    /// least one of `stock_holdings`, `options`, or `convertibles` should be
    /// populated for a stakeholder record to carry economic meaning; this is
    /// not enforced at the schema level because early-stage records may list
    /// a stakeholder ahead of the underlying issuance.
    #[serde(default)]
    pub convertibles: Vec<ConvertibleInstrument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<StakeholderCustom>,
}

/// Stock class type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum StockType {
    Common,
    Preferred,
}

/// Anti-dilution provision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum AntiDilution {
    BroadBasedWeightedAverage,
    NarrowBasedWeightedAverage,
    FullRatchet,
    None,
}

/// Stock class definition aligned with Open Cap Format (OCF) stock class object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StockClass {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Issuer of this class. Legacy single-issuer records may omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: Option<PathRef>,
    pub name: String,
    #[serde(rename = "type")]
    pub stock_type: StockType,
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub authorized_shares: i64,
    /// Authorized units committed to a plan or other reserve, still unissued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserved_shares: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub par_value: Option<MonetaryAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub votes_per_share: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_approval_date: Option<IsoDate>,
    /// Liquidation preference multiple (a non-negative number) that the
    /// holder receives before residual proceeds are distributed to common
    /// shareholders. `1.0` denotes a standard 1× preference; `0.0` denotes
    /// no preference (typical for common stock). OCF-aligned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub liquidation_preference: Option<f64>,
    /// Number of shares of the conversion target (typically common stock)
    /// that one share of this class converts into. Must be non-negative;
    /// `1.0` denotes a standard 1-for-1 conversion. OCF-aligned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub conversion_ratio: Option<f64>,
    /// Anti-dilution protection applied to this stock class on down-rounds.
    /// Optional because common stock typically carries no anti-dilution
    /// policy and the absence is meaningfully distinct from explicitly
    /// declaring `AntiDilution::None`. Consumers should treat absence as
    /// "unspecified", not as `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anti_dilution: Option<AntiDilution>,
    pub status: StatusActive,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<StockClassCustom>,
}
