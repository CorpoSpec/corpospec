//! Sustainability disclosure
//!
//! Captures CSRD (Directive (EU) 2022/2464) reports built on the
//! European Sustainability Reporting Standards (ESRS, Delegated
//! Regulation (EU) 2023/2772). ISSB IFRS S1 (general sustainability)
//! and IFRS S2 (climate) for non-EU disclosures. SASB / GRI / TCFD
//! optional cross-references. Double-materiality assessment (financial
//! materiality + impact materiality) is mandatory under CSRD; single
//! materiality (financial-only) under IFRS S-Standards.

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::emissions_inventory::AssuranceLevel;

/// Disclosure framework.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DisclosureFramework {
    /// CSRD + ESRS (EU).
    CsrdEsrs,
    /// IFRS S1 — General sustainability disclosures.
    IfrsS1,
    /// IFRS S2 — Climate-related disclosures.
    IfrsS2,
    /// SASB (Sustainability Accounting Standards Board).
    Sasb,
    /// GRI (Global Reporting Initiative).
    Gri,
    /// TCFD (Task Force on Climate-related Financial Disclosures).
    Tcfd,
    /// CDP (Carbon Disclosure Project).
    Cdp,
}

/// ESRS topical standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum EsrsTopic {
    /// ESRS 1 — General requirements.
    #[serde(rename = "esrs_1_general")]
    Esrs1General,
    /// ESRS 2 — General disclosures.
    #[serde(rename = "esrs_2_general_disclosures")]
    Esrs2GeneralDisclosures,
    /// ESRS E1 — Climate change.
    #[serde(rename = "esrs_e1_climate")]
    EsrsE1Climate,
    /// ESRS E2 — Pollution.
    #[serde(rename = "esrs_e2_pollution")]
    EsrsE2Pollution,
    /// ESRS E3 — Water and marine resources.
    #[serde(rename = "esrs_e3_water")]
    EsrsE3Water,
    /// ESRS E4 — Biodiversity and ecosystems.
    #[serde(rename = "esrs_e4_biodiversity")]
    EsrsE4Biodiversity,
    /// ESRS E5 — Resource use and circular economy.
    #[serde(rename = "esrs_e5_resources")]
    EsrsE5Resources,
    /// ESRS S1 — Own workforce.
    #[serde(rename = "esrs_s1_workforce")]
    EsrsS1Workforce,
    /// ESRS S2 — Workers in the value chain.
    #[serde(rename = "esrs_s2_value_chain_workers")]
    EsrsS2ValueChainWorkers,
    /// ESRS S3 — Affected communities.
    #[serde(rename = "esrs_s3_communities")]
    EsrsS3Communities,
    /// ESRS S4 — Consumers and end-users.
    #[serde(rename = "esrs_s4_consumers")]
    EsrsS4Consumers,
    /// ESRS G1 — Business conduct.
    #[serde(rename = "esrs_g1_conduct")]
    EsrsG1Conduct,
}

/// Materiality side (CSRD double-materiality).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Materiality {
    /// Effect on enterprise value (outside-in).
    Financial,
    /// Effect on planet/people (inside-out).
    Impact,
    /// Both (double-material).
    Double,
}

/// Material topic (output of double-materiality assessment).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MaterialTopic {
    /// Topical standard.
    pub topic: EsrsTopic,
    pub materiality: Materiality,
    pub rationale: String,
    /// Sub-topics covered (e.g. "GHG emissions", "Energy mix").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_topics: Vec<String>,
}

/// Disclosure lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DisclosureStatus {
    Draft,
    InAssurance,
    /// Approved by board / audit committee.
    Approved,
    Filed,
    Published,
    Restated,
}

/// Sustainability disclosure record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SustainabilityDisclosure {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub framework: DisclosureFramework,
    pub reporting_period_start: IsoDate,
    pub reporting_period_end: IsoDate,
    /// Result of the (double-)materiality assessment.
    pub material_topics: Vec<MaterialTopic>,
    /// PathRefs into emission inventory records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["emissions-inventory"])))]
    pub emission_inventory_refs: Vec<PathRef>,
    pub assurance_level: AssuranceLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assurance_provider: Option<String>,
    /// PathRef to assurance opinion artefact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub assurance_opinion_ref: Option<PathRef>,
    pub status: DisclosureStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filed_at: Option<IsoDate>,
    /// PathRef to the published report (XBRL or PDF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub published_report: Option<PathRef>,
    pub created_at: IsoDate,
}

impl SustainabilityDisclosure {
    /// Whether double-materiality coverage applies (CSRD requirement).
    pub fn requires_double_materiality(&self) -> bool {
        matches!(self.framework, DisclosureFramework::CsrdEsrs)
    }

    /// Whether all material topics have a double-materiality
    /// designation (required for CSRD).
    pub fn double_materiality_complete(&self) -> bool {
        if !self.requires_double_materiality() {
            return true;
        }
        self.material_topics
            .iter()
            .all(|t| matches!(t.materiality, Materiality::Double))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_disclosure() -> SustainabilityDisclosure {
        SustainabilityDisclosure {
            id: PathRef("sustainability/disclosures/csrd-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            framework: DisclosureFramework::CsrdEsrs,
            reporting_period_start: IsoDate("2026-01-01".into()),
            reporting_period_end: IsoDate("2026-12-31".into()),
            material_topics: vec![
                MaterialTopic {
                    topic: EsrsTopic::EsrsE1Climate,
                    materiality: Materiality::Double,
                    rationale: "Climate transition risk + opportunity material to enterprise value AND emissions material to planet.".into(),
                    sub_topics: vec!["ghg_emissions".into(), "energy_mix".into()],
                },
                MaterialTopic {
                    topic: EsrsTopic::EsrsS1Workforce,
                    materiality: Materiality::Double,
                    rationale: "Pay-equity exposure (financial: EU 2023/970 fines) AND welfare of own workforce (impact).".into(),
                    sub_topics: vec!["working_conditions".into(), "pay_equity".into()],
                },
            ],
            emission_inventory_refs: vec![PathRef("sustainability/emissions/2026".into())],
            assurance_level: AssuranceLevel::Limited,
            assurance_provider: Some("Example Auditor".into()),
            assurance_opinion_ref: Some(PathRef("sustainability/assurance/2026-auditor.pdf".into())),
            status: DisclosureStatus::Filed,
            filed_at: Some(IsoDate("2027-04-30".into())),
            published_report: Some(PathRef(
                "sustainability/reports/2026-csrd.xhtml".into(),
            )),
            created_at: IsoDate("2027-02-01".into()),
        }
    }

    #[test]
    fn esrs_topic_explicit_rename() {
        assert_eq!(
            serde_json::to_string(&EsrsTopic::EsrsE1Climate).unwrap(),
            "\"esrs_e1_climate\""
        );
        assert_eq!(
            serde_json::to_string(&EsrsTopic::EsrsS2ValueChainWorkers).unwrap(),
            "\"esrs_s2_value_chain_workers\""
        );
    }

    #[test]
    fn double_materiality_required_for_csrd() {
        let d = sample_disclosure();
        assert!(d.requires_double_materiality());
        assert!(d.double_materiality_complete());
    }

    #[test]
    fn double_materiality_not_required_for_ifrs() {
        let mut d = sample_disclosure();
        d.framework = DisclosureFramework::IfrsS2;
        // Single materiality OK under IFRS.
        d.material_topics[0].materiality = Materiality::Financial;
        assert!(!d.requires_double_materiality());
        assert!(d.double_materiality_complete()); // trivially true
    }

    #[test]
    fn double_materiality_incomplete_when_single_topic() {
        let mut d = sample_disclosure();
        d.material_topics[1].materiality = Materiality::Financial; // not Double
        assert!(!d.double_materiality_complete());
    }
}
