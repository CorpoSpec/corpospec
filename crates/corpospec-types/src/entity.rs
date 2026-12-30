use serde::{Deserialize, Serialize};

use crate::common::*;

/// Entity type discriminator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum EntityType {
    Corporation,
    #[serde(rename = "llc")]
    Llc,
    Partnership,
    SoleProprietorship,
    #[serde(rename = "non-profit")]
    NonProfit,
    Cooperative,
    Trust,
    Foundation,
    #[serde(rename = "lp")]
    Lp,
    #[serde(rename = "llp")]
    Llp,
    JointVenture,
    Association,
    #[serde(rename = "reit")]
    Reit,
    #[serde(rename = "pbc")]
    Pbc,
}

/// Classification of an entity's role in the group's brand / product
/// hierarchy. Distinct from [`EntityType`] (legal vehicle).
/// Layer 7 insights gate "missing registration number / tax ids / …"
/// warnings on this discriminator: a `Brand` is not expected to have a
/// Handelsregister number.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum EntityClass {
    #[default]
    LegalEntity,
    Brand,
    SubBrand,
    ProductLine,
    TradeName,
}

/// Employee count snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EmployeeCount {
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub value: i64,
    pub as_of: IsoDate,
}

/// Contact information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Contact {
    /// Publicly listed contact email for the entity (e.g. imprint / website /
    /// investor relations). Intended for external publication — do not put
    /// internal-only addresses here. RFC 5322 syntax.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("format" = "email")))]
    pub email: Option<String>,
    /// Publicly listed contact phone number in E.164 format (e.g.
    /// `+4970839702820`). Intended for external publication.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
}

/// Tax identification number with type discriminator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxId {
    pub id_type: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<IsoCountry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

// ---------------------------------------------------------------------------
// Entity custom extensions (typed replacement for Custom = serde_json::Value)
// ---------------------------------------------------------------------------

/// Incorporation timeline targets — planned milestones for bringing a
/// pre-incorporation entity to fully-registered and funding-ready status.
/// All dates are ISO 8601 (`YYYY-MM-DD`) and represent targets, not
/// confirmations. Move a target into the main `Entity` record (e.g.
/// `date_of_incorporation`) once the milestone is achieved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IncorporationTimeline {
    /// Target date of the notary formation deed (Gründungsurkunde /
    /// Gesellschaftsvertrag signing). For German GmbH/UG this is day zero —
    /// the entity exists "in formation" (`i.G.`) between this date and the
    /// Handelsregister entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formation_deed_date: Option<IsoDate>,
    /// Target date for the entity's entry into the commercial register
    /// (Handelsregister eintragung / HRB number issuance). From this date the
    /// entity has full legal personhood and limited liability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handelsregister_entry_target: Option<IsoDate>,
    /// Target date for the tax identification number (Steuernummer) to be
    /// issued by the responsible Finanzamt. Required before the entity can
    /// legally invoice or reclaim VAT.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steuernummer_target: Option<IsoDate>,
    /// Target date by which the entity is ready to sign convertible-loan
    /// agreements (Wandeldarlehen). Typically requires: Handelsregister entry
    /// complete, Steuernummer issued, bank account opened, Stammkapital paid
    /// in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wandeldarlehen_ready_target: Option<IsoDate>,
    /// Free-form narrative notes about the incorporation sequencing,
    /// dependencies, or rationale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Capital flow between entities — narrative description of where equity or
/// working capital originates and how it is deployed across the group
/// structure. Intended for human-readable disclosure (investor decks, tax
/// filings, due diligence), not for machine reconciliation. For
/// machine-reconcilable money movement, use the relevant finance pillar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CapitalFlow {
    /// Origin of the capital — who contributes it, in what form (equity,
    /// Kapitalrücklage, convertible loan, retained earnings), and for what
    /// amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Deployment of the capital — where it is routed (which subsidiary,
    /// which purpose) and in what form on the receiving side. Free-form
    /// narrative prose. Kept as `String` until a controlled vocabulary
    /// of deployment categories emerges from real-world YAML across
    /// multiple companies; an enum would be premature today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    /// Additional commentary on timing, conditions, or caveats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Planned subsidiary entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PlannedSubsidiary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formation_timing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formation_service: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ownership: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capitalization_eur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// Corporate reorganization plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReorganizationPlan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commitment: Option<String>,
}

/// Tax structure configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxStructure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participation_exemption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dba_reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_exit_tax_rate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Banking information — primary operating bank account of the entity.
/// Treated as sensitive data; exclude from publicly rendered reports unless
/// the entity has chosen to disclose it (typical for the Imprint / Handels-
/// register extract). An entity with multiple accounts should list the
/// authoritative operating account here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BankingInfo {
    /// Name of the bank or financial institution as it would appear on a
    /// statement (e.g. "Sparkasse Pforzheim Calw", "Mercury", "Qonto").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_name: Option<String>,
    /// International Bank Account Number (ISO 13616). Stored in its
    /// canonical printable form, with or without spaces; validators should
    /// accept both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iban: Option<String>,
    /// Domestic account number. Used in jurisdictions where IBAN is not
    /// canonical (e.g. US routing + account, UK sort code + account) or as
    /// a convenience duplicate of the IBAN's trailing digits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_number: Option<String>,
    /// German Bankleitzahl — 8-digit bank sort code. Legacy identifier,
    /// superseded by BIC for SEPA but still printed on bank statements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blz: Option<String>,
    /// Business Identifier Code (SWIFT/BIC, ISO 9362). 8 or 11 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bic: Option<String>,
}

/// Labor registration details (German Betriebsnummer) — identifiers issued
/// by the Bundesagentur für Arbeit when an entity first employs staff
/// subject to social-insurance contributions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LaborRegistration {
    /// Eight-digit Betriebsnummer issued by the Bundesagentur für Arbeit.
    /// Uniquely identifies the employer for social-insurance (DEÜV)
    /// reporting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub betriebsnummer: Option<String>,
    /// Customer reference number (Kundennummer) assigned by the Agentur
    /// für Arbeit / Betriebsnummern-Service for correspondence. Distinct
    /// from the Betriebsnummer itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kundennummer: Option<String>,
    /// WZ 2008 Wirtschaftsunterklasse code assigned to the employer,
    /// e.g. `62103 (Entwicklung und Programmierung von Anwendungssoftware)`.
    /// Determines the statistical industry classification used for labour-
    /// market reporting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wirtschaftsunterklasse: Option<String>,
}

/// Accident insurance registration (VBG).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AccidentInsurance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unternehmensnummer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kundennummer: Option<String>,
}

/// Typed extension fields for Entity.
/// Union of all jurisdiction-specific fields observed in .corpospec/ YAML data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EntityCustom {
    // GmbH / UG fields
    /// Registered share capital (Stammkapital) in euros. GmbH minimum is
    /// 25 000; UG minimum is 1. Matches the figure recorded in the
    /// Handelsregister.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stammkapital_eur: Option<i64>,
    /// Portion of the Stammkapital paid in before the Handelsregister
    /// filing (in euros). For GmbH cash formation this is typically
    /// 12 500 (half); for full payment this equals `stammkapital_eur`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_in_before_filing_eur: Option<i64>,
    /// PathRef of the sole shareholder when the entity has exactly one
    /// (Einpersonen-GmbH / Einpersonen-UG). Either a `people/**` or
    /// `entity/**` PathRef. Omit when there is more than one shareholder —
    /// use the shareholders register (jurisdiction-de pillar) instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sole_shareholder: Option<String>,
    /// Display-only list of managing directors (Geschäftsführer), as
    /// PathRefs into `people/**` (e.g. `people/team/maik`). This field is
    /// a convenience surface for the entity record; the authoritative
    /// appointment data (appointment date, representation powers
    /// alleinvertretungsberechtigt / befreit von § 181 BGB, Handels-
    /// register reference) lives in the jurisdiction-de pillar's
    /// `geschaeftsfuehrer` structured records. Keep both in sync.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub geschaeftsfuehrer: Vec<String>,
    /// Planned milestone dates for an entity that is still in formation
    /// or pre-incorporation. Once the entity is fully registered, these
    /// targets become historical and authoritative dates should live on
    /// the main `Entity` record (`date_of_incorporation`) and in the
    /// jurisdiction-de pillar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_incorporation: Option<IncorporationTimeline>,
    /// Narrative rationale for the choice of registered seat (e.g.
    /// investor proximity, talent density, Gewerbesteuer Hebesatz). Used
    /// in diligence and internal governance records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_seat_rationale: Option<String>,
    /// Current capital-flow disclosure — where the entity's operating
    /// capital originates and how it is deployed across the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital_flow: Option<CapitalFlow>,
    /// Planned subsidiaries not yet incorporated. Once a subsidiary is
    /// formed, move it into `Entity.subsidiaries` (PathRef list) and
    /// create its own entity record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planned_subsidiaries: Vec<PlannedSubsidiary>,
    /// Planned corporate reorganisation (e.g. Delaware C-Corp flip,
    /// merger, liquidation) with trigger, action, and commitment level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_reorganization: Option<ReorganizationPlan>,
    /// Tax-structure disclosure relevant at the entity level — e.g.
    /// participation exemption, double-taxation-agreement references,
    /// effective tax rates on exit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_structure: Option<TaxStructure>,
    // UG-specific fields
    /// Free-form label describing the entity's primary operational role
    /// within the group (e.g. "Investment vehicle", "Operating company",
    /// "IP holding"). Display-only — this is NOT a PathRef into the
    /// `roles/` pillar and must not be confused with the formal Role
    /// concept used for governance assignments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_role: Option<String>,
    /// Primary operating bank account. Sensitive — see `BankingInfo`
    /// docs for disclosure guidance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banking: Option<BankingInfo>,
    /// German labour-registration identifiers (Betriebsnummer et al.)
    /// issued by the Bundesagentur für Arbeit once the entity employs
    /// staff subject to social-insurance contributions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labor_registration: Option<LaborRegistration>,
    /// Statutory accident-insurance registration with the VBG
    /// (Verwaltungs-Berufsgenossenschaft) — the German employers'
    /// liability insurance for office-based employment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vbg_unfallversicherung: Option<AccidentInsurance>,
    /// Pre-pivot historical capital flow, retained for audit/narrative
    /// continuity after a strategic pivot. Distinct from the current
    /// `capital_flow`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital_flow_pre_pivot: Option<CapitalFlow>,
    /// For sibling / parent entities in a group: description of
    /// the relationship to the main operating entity (sole shareholder,
    /// service provider, holding vehicle, etc.). UNSTARTER-specific
    /// disclosure field; safe to omit for unrelated companies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationship_to_unstarter: Option<String>,
}

/// Company profile aligned with schema.org Organization and GLEIF LEI reference data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Entity {
    /// PathRef identifier for this entity within the corpus, e.g.
    /// `entity/beevelop-ug`. Must be unique across the repository.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Legal form category — the kind of legal vehicle this entity is
    /// (corporation, LLC, partnership, etc.). Used for schema.org
    /// Organization subtyping and downstream reporting.
    #[serde(rename = "type")]
    pub entity_type: EntityType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_class: Option<EntityClass>,
    /// Operating-classification of this entity per BDR 0053 — what kind of
    /// business this entity *runs*. Distinct from `entity_type` (legal form)
    /// and `entity_class` (hierarchy role). Optional for backwards
    /// compatibility during the BDR review window; layer-7 validator emits
    /// a hint when missing on a `LegalEntity` record (the default class).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_type: Option<crate::business_type::BusinessType>,
    /// Full legal name as it appears in the commercial register
    /// (Handelsregister / Companies House / State filing), including the
    /// legal-form suffix (e.g. "Acme GmbH", "Beevelop UG
    /// (haftungsbeschränkt)", "Acme Corp, Inc.").
    pub legal_name: String,
    /// Operating / trade name used for branding and marketing, without
    /// the legal-form suffix (e.g. "Unstarter", "Acme"). Omit when the
    /// trade name equals the legal name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade_name: Option<String>,
    /// Legal Entity Identifier (ISO 17442) — 20-character alphanumeric
    /// code issued by a GLEIF-accredited LOU. Required for entities
    /// subject to financial-market reporting (EMIR, MiFID II, Dodd-
    /// Frank); optional otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lei: Option<Lei>,
    /// Free-form legal-form designation as registered locally (e.g.
    /// "GmbH (Gesellschaft mit beschränkter Haftung)", "UG
    /// (haftungsbeschränkt)", "C-Corp", "LLC"). Complements the
    /// coarse-grained `entity_type` enum with the precise local label
    /// used in official documents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_form: Option<String>,
    /// ISO 3166-1 alpha-2 country code of the jurisdiction under whose
    /// laws the entity is incorporated.
    pub jurisdiction: IsoCountry,
    /// Functional (reporting) currency of the entity. ISO 4217. Canonical
    /// default for any monetary value elsewhere in the corpus that does not
    /// carry its own currency declaration.
    pub functional_currency: IsoCurrency,
    /// Identifier assigned by the registration authority — e.g. German
    /// Handelsregister `HRB 765497`, Delaware file number `7891234`,
    /// UK Companies House number `12345678`. Include the prefix where
    /// it is part of the canonical identifier (e.g. `HRB`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_number: Option<String>,
    /// Name of the authority that maintains the registration (e.g.
    /// "Amtsgericht Stuttgart", "Delaware Division of Corporations",
    /// "Companies House"). Paired with `registration_number` to locate
    /// the authoritative public record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_authority: Option<String>,
    /// ISO 8601 date on which the entity was legally formed. For German
    /// GmbH/UG this is the Handelsregister entry date, not the notary
    /// deed date. Optional to accommodate entities in formation; once
    /// incorporation completes, this field should be populated and the
    /// corresponding `target_incorporation` targets become historical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_of_incorporation: Option<IsoDate>,
    /// Corporate purpose (Unternehmensgegenstand) — statutory object
    /// clause describing what the entity does. For German GmbH/UG this
    /// is the `Gegenstand des Unternehmens` recorded in the notary deed
    /// and Handelsregister; for US corporations it mirrors the
    /// certificate of incorporation's purpose clause. Free-form prose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_purpose: Option<String>,
    /// Registered seat (Sitz der Gesellschaft) — the city or municipality
    /// recorded in the commercial register as the entity's legal seat,
    /// e.g. "Berlin", "Dobel, Germany". Free-form by design: the seat is
    /// often just a municipality name, not a full postal address, and
    /// can diverge from the operating address (`address`). For the
    /// structured operating address use `address` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_seat: Option<String>,
    /// Tax identification numbers issued by various authorities, each
    /// typed (`Steuernummer`, `USt-IdNr`, `EIN`, `DUNS`, etc.) and
    /// optionally scoped to a country.
    #[serde(default)]
    pub tax_ids: Vec<TaxId>,
    /// Primary operating address. May differ from `registered_seat` when
    /// the entity operates from a different location than its legal
    /// seat. Structured per schema.org PostalAddress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<PostalAddress>,
    /// PathRefs into `people/**` for the founder(s) of the entity.
    /// Authoritative founder attribution lives on the person records;
    /// this list provides the reverse index.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub founders: Vec<PathRef>,
    /// PathRef of the parent organisation, when this entity is a wholly
    /// or majority owned subsidiary. For minority investments use the
    /// relevant equity / cap-table pillar instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub parent_organization: Option<PathRef>,
    /// PathRefs of subsidiary entities. Mirrors each subsidiary's
    /// `parent_organization` — both sides of the relation should be
    /// kept in sync.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub subsidiaries: Vec<PathRef>,
    /// Primary public website of the entity (absolute URL).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("format" = "uri")))]
    pub url: Option<String>,
    /// Public contact endpoint (email / phone) for external parties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<Contact>,
    /// Current employee headcount with the date the snapshot was taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_of_employees: Option<EmployeeCount>,
    /// Operational status of the entity (active / pre-incorporation /
    /// dissolved / ...). See `StatusActive` for the full enum.
    pub status: StatusActive,
    /// Jurisdiction-specific and entity-specific extension fields that
    /// do not fit the canonical schema. Kept as a strongly typed union
    /// rather than `serde_json::Value` so report generators can consume
    /// these fields without dynamic parsing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<EntityCustom>,
}
