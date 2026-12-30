//! Software release record
//!
//! Captures each immutable release artefact: version, channel,
//! changelog, attached SBOM, security review, breaking-change
//! disclosure. Aligned with SemVer 2.0.0 + Keep a Changelog 1.1.0.
//! SOX §404 + SOC 2 CC8.1 (change management) trace here. EU CRA Art. 11
//! (security-update obligation for digital products) draws from this
//! pillar.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Release channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReleaseChannel {
    /// Internal-only / pre-alpha.
    Internal,
    /// Public alpha.
    Alpha,
    /// Public beta.
    Beta,
    /// Stable production.
    Stable,
    /// Long-term support.
    Lts,
    /// Patched LTS-only / security-fix-only.
    SecurityOnly,
}

/// Change kind (Keep a Changelog 1.1.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Changed,
    Deprecated,
    Removed,
    Fixed,
    Security,
    /// Performance (extension to Keep a Changelog).
    Performance,
    /// Internal refactor (no user impact).
    Internal,
}

/// Security-review status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SecurityReviewStatus {
    NotRequired,
    Pending,
    Passed,
    PassedWithCaveats,
    Failed,
}

/// One changelog entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReleaseChangelogEntry {
    pub kind: ChangeKind,
    pub summary: String,
    /// PathRef to the PR / commit / BDR that introduced the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "artefact"])))]
    pub source_ref: Option<PathRef>,
    /// Whether breaking (for Removed / Changed).
    pub breaking: bool,
    /// Migration guidance (if breaking).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_note: Option<String>,
}

/// Release lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStatus {
    Planned,
    Cutting,
    Released,
    /// Rolled back / yanked.
    Yanked,
    /// Superseded by a later patch.
    Superseded,
}

/// Software release.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReleaseRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: PathRef,
    pub version: Semver,
    pub channel: ReleaseChannel,
    pub status: ReleaseStatus,
    pub released_at: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub release_manager: PathRef,
    pub changelog: Vec<ReleaseChangelogEntry>,
    /// PathRef to the immutable artefact (Docker tag, npm tarball,
    /// crate sha).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: PathRef,
    /// PathRef to the SBOM attached to this release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["software-bill-of-materials"])))]
    pub sbom_ref: Option<PathRef>,
    /// PathRefs to BDRs / decisions covered by this release.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_refs: Vec<PathRef>,
    pub security_review_status: SecurityReviewStatus,
    /// PathRef to the security-review artefact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub security_review_ref: Option<PathRef>,
    /// Whether deployment requires migration steps.
    pub migration_required: bool,
    /// PathRef to the migration runbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["runbook"])))]
    pub migration_runbook: Option<PathRef>,
    /// PathRef to the rollback runbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["runbook"])))]
    pub rollback_runbook: Option<PathRef>,
    /// PathRef to the git tag / commit.
    pub git_ref: String,
    /// Cryptographic signature (cosign / SLSA).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub signature_ref: Option<PathRef>,
}

impl ReleaseRecord {
    /// Whether the release contains any breaking change.
    pub fn has_breaking_changes(&self) -> bool {
        self.changelog.iter().any(|c| c.breaking)
    }

    /// Whether the release passed security review (or not required).
    pub fn security_review_clear(&self) -> bool {
        matches!(
            self.security_review_status,
            SecurityReviewStatus::Passed
                | SecurityReviewStatus::PassedWithCaveats
                | SecurityReviewStatus::NotRequired
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release() -> ReleaseRecord {
        ReleaseRecord {
            id: PathRef("product/releases/server-1.0.0".into()),
            product: PathRef("product/demo-service".into()),
            version: Semver("1.0.0".into()),
            channel: ReleaseChannel::Stable,
            status: ReleaseStatus::Released,
            released_at: IsoDate("2026-05-15".into()),
            release_manager: PathRef("people/team/member".into()),
            changelog: vec![
                ReleaseChangelogEntry {
                    kind: ChangeKind::Added,
                    summary: "Added audit reports".into(),
                    source_ref: Some(PathRef("governance/decisions/0001-sample".into())),
                    breaking: false,
                    migration_note: None,
                },
                ReleaseChangelogEntry {
                    kind: ChangeKind::Removed,
                    summary: "Retired the previous document format".into(),
                    source_ref: None,
                    breaking: true,
                    migration_note: Some("Convert old documents before upgrading".into()),
                },
            ],
            artefact_ref: PathRef("registry.example.org/demo/server:1.0.0@sha256:abc".into()),
            sbom_ref: Some(PathRef("security/sboms/demo-server-1.0.0".into())),
            bdr_refs: vec![PathRef("governance/decisions/0001-sample".into())],
            security_review_status: SecurityReviewStatus::PassedWithCaveats,
            security_review_ref: Some(PathRef("security/reviews/server-1.0.0.pdf".into())),
            migration_required: true,
            migration_runbook: Some(PathRef("operations/runbooks/document-migration".into())),
            rollback_runbook: Some(PathRef("operations/runbooks/server-rollback".into())),
            git_ref: "v1.0.0".into(),
            signature_ref: Some(PathRef("security/signing/cosign-key-2026".into())),
        }
    }

    #[test]
    fn detects_breaking_change() {
        let r = sample_release();
        assert!(r.has_breaking_changes());
    }

    #[test]
    fn security_review_clear_true() {
        let r = sample_release();
        assert!(r.security_review_clear());
    }

    #[test]
    fn security_review_clear_false_when_failed() {
        let mut r = sample_release();
        r.security_review_status = SecurityReviewStatus::Failed;
        assert!(!r.security_review_clear());
    }
}
