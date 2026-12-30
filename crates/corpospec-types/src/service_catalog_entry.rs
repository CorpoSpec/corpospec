//! Service-catalogue entry — ITIL 4 service-catalog
//! management practice.
//!
//! ITIL distinguishes between business services (visible to customer)
//! and technical services (the supporting components). Each service
//! has owner, SLO, dependencies, deployment posture, deprecation
//! plan. SOC 2 CC2.1 (objectives + system boundaries) + ISO 27001 Cl.
//! 5.9 (asset inventory — services are assets) trace here.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Service tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ServiceTier {
    /// Business service (customer-facing).
    Business,
    /// Customer-facing application.
    CustomerFacing,
    /// Internal application.
    Internal,
    /// Technical supporting service (databases, queues, caches).
    Technical,
    /// Infrastructure (compute, network, storage).
    Infrastructure,
    /// Third-party-provided (SaaS we consume).
    ThirdParty,
}

/// Deployment posture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ServiceDeploymentPosture {
    /// Multi-region active-active.
    MultiRegionActiveActive,
    /// Active-passive across regions.
    MultiRegionActivePassive,
    /// Single region with multi-AZ HA.
    SingleRegionMultiAz,
    /// Single zone (no HA).
    SingleZone,
    /// SaaS-hosted (third-party).
    ThirdPartyHosted,
    /// On-premise / colo.
    OnPremise,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    /// Under development.
    Development,
    /// Alpha / internal preview.
    Alpha,
    /// Beta / external preview.
    Beta,
    /// General availability.
    Ga,
    /// Maintenance mode.
    Maintenance,
    /// Deprecated.
    Deprecated,
    /// Decommissioned.
    Decommissioned,
}

/// Service criticality (drives SLA / DR posture).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ServiceCriticality {
    Tier4,
    Tier3,
    Tier2,
    Tier1,
    /// Mission-critical.
    Tier0,
}

/// Service-catalogue entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ServiceCatalogEntry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub description: String,
    pub tier: ServiceTier,
    pub status: ServiceStatus,
    pub criticality: ServiceCriticality,
    pub deployment_posture: ServiceDeploymentPosture,
    /// PathRef to the owning team.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// On-call rotation reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub on_call_rotation_ref: Option<PathRef>,
    /// SLA reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-level-agreement"])))]
    pub sla_ref: Option<PathRef>,
    /// Disaster-recovery plan reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["disaster-recovery-plan"])))]
    pub dr_plan_ref: Option<PathRef>,
    /// Business-continuity plan reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["business-continuity-plan"])))]
    pub bcp_ref: Option<PathRef>,
    /// PathRefs to depended-on services.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-catalog-entry", "artefact"])))]
    pub depends_on: Vec<PathRef>,
    /// PathRefs to services that depend on this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-catalog-entry", "product"])))]
    pub dependents: Vec<PathRef>,
    /// PathRefs to API endpoints exposed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["api-endpoint"])))]
    pub api_endpoints: Vec<PathRef>,
    /// PathRefs to assets (asset_inventory.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub asset_refs: Vec<PathRef>,
    /// Documentation URL or PathRef.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub documentation_ref: Option<PathRef>,
    /// PII class processed by this service.
    pub pii_class: PiiClass,
    /// Tech stack (free-form list).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tech_stack: Vec<String>,
    pub provisioned_on: IsoDate,
    /// Date deprecation announced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated_on: Option<IsoDate>,
    /// Date decommissioning is scheduled / completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decommission_on: Option<IsoDate>,
}

impl ServiceCatalogEntry {
    /// Whether the service is in active use.
    pub fn is_in_use(&self) -> bool {
        matches!(
            self.status,
            ServiceStatus::Alpha
                | ServiceStatus::Beta
                | ServiceStatus::Ga
                | ServiceStatus::Maintenance
        )
    }

    /// Whether Tier-0 / Tier-1 services have the mandated controls
    /// (SLA + DR + BCP all present).
    pub fn critical_controls_complete(&self) -> bool {
        if !matches!(
            self.criticality,
            ServiceCriticality::Tier0 | ServiceCriticality::Tier1
        ) {
            return true;
        }
        self.sla_ref.is_some() && self.dr_plan_ref.is_some() && self.bcp_ref.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_service() -> ServiceCatalogEntry {
        ServiceCatalogEntry {
            id: PathRef("product/services/demo-server".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "demo-server".into(),
            description: "Application data service".into(),
            tier: ServiceTier::Business,
            status: ServiceStatus::Beta,
            criticality: ServiceCriticality::Tier1,
            deployment_posture: ServiceDeploymentPosture::SingleRegionMultiAz,
            owner: PathRef("people/team/cto".into()),
            on_call_rotation_ref: Some(PathRef("operations/oncall/server-rotation".into())),
            sla_ref: Some(PathRef("product/slas/portal-annual-2026".into())),
            dr_plan_ref: Some(PathRef("security/dr/postgres-prod".into())),
            bcp_ref: Some(PathRef("security/bcp/payroll".into())),
            depends_on: vec![PathRef("infra/postgres/test".into())],
            dependents: vec![PathRef("product/portal".into())],
            api_endpoints: vec![PathRef("product/api/portal/list-items".into())],
            asset_refs: vec![PathRef("security/assets/postgres-prod".into())],
            documentation_ref: Some(PathRef("public/docs/server".into())),
            pii_class: PiiClass::Personal,
            tech_stack: vec!["rust".into(), "axum".into(), "postgres".into()],
            provisioned_on: IsoDate("2025-09-01".into()),
            deprecated_on: None,
            decommission_on: None,
        }
    }

    #[test]
    fn criticality_orderable() {
        assert!(ServiceCriticality::Tier0 > ServiceCriticality::Tier1);
    }

    #[test]
    fn is_in_use_true_in_beta() {
        let s = sample_service();
        assert!(s.is_in_use());
    }

    #[test]
    fn critical_controls_complete_for_tier1() {
        let s = sample_service();
        assert!(s.critical_controls_complete());
    }

    #[test]
    fn critical_controls_incomplete_when_missing_sla() {
        let mut s = sample_service();
        s.sla_ref = None;
        assert!(!s.critical_controls_complete());
    }
}
