use serde::{Deserialize, Serialize};

/// Path-based cross-reference relative to .corpospec/ root.
/// Pattern: `^[a-z0-9_-]+(/[a-z0-9_.-]+)+$`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[a-z0-9_-]+(/[a-z0-9_.-]+)+$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PathRef(pub String);

/// ISO 8601 date (YYYY-MM-DD).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("format" = "date")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IsoDate(pub String);

/// Schema for operational timestamps. Older records may know only the day.
/// Time-of-day values must carry a UTC offset. The wire value stays a
/// string so existing SDK readers preserve the original precision.
#[cfg(feature = "schema")]
#[derive(schemars::JsonSchema)]
#[schemars(untagged)]
pub enum EventTime {
    Day(IsoDate),
    Instant(#[schemars(extend("format"="date-time"))] String),
}

/// ISO 3166-1 alpha-2 country code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z]{2}$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IsoCountry(pub String);

/// ISO 4217 currency code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z]{3}$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IsoCurrency(pub String);

/// ISO 17442 Legal Entity Identifier (20-character alphanumeric).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z0-9]{18}[0-9]{2}$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Lei(pub String);

/// ISO 20275:2017 Entity Legal Form (ELF) code (4-character alphanumeric).
/// Maintained by GLEIF; covers ~3,400 legal forms across 185 jurisdictions.
/// Examples: DE GmbH = `2HBR`, DE UG = `8XKR`, Delaware C-Corp = `9CW9`,
/// UK Private Limited = `H0PO`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[A-Z0-9]{4}$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IsoElfCode(pub String);

/// Wikidata Q-identifier (`Q123`, `Q92779`). Optional global-discoverability
/// hook on Entity / Person / Party / Brand records. See BDR 0080 §4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^Q[1-9][0-9]*$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WikidataQid(pub String);

/// Cross-cutting confidentiality classification used across privacy,
/// security, knowledge, IR pillars. Default rendering rule: `corpospec-report`
/// excludes `Restricted | BoardOnly | InvestorOnly` records from public output
/// unless an explicit audience parameter overrides. See BDR 0076 §1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Confidentiality {
    /// Safe to publish anywhere.
    Public,
    /// Visible to customers under standard ToS.
    Customer,
    /// Employees and contractors only.
    Internal,
    /// Need-to-know subset of internal.
    Restricted,
    /// Board members and direct staff.
    BoardOnly,
    /// Existing investors + prospective with NDA.
    InvestorOnly,
}

/// Personal-data classification on every record carrying personal data, per
/// BDR 0070 / BDR 0069 / BDR 0078. Used by `corpospec-report` to gate
/// rendering and by the privacy pillar's RoPA records to determine
/// safeguards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PiiClass {
    /// No personal data.
    None,
    /// Public personal data (already disclosed by the subject, e.g. CEO name).
    PublicPersonal,
    /// Internal-only personal data (employee directory).
    Internal,
    /// Personal data per GDPR Art. 4(1).
    Personal,
    /// Special-category data per GDPR Art. 9 (health, biometric, genetic,
    /// religion, ethnicity, sex life, political opinion, trade union).
    SpecialCategory,
    /// Criminal data per GDPR Art. 10.
    CriminalData,
    /// CCPA / CPRA "sensitive personal information".
    Sensitive,
}

/// Semantic version string (MAJOR.MINOR.PATCH).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Semver(pub String);

/// Lifecycle status for entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum StatusActive {
    Active,
    Inactive,
    Dissolved,
    PreIncorporation,
    Planned,
}

/// Period type discriminator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "lowercase")]
pub enum PeriodType {
    Instant,
    Duration,
}

/// A time period with start and end dates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Period {
    #[serde(rename = "type")]
    pub period_type: PeriodType,
    pub start: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<IsoDate>,
}

/// Physical address aligned with schema.org PostalAddress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PostalAddress {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub country: IsoCountry,
}

/// A monetary value with currency.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MonetaryAmount {
    pub amount: f64,
    pub currency: IsoCurrency,
}

/// Return the ISO 4217 currency code expected for an ISO 3166-1 alpha-2
/// country code for supported jurisdictions. Returns
/// `None` for jurisdictions outside the mapped set, leaving them as
/// legitimate multi-currency cases rather than mismatches.
pub fn expected_currency_for_jurisdiction(country: &str) -> Option<&'static str> {
    match country {
        "AT" | "BE" | "CY" | "DE" | "EE" | "ES" | "FI" | "FR" | "GR" | "HR" | "IE" | "IT"
        | "LT" | "LU" | "LV" | "MT" | "NL" | "PT" | "SI" | "SK" => Some("EUR"),
        "GB" | "UK" => Some("GBP"),
        "CH" | "LI" => Some("CHF"),
        "US" => Some("USD"),
        _ => None,
    }
}

/// Pillar name.
///
/// The canonical CorpoSpec pillar enumeration. Adding a variant is a
/// breaking change to the published `manifest` schema (the `pillars` list
/// is constrained to this enum). New variants land via BDR.
///
/// Marked `#[non_exhaustive]` so downstream consumers must handle new
/// variants gracefully when CorpoSpec evolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Pillar {
    Entity,
    Financials,
    Metrics,
    Product,
    Market,
    People,
    Legal,
    Governance,
    Integrations,
    Brand,
    /// Creator-business pillar; activates only when an `Entity` declares
    /// `business_type: creator_business` (BDRs 0053, 0054, 0055).
    Creator,
    /// Privacy pillar — GDPR processing records, DPIAs, data-subject
    /// requests, consent records, DPAs, subprocessors, retention schedules.
    /// Promoted to first-class status per BDR 0063 (CorpoSpec v1.0 roadmap).
    Privacy,
    /// Operations pillar — SOPs, runbooks, service catalog, SLAs, incidents,
    /// change requests, release records, process maps, API endpoints,
    /// feature flags. Promoted per BDR 0063.
    Operations,
    /// Knowledge pillar — architecture artefacts, meeting records, internal
    /// docs that participate in PathRef resolution. Promoted per BDR 0063.
    Knowledge,
    /// Sustainability / ESG pillar — emissions inventories, sustainability
    /// disclosures, supply-chain due diligence. Promoted per BDR 0063.
    Sustainability,
}

impl Pillar {
    pub fn directory(&self) -> &'static str {
        match self {
            Self::Entity => "entity",
            Self::Financials => "financials",
            Self::Metrics => "metrics",
            Self::Product => "product",
            Self::Market => "market",
            Self::People => "people",
            Self::Legal => "legal",
            Self::Governance => "governance",
            Self::Integrations => "integrations",
            Self::Brand => "brand",
            Self::Creator => "creator",
            Self::Privacy => "privacy",
            Self::Operations => "operations",
            Self::Knowledge => "knowledge",
            Self::Sustainability => "sustainability",
        }
    }

    pub fn all() -> &'static [Pillar] {
        &[
            Self::Entity,
            Self::Financials,
            Self::Metrics,
            Self::Product,
            Self::Market,
            Self::People,
            Self::Legal,
            Self::Governance,
            Self::Integrations,
            Self::Brand,
            Self::Creator,
            Self::Privacy,
            Self::Operations,
            Self::Knowledge,
            Self::Sustainability,
        ]
    }

    pub fn from_path(path: &str) -> Option<Self> {
        let first_segment = path.split('/').next()?;
        match first_segment {
            "entity" => Some(Self::Entity),
            "financials" => Some(Self::Financials),
            "metrics" => Some(Self::Metrics),
            "product" => Some(Self::Product),
            "market" => Some(Self::Market),
            "people" => Some(Self::People),
            "legal" => Some(Self::Legal),
            "governance" => Some(Self::Governance),
            "integrations" => Some(Self::Integrations),
            "brand" => Some(Self::Brand),
            "creator" => Some(Self::Creator),
            "privacy" => Some(Self::Privacy),
            "operations" => Some(Self::Operations),
            "knowledge" => Some(Self::Knowledge),
            "sustainability" => Some(Self::Sustainability),
            _ => None,
        }
    }
}

impl std::fmt::Display for Pillar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.directory())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_ref_roundtrip() {
        let r = PathRef("people/team/member".to_string());
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(json, "\"people/team/member\"");
        let r2: PathRef = serde_json::from_str(&json).unwrap();
        assert_eq!(r, r2);
    }

    #[test]
    fn status_active_kebab_case() {
        assert_eq!(
            serde_json::to_string(&StatusActive::Active).unwrap(),
            "\"active\""
        );
        assert_eq!(
            serde_json::to_string(&StatusActive::PreIncorporation).unwrap(),
            "\"pre-incorporation\""
        );
        let s: StatusActive = serde_json::from_str("\"dissolved\"").unwrap();
        assert_eq!(s, StatusActive::Dissolved);
    }

    #[test]
    fn period_serializes_type_field() {
        let p = Period {
            period_type: PeriodType::Duration,
            start: IsoDate("2026-01-01".to_string()),
            end: Some(IsoDate("2026-03-31".to_string())),
        };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"type\":\"duration\""));
    }

    #[test]
    fn postal_address_minimal() {
        let json = r#"{"city":"Munich","country":"DE"}"#;
        let addr: PostalAddress = serde_json::from_str(json).unwrap();
        assert_eq!(addr.city, Some("Munich".to_string()));
        assert_eq!(addr.country.0, "DE");
        assert!(addr.street.is_none());
    }

    #[test]
    fn pillar_directory() {
        assert_eq!(Pillar::Entity.directory(), "entity");
        assert_eq!(Pillar::Financials.directory(), "financials");
        assert_eq!(Pillar::Brand.directory(), "brand");
    }

    #[test]
    fn pillar_from_path() {
        assert_eq!(
            Pillar::from_path("financials/model"),
            Some(Pillar::Financials)
        );
        assert_eq!(
            Pillar::from_path("entity/company.yaml"),
            Some(Pillar::Entity)
        );
        assert_eq!(Pillar::from_path("unknown/path"), None);
    }

    #[test]
    fn pillar_all_returns_fifteen() {
        assert_eq!(Pillar::all().len(), 15);
    }

    #[test]
    fn pillar_creator_directory() {
        assert_eq!(Pillar::Creator.directory(), "creator");
    }

    #[test]
    fn pillar_from_creator_path() {
        assert_eq!(
            Pillar::from_path("creator/channels/demo-yt.yaml"),
            Some(Pillar::Creator)
        );
    }

    #[test]
    fn pillar_additional_directories() {
        assert_eq!(Pillar::Privacy.directory(), "privacy");
        assert_eq!(Pillar::Operations.directory(), "operations");
        assert_eq!(Pillar::Knowledge.directory(), "knowledge");
        assert_eq!(Pillar::Sustainability.directory(), "sustainability");
    }

    #[test]
    fn pillar_from_additional_paths() {
        assert_eq!(
            Pillar::from_path("privacy/dpia/x.yaml"),
            Some(Pillar::Privacy)
        );
        assert_eq!(
            Pillar::from_path("operations/sops/x.yaml"),
            Some(Pillar::Operations)
        );
        assert_eq!(
            Pillar::from_path("knowledge/x.yaml"),
            Some(Pillar::Knowledge)
        );
        assert_eq!(
            Pillar::from_path("sustainability/emissions/x.yaml"),
            Some(Pillar::Sustainability)
        );
    }

    #[test]
    fn pillar_display() {
        assert_eq!(format!("{}", Pillar::Governance), "governance");
    }
}
