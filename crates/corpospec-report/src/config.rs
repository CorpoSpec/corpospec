use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Report profile — determines the default section selection and cover title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReportProfile {
    FounderBriefing,
    MonthlyUpdate,
    BoardPack,
    DataRoom,
}

impl ReportProfile {
    /// Canonical section list for this profile.
    pub fn default_sections(self) -> Vec<SectionId> {
        match self {
            Self::FounderBriefing => vec![
                SectionId::Entity,
                SectionId::Jurisdiction,
                SectionId::People,
                SectionId::Product,
                SectionId::Market,
                SectionId::Financials,
                SectionId::Metrics,
                SectionId::Governance,
                SectionId::Brand,
                SectionId::Legal,
                SectionId::Privacy,
                SectionId::Operations,
                SectionId::Knowledge,
                SectionId::Sustainability,
                SectionId::Integrations,
            ],
            Self::MonthlyUpdate => vec![
                SectionId::ExecutiveSummary,
                SectionId::FinancialHighlights,
                SectionId::KeyMetrics,
                SectionId::OkrProgress,
                SectionId::Product,
                SectionId::Market,
                SectionId::DecisionsMade,
                SectionId::AskNextSteps,
            ],
            Self::BoardPack => vec![
                SectionId::Financials,
                SectionId::OkrProgress,
                SectionId::CapTable,
                SectionId::DecisionsMade,
                SectionId::RiskRegister,
                SectionId::Product,
                SectionId::Market,
            ],
            Self::DataRoom => vec![
                SectionId::Entity,
                SectionId::Financials,
                SectionId::Legal,
                SectionId::Product,
                SectionId::Market,
                SectionId::People,
                SectionId::Fundraising,
                SectionId::OperatingRecords,
            ],
        }
    }

    /// Cover title for this profile.
    pub fn cover_title(self) -> &'static str {
        match self {
            Self::FounderBriefing => "Company Briefing",
            Self::MonthlyUpdate => "Monthly Investor Update",
            Self::BoardPack => "Board Pack",
            Self::DataRoom => "Data Room",
        }
    }
}

impl fmt::Display for ReportProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FounderBriefing => write!(f, "founder-briefing"),
            Self::MonthlyUpdate => write!(f, "monthly-update"),
            Self::BoardPack => write!(f, "board-pack"),
            Self::DataRoom => write!(f, "data-room"),
        }
    }
}

impl FromStr for ReportProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "founder-briefing" => Ok(Self::FounderBriefing),
            "monthly-update" => Ok(Self::MonthlyUpdate),
            "board-pack" => Ok(Self::BoardPack),
            "data-room" => Ok(Self::DataRoom),
            _ => Err(format!(
                "unknown profile '{}'. Expected: founder-briefing, monthly-update, board-pack, data-room",
                s
            )),
        }
    }
}

/// Section identifier — maps to a Typst template function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SectionId {
    Entity,
    Jurisdiction,
    People,
    Product,
    Market,
    Financials,
    Metrics,
    Governance,
    Brand,
    Legal,
    Integrations,
    ExecutiveSummary,
    FinancialHighlights,
    KeyMetrics,
    OkrProgress,
    DecisionsMade,
    AskNextSteps,
    CapTable,
    RiskRegister,
    Fundraising,
    /// Internal evidence appendix, restricted to the data room.
    OperatingRecords,
    /// Value-minimized, current-checkout register. Request separately.
    FieldRegister,
    /// privacy / data-protection records (GDPR processing,
    /// DPIAs, subject requests, consents, DPAs, subprocessors,
    /// retention schedules).
    Privacy,
    /// operations (service catalog, SLAs, SOPs, runbooks,
    /// processes, incidents, change requests, releases, API endpoints,
    /// feature flags).
    Operations,
    /// knowledge (institutional artefacts + meeting records).
    Knowledge,
    /// sustainability (emissions, disclosures, supply-chain
    /// due-diligence).
    Sustainability,
}

impl SectionId {
    /// Typst template function name for this section.
    pub fn template_name(self) -> &'static str {
        match self {
            Self::Entity => "entity",
            Self::Jurisdiction => "jurisdiction",
            Self::People => "people",
            Self::Product => "product",
            Self::Market => "market",
            Self::Financials => "financials",
            Self::Metrics => "metrics",
            Self::Governance => "governance",
            Self::Brand => "brand",
            Self::Legal => "legal",
            Self::Integrations => "integrations",
            Self::ExecutiveSummary => "executive-summary",
            Self::FinancialHighlights => "financial-highlights",
            Self::KeyMetrics => "key-metrics",
            Self::OkrProgress => "okr-progress",
            Self::DecisionsMade => "decisions-made",
            Self::AskNextSteps => "ask-next-steps",
            Self::CapTable => "cap-table",
            Self::RiskRegister => "risk-register",
            Self::Fundraising => "fundraising",
            Self::OperatingRecords => "operating-records",
            Self::FieldRegister => "field-register",
            Self::Privacy => "privacy",
            Self::Operations => "operations",
            Self::Knowledge => "knowledge",
            Self::Sustainability => "sustainability",
        }
    }
}

impl fmt::Display for SectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.template_name())
    }
}

impl FromStr for SectionId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "entity" => Ok(Self::Entity),
            "jurisdiction" => Ok(Self::Jurisdiction),
            "people" => Ok(Self::People),
            "product" => Ok(Self::Product),
            "market" => Ok(Self::Market),
            "financials" => Ok(Self::Financials),
            "metrics" => Ok(Self::Metrics),
            "governance" => Ok(Self::Governance),
            "brand" => Ok(Self::Brand),
            "legal" => Ok(Self::Legal),
            "integrations" => Ok(Self::Integrations),
            "executive-summary" => Ok(Self::ExecutiveSummary),
            "financial-highlights" => Ok(Self::FinancialHighlights),
            "key-metrics" => Ok(Self::KeyMetrics),
            "okr-progress" => Ok(Self::OkrProgress),
            "decisions-made" => Ok(Self::DecisionsMade),
            "ask-next-steps" => Ok(Self::AskNextSteps),
            "cap-table" => Ok(Self::CapTable),
            "risk-register" => Ok(Self::RiskRegister),
            "fundraising" => Ok(Self::Fundraising),
            "operating-records" => Ok(Self::OperatingRecords),
            "field-register" => Ok(Self::FieldRegister),
            "privacy" => Ok(Self::Privacy),
            "operations" => Ok(Self::Operations),
            "knowledge" => Ok(Self::Knowledge),
            "sustainability" => Ok(Self::Sustainability),
            _ => Err(format!("unknown section '{}'", s)),
        }
    }
}

/// Report generation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportConfig {
    /// Report profile.
    pub profile: ReportProfile,
    /// Ordered list of sections to render.
    pub sections: Vec<SectionId>,
    /// Period filter (e.g. "2026-Q1", "2026-03", "2026").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
}

impl Default for ReportConfig {
    fn default() -> Self {
        let profile = ReportProfile::FounderBriefing;
        Self {
            sections: profile.default_sections(),
            profile,
            period: None,
        }
    }
}

impl ReportConfig {
    /// Applies to library-created configurations as well as both CLIs.
    pub(crate) fn includes_operating_records(&self) -> Result<bool, String> {
        if self.sections.contains(&SectionId::FieldRegister)
            && (self.profile != ReportProfile::DataRoom
                || self.period.is_some()
                || self.sections.len() != 1)
        {
            return Err("Select field-register alone in the data-room profile, without a historical period.".into());
        }
        let requested = self.sections.contains(&SectionId::OperatingRecords);
        if requested && self.profile != ReportProfile::DataRoom {
            return Err("The operating-records section requires the data-room profile.".into());
        }
        Ok(requested)
    }

    /// Create config from a profile with its default sections.
    pub fn from_profile(profile: ReportProfile) -> Self {
        Self {
            sections: profile.default_sections(),
            profile,
            period: None,
        }
    }

    /// Create config with explicit sections.
    pub fn with_sections(mut self, sections: Vec<SectionId>) -> Self {
        self.sections = sections;
        self
    }

    /// Set the period filter.
    pub fn with_period(mut self, period: String) -> Self {
        self.period = Some(period);
        self
    }
}

/// Parse and validate the shared report CLI options.
pub fn build_config(
    profile_str: &str,
    sections_str: Option<&str>,
    section_order_str: Option<&str>,
    period: Option<String>,
) -> Result<ReportConfig, String> {
    fn parse_sections(value: &str) -> Result<Vec<SectionId>, String> {
        let mut sections = Vec::new();
        for name in value.split(',') {
            let id = name.trim().parse()?;
            if sections.contains(&id) {
                return Err(format!("duplicate section '{id}'"));
            }
            sections.push(id);
        }
        Ok(sections)
    }

    let mut config = ReportConfig::from_profile(profile_str.parse()?);
    if let Some(value) = sections_str {
        config.sections = parse_sections(value)?;
    }
    if let Some(order) = section_order_str {
        let mut ordered = parse_sections(order)?;
        if let Some(id) = ordered.iter().find(|id| !config.sections.contains(id)) {
            return Err(format!("cannot order unselected section '{id}'"));
        }
        config.sections.retain(|id| !ordered.contains(id));
        ordered.append(&mut config.sections);
        config.sections = ordered;
    }
    if let Some(spec) = period {
        crate::loader::period_to_date_range(&spec).map_err(|e| e.to_string())?;
        config.period = Some(spec);
    }
    config.includes_operating_records()?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_rejects_bad_periods_and_unselected_or_duplicate_sections() {
        for invalid in [
            "026",
            "2026-2",
            "+2026",
            "2026-Q02",
            "2026-00",
            "",
            "2026–03",
        ] {
            assert!(
                build_config("board-pack", None, None, Some(invalid.into())).is_err(),
                "{invalid}"
            );
        }
        let config =
            |sections, order| build_config("board-pack", Some(sections), Some(order), None);
        assert!(config("financials,financials", "financials").is_err());
        assert!(config("financials", "financials,financials").is_err());
        assert!(config("financials", "brand").is_err());
        assert!(config("financials,", "financials").is_err());
        let reordered = config("market,product,financials", "financials").unwrap();
        assert_eq!(
            reordered.sections,
            [SectionId::Financials, SectionId::Market, SectionId::Product]
        );
    }

    #[test]
    fn default_config_is_founder_briefing() {
        let config = ReportConfig::default();
        assert_eq!(config.profile, ReportProfile::FounderBriefing);
        // 11 legacy sections + 4 pillars
        // (privacy, operations, knowledge, sustainability).
        assert_eq!(config.sections.len(), 15);
        assert_eq!(config.sections[0], SectionId::Entity);
        assert!(config.sections.contains(&SectionId::Privacy));
        assert!(config.sections.contains(&SectionId::Operations));
        assert!(config.sections.contains(&SectionId::Knowledge));
        assert!(config.sections.contains(&SectionId::Sustainability));
        assert!(config.period.is_none());
    }

    #[test]
    fn monthly_update_sections() {
        let sections = ReportProfile::MonthlyUpdate.default_sections();
        assert_eq!(sections.len(), 8);
        assert_eq!(sections[0], SectionId::ExecutiveSummary);
        assert_eq!(sections[7], SectionId::AskNextSteps);
    }

    #[test]
    fn board_pack_sections() {
        let sections = ReportProfile::BoardPack.default_sections();
        assert_eq!(sections.len(), 7);
        assert_eq!(sections[0], SectionId::Financials);
    }

    #[test]
    fn register_is_an_explicit_current_checkout_only() {
        let config = build_config("data-room", Some("field-register"), None, None).unwrap();
        assert_eq!(config.sections, vec![SectionId::FieldRegister]);
        assert!(build_config("data-room", Some("field-register,people"), None, None).is_err());
        assert!(
            build_config(
                "data-room",
                Some("field-register"),
                None,
                Some("2026-Q1".into())
            )
            .is_err()
        );
        for name in ["board-pack", "monthly-update", "founder-briefing"] {
            assert!(build_config(name, Some("field-register"), None, None).is_err());
        }
    }

    #[test]
    fn data_room_sections() {
        let sections = ReportProfile::DataRoom.default_sections();
        assert_eq!(sections.len(), 8);
        assert_eq!(sections[0], SectionId::Entity);
        assert_eq!(sections[6], SectionId::Fundraising);
        assert_eq!(sections[7], SectionId::OperatingRecords);
        for profile in ["board-pack", "monthly-update", "founder-briefing"] {
            assert!(build_config(profile, Some("operating-records"), None, None).is_err());
            let config = ReportConfig::from_profile(profile.parse().unwrap());
            assert!(!config.includes_operating_records().unwrap());
            assert!(
                config
                    .with_sections(vec![SectionId::OperatingRecords])
                    .includes_operating_records()
                    .is_err()
            );
        }
        let restricted = build_config("data-room", Some("people"), None, None).unwrap();
        assert!(!restricted.includes_operating_records().unwrap());
    }

    #[test]
    fn profile_roundtrip() {
        for profile in [
            ReportProfile::FounderBriefing,
            ReportProfile::MonthlyUpdate,
            ReportProfile::BoardPack,
            ReportProfile::DataRoom,
        ] {
            let s = profile.to_string();
            let parsed: ReportProfile = s.parse().unwrap();
            assert_eq!(parsed, profile);
        }
    }

    #[test]
    fn section_roundtrip() {
        for section in [
            SectionId::Entity,
            SectionId::ExecutiveSummary,
            SectionId::FinancialHighlights,
            SectionId::OkrProgress,
            SectionId::DecisionsMade,
            SectionId::CapTable,
            SectionId::RiskRegister,
            SectionId::Fundraising,
            SectionId::OperatingRecords,
            SectionId::Privacy,
            SectionId::Operations,
            SectionId::Knowledge,
            SectionId::Sustainability,
        ] {
            let s = section.to_string();
            let parsed: SectionId = s.parse().unwrap();
            assert_eq!(parsed, section);
        }
    }

    #[test]
    fn section_template_names_are_kebab_case() {
        assert_eq!(
            SectionId::ExecutiveSummary.template_name(),
            "executive-summary"
        );
        assert_eq!(
            SectionId::FinancialHighlights.template_name(),
            "financial-highlights"
        );
        assert_eq!(SectionId::KeyMetrics.template_name(), "key-metrics");
        assert_eq!(SectionId::OkrProgress.template_name(), "okr-progress");
        assert_eq!(SectionId::DecisionsMade.template_name(), "decisions-made");
        assert_eq!(SectionId::AskNextSteps.template_name(), "ask-next-steps");
        assert_eq!(SectionId::CapTable.template_name(), "cap-table");
        assert_eq!(SectionId::RiskRegister.template_name(), "risk-register");
    }

    #[test]
    fn config_serializes_to_json() {
        let config = ReportConfig::from_profile(ReportProfile::MonthlyUpdate)
            .with_period("2026-Q1".to_string());
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["profile"], "monthly-update");
        assert_eq!(json["period"], "2026-Q1");
        let sections = json["sections"].as_array().unwrap();
        assert_eq!(sections[0], "executive-summary");
    }

    #[test]
    fn config_deserializes_from_json() {
        let json = r#"{
            "profile": "board-pack",
            "sections": ["financials", "okr-progress", "cap-table"],
            "period": "2026-Q1"
        }"#;
        let config: ReportConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.profile, ReportProfile::BoardPack);
        assert_eq!(config.sections.len(), 3);
        assert_eq!(config.period.as_deref(), Some("2026-Q1"));
    }

    #[test]
    fn cover_titles() {
        assert_eq!(
            ReportProfile::FounderBriefing.cover_title(),
            "Company Briefing"
        );
        assert_eq!(
            ReportProfile::MonthlyUpdate.cover_title(),
            "Monthly Investor Update"
        );
        assert_eq!(ReportProfile::BoardPack.cover_title(), "Board Pack");
        assert_eq!(ReportProfile::DataRoom.cover_title(), "Data Room");
    }

    #[test]
    fn invalid_profile_parse() {
        assert!("invalid".parse::<ReportProfile>().is_err());
    }

    #[test]
    fn invalid_section_parse() {
        assert!("nonexistent-section".parse::<SectionId>().is_err());
    }
}
