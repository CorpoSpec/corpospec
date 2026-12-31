use serde::{Deserialize, Serialize};

use crate::api_endpoint::ApiEndpoint;
use crate::brand::*;
use crate::change_request::ChangeRequest;
use crate::consent_record::StandaloneConsentRecord;
use crate::dpa::DataProcessingAgreement;
use crate::emissions_inventory::EmissionsInventory;
use crate::entity::Entity;
use crate::equity::{Stakeholder, StockClass};
use crate::feature_flag::FeatureFlagRecord;
use crate::financial::{BankAccountRegistry, FinancialModel};
use crate::gdpr_dpia::GdprDpia;
use crate::gdpr_processing_record::GdprProcessingRecord;
use crate::gdpr_subject_request::GdprSubjectRequest;
use crate::governance::{BdrRecord, Board, Okr, Resolution, RiskRegister};
use crate::incident::Incident;
use crate::integration::Integration;
use crate::jurisdiction::JurisdictionProfileDe;
use crate::knowledge_artefact::KnowledgeArtefact;
use crate::legal::{Contract, LegalActionItem, Policy, SecurityControl};
use crate::manifest::Manifest;
use crate::market::{
    Campaign, Competitor, GtmStrategy, Icp, MarketSizing, Monetization, ServicesPricing,
};
use crate::meeting_record::MeetingRecord;
use crate::metrics::MetricDefinition;
use crate::people::{OrgStructure, Person, Role};
use crate::process_map::ProcessMap;
use crate::product::{FeatureMatrix, Product, ProductFeature};
use crate::release_record::ReleaseRecord;
use crate::retention_schedule::RetentionSchedule;
use crate::runbook::Runbook;
use crate::service_catalog_entry::ServiceCatalogEntry;
use crate::service_level_agreement::ServiceLevelAgreement;
use crate::sop::StandardOperatingProcedure;
use crate::subprocessor::SubprocessorEntry;
use crate::supply_chain_due_diligence::SupplyChainDueDiligence;
use crate::sustainability_disclosure::SustainabilityDisclosure;

/// Top-level data structure serialized to JSON for Typst consumption.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompanyData {
    pub generated_at: String,
    pub manifest: Manifest,
    pub entities: Vec<Entity>,
    pub jurisdiction: JurisdictionData,
    pub equity: EquityData,
    pub financials: FinancialsData,
    pub people: PeopleData,
    pub products: Vec<Product>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_matrix: Option<FeatureMatrix>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub product_features: Vec<ProductFeature>,
    pub market: MarketData,
    pub metrics: Vec<MetricDefinition>,
    pub governance: GovernanceData,
    pub brand: BrandData,
    pub legal: LegalData,
    pub integrations: Vec<Integration>,
    /// GDPR processing records, DPIAs, subject requests,
    /// consents, DPAs, subprocessors, retention schedules.
    #[serde(default, skip_serializing_if = "PrivacyData::is_empty")]
    pub privacy: PrivacyData,
    /// service catalog, SLAs, SOPs, runbooks, processes,
    /// incidents, change requests, releases, API endpoints, feature flags.
    #[serde(default, skip_serializing_if = "OperationsData::is_empty")]
    pub operations: OperationsData,
    /// knowledge artefacts and meeting records.
    #[serde(default, skip_serializing_if = "KnowledgeData::is_empty")]
    pub knowledge: KnowledgeData,
    /// emissions inventories, sustainability disclosures,
    /// supply-chain due-diligence evidence.
    #[serde(default, skip_serializing_if = "SustainabilityData::is_empty")]
    pub sustainability: SustainabilityData,
}

/// Jurisdiction-specific profiles grouped by country code.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JurisdictionData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<JurisdictionProfileDe>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EquityData {
    pub stock_classes: Vec<StockClass>,
    pub stakeholders: Vec<Stakeholder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shareholders: Vec<crate::shareholder::Shareholder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub share_registers: Vec<crate::share_register::ShareRegister>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transactions: Vec<crate::equity_transaction::EquityTransaction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FinancialsData {
    pub models: Vec<FinancialModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_accounts: Option<BankAccountRegistry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PeopleData {
    pub team: Vec<Person>,
    pub roles: Vec<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_structure: Option<OrgStructure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MarketData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizing: Option<MarketSizing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtm_strategy: Option<GtmStrategy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub campaigns: Vec<Campaign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub services_pricing: Option<ServicesPricing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icps: Vec<Icp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub competitors: Vec<Competitor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monetizations: Vec<Monetization>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GovernanceData {
    pub decisions: Vec<BdrRecord>,
    pub okrs: Vec<Okr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Board>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resolutions: Vec<Resolution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_register: Option<RiskRegister>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foundation: Option<BrandFoundation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<BrandColors>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typography: Option<BrandTypography>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<BrandLogo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<BrandVoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub architecture: Option<BrandArchitecture>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LegalData {
    pub contracts: Vec<Contract>,
    pub controls: Vec<SecurityControl>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub policies: Vec<Policy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_items: Vec<LegalActionItem>,
}

/// privacy and data-protection records.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PrivacyData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processing_records: Vec<GdprProcessingRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dpias: Vec<GdprDpia>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subject_requests: Vec<GdprSubjectRequest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consents: Vec<StandaloneConsentRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dpas: Vec<DataProcessingAgreement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subprocessors: Vec<SubprocessorEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retention_schedules: Vec<RetentionSchedule>,
}

impl PrivacyData {
    pub fn is_empty(&self) -> bool {
        self.processing_records.is_empty()
            && self.dpias.is_empty()
            && self.subject_requests.is_empty()
            && self.consents.is_empty()
            && self.dpas.is_empty()
            && self.subprocessors.is_empty()
            && self.retention_schedules.is_empty()
    }
}

/// operations pillar: service catalog, SLAs, SOPs, runbooks,
/// processes, incidents, change requests, releases, API endpoints,
/// feature flags. The shape lets the briefing report describe both the
/// "what we run" surface (services, endpoints) and the "how we run it"
/// surface (SOPs, runbooks, processes, change/incident discipline).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OperationsData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<ServiceCatalogEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slas: Vec<ServiceLevelAgreement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sops: Vec<StandardOperatingProcedure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runbooks: Vec<Runbook>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processes: Vec<ProcessMap>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incidents: Vec<Incident>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub change_requests: Vec<ChangeRequest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<ReleaseRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub api_endpoints: Vec<ApiEndpoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feature_flags: Vec<FeatureFlagRecord>,
}

impl OperationsData {
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
            && self.slas.is_empty()
            && self.sops.is_empty()
            && self.runbooks.is_empty()
            && self.processes.is_empty()
            && self.incidents.is_empty()
            && self.change_requests.is_empty()
            && self.releases.is_empty()
            && self.api_endpoints.is_empty()
            && self.feature_flags.is_empty()
    }
}

/// knowledge pillar: institutional documentation
/// (architecture overviews, post-mortems, training notes) plus
/// recorded meeting decisions. Keeps the "knowledge graph" surface
/// of a CorpoSpec repository legible without leaking ad-hoc Markdown.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KnowledgeData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artefacts: Vec<KnowledgeArtefact>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meetings: Vec<MeetingRecord>,
}

impl KnowledgeData {
    pub fn is_empty(&self) -> bool {
        self.artefacts.is_empty() && self.meetings.is_empty()
    }
}

/// sustainability pillar: emissions inventories,
/// disclosures (CSRD / SBTi), and supply-chain due-diligence evidence
/// (CSDDD / LkSG).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SustainabilityData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emissions_inventories: Vec<EmissionsInventory>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disclosures: Vec<SustainabilityDisclosure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supply_chain_due_diligence: Vec<SupplyChainDueDiligence>,
}

impl SustainabilityData {
    pub fn is_empty(&self) -> bool {
        self.emissions_inventories.is_empty()
            && self.disclosures.is_empty()
            && self.supply_chain_due_diligence.is_empty()
    }
}
