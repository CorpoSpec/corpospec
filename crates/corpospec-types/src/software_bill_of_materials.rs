//! Software Bill of Materials
//!
//! Encodes SBOM per SPDX 2.3 ISO/IEC 5962:2021 or CycloneDX 1.5
//! formats. CISA SBOM Minimum Elements (NTIA 2021): supplier, name,
//! version, unique identifier (PURL / CPE / SWID), dependency
//! relationship, author. EU CRA (Cyber Resilience Act, Reg. (EU)
//! 2024/2847) Art. 13 requires manufacturers to maintain SBOMs for
//! products with digital elements. EO 14028 §4(e) imposes the same in
//! US federal procurement.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// SBOM format standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SbomFormat {
    /// SPDX 2.3 (ISO/IEC 5962:2021).
    Spdx23,
    /// SPDX 3.0.
    Spdx30,
    /// CycloneDX 1.4.
    Cyclonedx14,
    /// CycloneDX 1.5.
    Cyclonedx15,
    /// CycloneDX 1.6.
    Cyclonedx16,
    /// SWID Tag (ISO/IEC 19770-2).
    Swid,
}

/// Identifier kind (CISA NTIA: PURL, CPE, SWID).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ComponentIdKind {
    /// Package URL (pkg:type/namespace/name@version).
    Purl,
    /// Common Platform Enumeration (NIST).
    Cpe,
    /// Software ID tag (ISO/IEC 19770-2).
    Swid,
    /// CycloneDX bom-ref.
    BomRef,
}

/// Cryptographic hash algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HashAlgorithm {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
    Blake2b,
    Blake3,
}

/// Hashes attached to a component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ComponentHash {
    pub algorithm: HashAlgorithm,
    pub value: String,
}

/// Component identifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ComponentIdentifier {
    pub kind: ComponentIdKind,
    pub value: String,
}

/// One SBOM component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SbomComponent {
    pub name: String,
    pub version: String,
    /// Supplier name (CISA NTIA min element).
    pub supplier: String,
    /// Author (often == supplier; CISA NTIA min element).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Identifiers (PURL, CPE, SWID, bom-ref).
    pub identifiers: Vec<ComponentIdentifier>,
    /// SPDX license identifier or expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// Hashes (recommended: SHA-256).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hashes: Vec<ComponentHash>,
    /// Dependencies (bom-ref of dependent components).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    /// PathRefs into vulnerability records for this component.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vulnerability"])))]
    pub vulnerability_refs: Vec<PathRef>,
}

/// SBOM record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SoftwareBillOfMaterials {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub format: SbomFormat,
    /// PathRef to the subject (product, service, container image).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product", "service-catalog-entry"])))]
    pub subject: PathRef,
    /// Subject version (SemVer or git SHA).
    pub subject_version: String,
    /// Tool that generated the SBOM (e.g. "syft@0.84.0", "cdxgen@10.0").
    pub generator: String,
    pub generated_at: IsoDate,
    pub components: Vec<SbomComponent>,
    /// PathRef to the raw SBOM artefact (SPDX JSON / CycloneDX XML).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: Option<PathRef>,
    /// Whether the SBOM has been digitally signed (cosign, etc.).
    pub signed: bool,
    /// PathRef to the signing key / cert.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub signing_cert_ref: Option<PathRef>,
}

impl SoftwareBillOfMaterials {
    /// Count of components with at least one known vulnerability.
    pub fn vulnerable_component_count(&self) -> usize {
        self.components
            .iter()
            .filter(|c| !c.vulnerability_refs.is_empty())
            .count()
    }

    /// Whether every component carries at least one identifier.
    pub fn all_components_identified(&self) -> bool {
        self.components.iter().all(|c| !c.identifiers.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_sbom() -> SoftwareBillOfMaterials {
        SoftwareBillOfMaterials {
            id: PathRef("security/sboms/demo-server-1.0.0".into()),
            format: SbomFormat::Cyclonedx15,
            subject: PathRef("product/demo-service".into()),
            subject_version: "1.0.0".into(),
            generator: "syft@0.84.0".into(),
            generated_at: IsoDate("2026-05-01".into()),
            components: vec![
                SbomComponent {
                    name: "tokio".into(),
                    version: "1.40.0".into(),
                    supplier: "Tokio Contributors".into(),
                    author: None,
                    identifiers: vec![ComponentIdentifier {
                        kind: ComponentIdKind::Purl,
                        value: "pkg:cargo/tokio@1.40.0".into(),
                    }],
                    license: Some("MIT".into()),
                    hashes: vec![ComponentHash {
                        algorithm: HashAlgorithm::Sha256,
                        value: "abc123…".into(),
                    }],
                    depends_on: vec![],
                    vulnerability_refs: vec![],
                },
                SbomComponent {
                    name: "openssl".into(),
                    version: "3.0.0".into(),
                    supplier: "OpenSSL Project".into(),
                    author: None,
                    identifiers: vec![ComponentIdentifier {
                        kind: ComponentIdKind::Purl,
                        value: "pkg:generic/openssl@3.0.0".into(),
                    }],
                    license: Some("Apache-2.0".into()),
                    hashes: vec![],
                    depends_on: vec![],
                    vulnerability_refs: vec![PathRef("security/cves/CVE-2026-0001".into())],
                },
            ],
            artefact_ref: Some(PathRef("security/sboms/demo-server-1.0.0.cdx.json".into())),
            signed: true,
            signing_cert_ref: Some(PathRef("security/signing/cosign-key-2026".into())),
        }
    }

    #[test]
    fn vulnerable_count() {
        let s = sample_sbom();
        assert_eq!(s.vulnerable_component_count(), 1);
    }

    #[test]
    fn all_components_identified() {
        let s = sample_sbom();
        assert!(s.all_components_identified());
    }

    #[test]
    fn detects_unidentified_component() {
        let mut s = sample_sbom();
        s.components[0].identifiers.clear();
        assert!(!s.all_components_identified());
    }
}
