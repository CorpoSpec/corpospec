//! Penetration test engagement
//!
//! Captures each pentest engagement: scope, methodology, finding
//! catalogue with severity, retest results, attestation. ISO 27001:2022
//! A.5.34 (information security testing) + A.8.29 (security testing
//! during development) + SOC 2 CC4.1 (monitoring controls) + PCI DSS
//! v4.0 §11.4.1 (annual external pentest) + NIS2 Art. 21(2)(g) (security
//! testing of in-scope systems).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Pentest type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PentestKind {
    /// External / internet-facing services.
    External,
    /// Internal network / lateral movement.
    Internal,
    /// Web application.
    WebApplication,
    /// Mobile application.
    MobileApplication,
    /// API surface.
    Api,
    /// Cloud configuration.
    Cloud,
    /// Wireless / RF.
    Wireless,
    /// Physical / facility.
    Physical,
    /// Social engineering / phishing.
    SocialEngineering,
    /// Red-team / adversarial campaign.
    RedTeam,
    /// Purple-team (collaboration).
    PurpleTeam,
}

/// Methodology framework.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PentestMethodology {
    /// OWASP Web Security Testing Guide (WSTG).
    OwaspWstg,
    /// OWASP Application Security Verification Standard.
    OwaspAsvs,
    /// OWASP Mobile Security Testing Guide.
    OwaspMstg,
    /// OWASP API Security Top 10.
    OwaspApiSecurity,
    /// Penetration Testing Execution Standard (PTES).
    Ptes,
    /// NIST SP 800-115.
    NistSp800115,
    /// OSSTMM (Open Source Security Testing Methodology Manual).
    Osstmm,
    /// MITRE ATT&CK-aligned red-team campaign.
    MitreAttack,
    Other,
}

/// Knowledge model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PentestKnowledgeModel {
    /// No prior knowledge (external attacker simulation).
    BlackBox,
    /// Partial knowledge (typical user account).
    GreyBox,
    /// Full source / architecture access.
    WhiteBox,
}

/// Finding severity (CVSS-aligned).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PentestFindingSeverity {
    Informational,
    Low,
    Medium,
    High,
    Critical,
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PentestFinding {
    pub id: String,
    pub title: String,
    pub severity: PentestFindingSeverity,
    pub cvss_score: f64,
    /// CWE classifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwe_id: Option<String>,
    pub description: String,
    /// Exploitation narrative.
    pub exploitation: String,
    pub impact: String,
    pub recommendation: String,
    /// Whether fixed at retest.
    pub fixed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_on: Option<IsoDate>,
    /// PathRef to a tracking ticket / vulnerability record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vulnerability"])))]
    pub tracker_ref: Option<PathRef>,
}

/// Engagement lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PentestStatus {
    Scoping,
    InProgress,
    Reporting,
    AwaitingRetest,
    Closed,
}

/// Pentest engagement record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PenetrationTest {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: PentestKind,
    pub methodology: PentestMethodology,
    pub knowledge_model: PentestKnowledgeModel,
    pub scope: String,
    /// PathRefs to systems within scope.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub in_scope_systems: Vec<PathRef>,
    /// Vendor / firm conducting the test.
    pub vendor: String,
    /// Engagement start date.
    pub started_on: IsoDate,
    pub ended_on: IsoDate,
    pub findings: Vec<PentestFinding>,
    pub status: PentestStatus,
    /// PathRef to the final report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub report_ref: Option<PathRef>,
    /// PathRef to the attestation letter (for SOC 2 / PCI auditors).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub attestation_ref: Option<PathRef>,
    pub retest_due_date: IsoDate,
    pub confidentiality: Confidentiality,
}

impl PenetrationTest {
    /// Maximum severity across open findings.
    pub fn max_open_severity(&self) -> Option<PentestFindingSeverity> {
        self.findings
            .iter()
            .filter(|f| !f.fixed)
            .map(|f| f.severity)
            .max()
    }

    /// Whether all critical + high findings are remediated.
    pub fn critical_and_high_remediated(&self) -> bool {
        self.findings
            .iter()
            .filter(|f| {
                matches!(
                    f.severity,
                    PentestFindingSeverity::Critical | PentestFindingSeverity::High
                )
            })
            .all(|f| f.fixed)
    }

    /// Count by severity.
    pub fn count_by_severity(&self, severity: PentestFindingSeverity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pentest() -> PenetrationTest {
        PenetrationTest {
            id: PathRef("security/pentests/2026-q2-web".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: PentestKind::WebApplication,
            methodology: PentestMethodology::OwaspWstg,
            knowledge_model: PentestKnowledgeModel::GreyBox,
            scope: "Portal (https://app.example.org) + test API".into(),
            in_scope_systems: vec![
                PathRef("product/portal".into()),
                PathRef("product/demo-service/api".into()),
            ],
            vendor: "Cure53".into(),
            started_on: IsoDate("2026-05-01".into()),
            ended_on: IsoDate("2026-05-15".into()),
            findings: vec![
                PentestFinding {
                    id: "CRE-26-001".into(),
                    title: "Missing Content-Security-Policy on /docs".into(),
                    severity: PentestFindingSeverity::Medium,
                    cvss_score: 5.4,
                    cwe_id: Some("CWE-693".into()),
                    description: "CSP not set on documentation endpoint".into(),
                    exploitation: "Stored XSS payloads not blocked".into(),
                    impact: "Limited — docs has no PII".into(),
                    recommendation: "Add strict CSP via middleware".into(),
                    fixed: true,
                    fixed_on: Some(IsoDate("2026-05-22".into())),
                    tracker_ref: None,
                },
                PentestFinding {
                    id: "CRE-26-002".into(),
                    title: "Verbose error messages leak Rust stack".into(),
                    severity: PentestFindingSeverity::Low,
                    cvss_score: 3.1,
                    cwe_id: Some("CWE-209".into()),
                    description: "500 responses contain panic backtrace".into(),
                    exploitation: "Targeted enumeration of crash patterns".into(),
                    impact: "Information disclosure".into(),
                    recommendation: "Sanitise prod error responses".into(),
                    fixed: false,
                    fixed_on: None,
                    tracker_ref: Some(PathRef("security/cves/internal-2026-001".into())),
                },
            ],
            status: PentestStatus::AwaitingRetest,
            report_ref: Some(PathRef("security/pentests/2026-q2-web-report.pdf".into())),
            attestation_ref: Some(PathRef(
                "security/pentests/2026-q2-web-attestation.pdf".into(),
            )),
            retest_due_date: IsoDate("2026-08-01".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn severity_orderable() {
        assert!(PentestFindingSeverity::Critical > PentestFindingSeverity::Medium);
    }

    #[test]
    fn max_open_severity_returns_largest_unfixed() {
        let p = sample_pentest();
        assert_eq!(p.max_open_severity(), Some(PentestFindingSeverity::Low));
    }

    #[test]
    fn critical_and_high_remediated_true_when_none_exist() {
        let p = sample_pentest();
        assert!(p.critical_and_high_remediated());
    }

    #[test]
    fn critical_and_high_unremediated_when_high_open() {
        let mut p = sample_pentest();
        p.findings.push(PentestFinding {
            id: "CRE-26-003".into(),
            title: "SQL injection".into(),
            severity: PentestFindingSeverity::High,
            cvss_score: 8.6,
            cwe_id: Some("CWE-89".into()),
            description: "Parameterised query bypassed".into(),
            exploitation: "Data extraction".into(),
            impact: "PII leak".into(),
            recommendation: "Use prepared statements only".into(),
            fixed: false,
            fixed_on: None,
            tracker_ref: None,
        });
        assert!(!p.critical_and_high_remediated());
    }

    #[test]
    fn count_by_severity() {
        let p = sample_pentest();
        assert_eq!(p.count_by_severity(PentestFindingSeverity::Medium), 1);
        assert_eq!(p.count_by_severity(PentestFindingSeverity::Critical), 0);
    }
}
