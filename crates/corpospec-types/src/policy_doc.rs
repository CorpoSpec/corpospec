//! Internal policy umbrella
//!
//! Captures every formal policy a company maintains. ISO 27001:2022
//! Cl. 5.2 (information-security policy) + A.5.1 + A.5.10 + A.7.7
//! require a documented information-security policy, acceptable-use,
//! topic-specific policies (access, classification, retention,
//! cryptography). SOC 2 CC1.1 / CC1.2 (control environment) + CC2.1
//! (communication) trace here. DE AGG §12 requires an
//! anti-discrimination policy + complaints procedure; LkSG §6 a
//! policy statement; HinSchG a whistleblower-protection policy. ESRS
//! G1 (business conduct) reports policy posture.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Policy kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PolicyDocKind {
    /// Information security (overarching ISMS policy).
    InformationSecurity,
    /// Acceptable-use policy.
    AcceptableUse,
    /// Access-control policy.
    AccessControl,
    /// Password / authenticator policy.
    Password,
    /// Cryptography policy.
    Cryptography,
    /// Data classification + handling.
    DataClassification,
    /// Data retention / disposal.
    Retention,
    /// Privacy policy (external-facing).
    Privacy,
    /// Cookie policy.
    Cookie,
    /// Backup + recovery policy.
    Backup,
    /// Bring-your-own-device.
    Byod,
    /// Remote-work policy.
    RemoteWork,
    /// Code of conduct.
    CodeOfConduct,
    /// Anti-discrimination + AGG §12.
    AntiDiscrimination,
    /// Anti-harassment.
    AntiHarassment,
    /// Anti-bribery / corruption.
    AntiBribery,
    /// AML / sanctions / KYC.
    Aml,
    /// Whistleblower-protection.
    Whistleblower,
    /// Vendor / supplier code of conduct.
    SupplierCodeOfConduct,
    /// Disclosure / insider-trading.
    InsiderTrading,
    /// Open-source contribution policy.
    OpenSource,
    /// AI usage / acceptable AI policy.
    AiUsage,
    /// Software development life-cycle.
    Sdlc,
    /// Vulnerability disclosure / responsible-disclosure.
    VulnerabilityDisclosure,
    /// Climate / environmental policy (ESRS E1).
    Environmental,
    /// Health & safety.
    HealthSafety,
    Other,
}

/// Policy audience.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PolicyAudience {
    /// All employees.
    AllEmployees,
    /// Engineering only.
    Engineering,
    /// Contractors + employees.
    Workforce,
    /// External facing (public).
    Public,
    /// Vendors + partners.
    ExternalParties,
    /// Specific role (PathRef in `audience_roles`).
    SpecificRole,
}

/// Policy lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PolicyDocStatus {
    Draft,
    InReview,
    Approved,
    Published,
    Superseded,
    Retired,
}

/// Per-person attestation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PolicyAttestation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    pub attested_on: IsoDate,
    /// PathRef to evidence (signed e-doc).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
}

/// Internal-policy record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PolicyDoc {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: PolicyDocKind,
    pub name: String,
    pub version: Semver,
    pub status: PolicyDocStatus,
    pub audience: PolicyAudience,
    /// Roles in scope when audience == SpecificRole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub audience_roles: Vec<PathRef>,
    /// Document artefact (PDF, MD, Notion).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: PathRef,
    /// PathRefs to the previous superseded versions, in chronological
    /// order (oldest first).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["policy-doc"])))]
    pub supersedes: Vec<PathRef>,
    /// Owner (single accountable).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Approver (board / officer).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub approver: PathRef,
    pub effective_from: IsoDate,
    /// Review cadence (e.g. "P12M").
    pub review_cadence: String,
    pub next_review_due: IsoDate,
    /// Statutory bases this policy implements (e.g. "AGG § 12",
    /// "ISO 27001:2022 A.5.1", "LkSG § 6 Abs. 2", "HinSchG § 15").
    pub statutory_basis: Vec<String>,
    /// Whether explicit attestation is required (e.g. Code of Conduct).
    pub attestation_required: bool,
    /// Attestations by individuals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attestations: Vec<PolicyAttestation>,
    pub confidentiality: Confidentiality,
}

impl PolicyDoc {
    /// Whether the policy is currently in force.
    pub fn is_in_force(&self) -> bool {
        matches!(
            self.status,
            PolicyDocStatus::Approved | PolicyDocStatus::Published
        )
    }

    /// Attestation completion ratio against a candidate population
    /// PathRef set.
    pub fn attestation_completion(&self, population: &[PathRef]) -> f64 {
        if population.is_empty() {
            return 1.0;
        }
        let attested = self
            .attestations
            .iter()
            .filter(|a| population.contains(&a.person))
            .count();
        attested as f64 / population.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_policy() -> PolicyDoc {
        PolicyDoc {
            id: PathRef("legal/policies/staff-conduct".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: PolicyDocKind::CodeOfConduct,
            name: "Code of Conduct".into(),
            version: Semver("2.0.0".into()),
            status: PolicyDocStatus::Published,
            audience: PolicyAudience::Workforce,
            audience_roles: vec![],
            artefact_ref: PathRef("legal/policies/staff-conduct.md".into()),
            supersedes: vec![PathRef("legal/policies/code-of-conduct-2024".into())],
            owner: PathRef("people/team/general-counsel".into()),
            approver: PathRef("people/team/member".into()),
            effective_from: IsoDate("2026-01-01".into()),
            review_cadence: "P12M".into(),
            next_review_due: IsoDate("2027-01-01".into()),
            statutory_basis: vec![
                "AGG § 12 Abs. 2".into(),
                "ISO 27001:2022 A.5.1".into(),
                "ESRS G1-1".into(),
            ],
            attestation_required: true,
            attestations: vec![PolicyAttestation {
                person: PathRef("people/team/member".into()),
                attested_on: IsoDate("2026-01-05".into()),
                evidence_ref: Some(PathRef(
                    "legal/policies/attestations/member-2026-coc".into(),
                )),
            }],
            confidentiality: Confidentiality::Internal,
        }
    }

    #[test]
    fn is_in_force_true_when_published() {
        let p = sample_policy();
        assert!(p.is_in_force());
    }

    #[test]
    fn attestation_completion_50_pct_when_half_signed() {
        let p = sample_policy();
        let pop = vec![
            PathRef("people/team/member".into()),
            PathRef("people/team/employee".into()),
        ];
        let r = p.attestation_completion(&pop);
        assert!((r - 0.5).abs() < 1e-9);
    }

    #[test]
    fn attestation_completion_full_when_empty_population() {
        let p = sample_policy();
        let r = p.attestation_completion(&[]);
        assert!((r - 1.0).abs() < 1e-9);
    }
}
