//! Information-asset inventory
//!
//! ISO/IEC 27001:2022 Cl. 5.9 (inventory of information and other
//! associated assets) + ISO/IEC 27002:2022 Cl. 5.9 require a
//! maintained inventory of in-scope assets, classified and assigned
//! to an owner. NIST CSF 2.0 ID.AM (Asset Management) sub-category.
//! PCI DSS v4.0 Cl. 9.4.1 requires asset inventory for cardholder-
//! data scope. CSDDD also requires identifying value-chain assets for
//! due diligence.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Asset kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InventoryAssetKind {
    /// Data set (database, file repository).
    Data,
    /// System / service / application.
    System,
    /// Endpoint (laptop, phone, IoT).
    Endpoint,
    /// Network device (router, firewall).
    NetworkDevice,
    /// Cloud resource (S3, RDS, VPC).
    CloudResource,
    /// Container / image / cluster.
    Container,
    /// Physical facility / office.
    Facility,
    /// Document / specification.
    Document,
    /// Business process.
    Process,
    /// Intellectual property (PathRef to intellectual_property.rs).
    IntellectualProperty,
    /// Supplier-managed asset (third-party SaaS).
    Vendor,
    /// People / role-based asset (key person).
    Person,
    /// Code repository / artefact.
    CodeRepository,
    /// API surface (PathRef to api_endpoint.rs).
    ApiSurface,
    /// AI/ML model.
    Model,
    /// Credential / secret (key, certificate).
    Credential,
}

/// Classification level (often parallel to Confidentiality but with
/// a separate, more granular axis for risk modelling).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssetCriticality {
    /// Low value, easily replaceable.
    Low,
    /// Material — disruption is noticeable.
    Material,
    /// High — disruption blocks business.
    High,
    /// Mission-critical — total dependency.
    MissionCritical,
}

/// Disposal method (ISO 27001 A.7.14 secure disposal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DisposalMethod {
    /// Cryptographic erase (DEK / KEK rotation).
    CryptoErase,
    /// Physical destruction (shred / pulverise).
    PhysicalDestruction,
    /// Secure wipe / DoD 5220.22-M.
    SecureWipe,
    /// Return to vendor.
    ReturnToVendor,
    /// Standard recycle.
    Recycle,
    /// Not applicable.
    None,
}

/// Asset lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssetLifecycle {
    /// Procured but not yet active.
    Provisioning,
    /// In service.
    Active,
    /// Decommissioning underway.
    Decommissioning,
    /// Retired (out of service, awaiting disposal).
    Retired,
    /// Disposed (fully gone).
    Disposed,
}

/// Information-asset record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AssetInventoryEntry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: InventoryAssetKind,
    pub name: String,
    pub description: String,
    /// PathRef to the canonical record in another pillar (where
    /// applicable; e.g. vendor.rs entry for a vendor asset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor", "intellectual-property", "api-endpoint", "person"])))]
    pub canonical_ref: Option<PathRef>,
    /// Owner — has accountability.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Custodian — operates day-to-day.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub custodian: PathRef,
    pub confidentiality: Confidentiality,
    pub pii_class: PiiClass,
    pub criticality: AssetCriticality,
    /// Where the asset lives (physical address / cloud region /
    /// system path).
    pub location: String,
    /// Retention narrative.
    pub retention_policy: String,
    pub disposal_method: DisposalMethod,
    /// Regulatory implications free-form (e.g. "GDPR Art. 9 special
    /// category — DPIA required").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regulatory_implications: Option<String>,
    pub lifecycle: AssetLifecycle,
    pub provisioned_on: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_on: Option<IsoDate>,
    pub last_reviewed: IsoDate,
    pub next_review_due: IsoDate,
}

impl AssetInventoryEntry {
    /// Whether the asset is in active service.
    pub fn is_active(&self) -> bool {
        matches!(self.lifecycle, AssetLifecycle::Active)
    }

    /// Whether a mission-critical asset has lapsed review.
    pub fn critical_review_lapsed(&self, today: &IsoDate) -> bool {
        matches!(
            self.criticality,
            AssetCriticality::High | AssetCriticality::MissionCritical
        ) && today.0.as_str() > self.next_review_due.0.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_asset() -> AssetInventoryEntry {
        AssetInventoryEntry {
            id: PathRef("security/assets/postgres-prod".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: InventoryAssetKind::CloudResource,
            name: "Production PostgreSQL cluster".into(),
            description: "Primary OLTP store for tenant data".into(),
            canonical_ref: Some(PathRef("infra/postgres/test".into())),
            owner: PathRef("people/team/cto".into()),
            custodian: PathRef("people/team/sre".into()),
            confidentiality: Confidentiality::Restricted,
            pii_class: PiiClass::Personal,
            criticality: AssetCriticality::MissionCritical,
            location: "Primary region".into(),
            retention_policy:
                "Customer data — retained per customer DPA; default 7y post-tenant-termination"
                    .into(),
            disposal_method: DisposalMethod::CryptoErase,
            regulatory_implications: Some("GDPR Art. 5 + 32; SOC 2 CC6; ISO 27001 A.5.34".into()),
            lifecycle: AssetLifecycle::Active,
            provisioned_on: IsoDate("2025-09-01".into()),
            retired_on: None,
            last_reviewed: IsoDate("2026-04-15".into()),
            next_review_due: IsoDate("2026-10-15".into()),
        }
    }

    #[test]
    fn criticality_orderable() {
        assert!(AssetCriticality::MissionCritical > AssetCriticality::High);
    }

    #[test]
    fn is_active_true() {
        let a = sample_asset();
        assert!(a.is_active());
    }

    #[test]
    fn critical_review_lapsed_false_before_due() {
        let a = sample_asset();
        assert!(!a.critical_review_lapsed(&IsoDate("2026-09-01".into())));
    }

    #[test]
    fn critical_review_lapsed_true_after_due() {
        let a = sample_asset();
        assert!(a.critical_review_lapsed(&IsoDate("2026-11-01".into())));
    }
}
