use serde::{Deserialize, Serialize};

/// Compliance framework identifier.
/// Each framework defines its own control checklist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ComplianceFramework {
    Soc2,
    Gdpr,
}

/// Result of evaluating a compliance control against the current corpospec.
///
/// Named `ComplianceCheckStatus` (not `ControlStatus`) to disambiguate from
/// the canonical `corpospec_types::legal::ControlStatus` — that one is the
/// declared implementation state in `legal/` data (planned, implemented,
/// partial, not-applicable), whereas this one is the dynamic outcome of
/// `ComplianceChecker::check()` (present, missing, partial). Both types
/// `#[derive(ts_rs::TS)]`; giving them distinct Rust names gives ts-rs
/// distinct `.ts` output filenames and prevents the silent last-write-wins
/// collision between generated files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ComplianceCheckStatus {
    Present,
    Missing,
    Partial,
}

/// A single compliance control with its assessment status.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ComplianceControl {
    pub id: String,
    pub name: String,
    pub description: String,
    pub status: ComplianceCheckStatus,
    pub required_for: String,
    pub expected_path: String,
}

/// Result of a framework-specific compliance check.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ComplianceCheckResult {
    pub framework: ComplianceFramework,
    pub controls: Vec<ComplianceControl>,
    pub controls_present: usize,
    pub controls_total: usize,
    pub readiness_score: String,
    pub next_steps: Vec<String>,
}

/// Static compliance checklist definitions.
pub struct ComplianceChecker;

impl ComplianceChecker {
    /// Get the expected controls for a framework.
    /// Each control maps to a CorpoSpec file path where the control should be defined.
    pub fn expected_controls(framework: &ComplianceFramework) -> Vec<ControlDefinition> {
        match framework {
            ComplianceFramework::Soc2 => soc2_controls(),
            ComplianceFramework::Gdpr => gdpr_controls(),
        }
    }

    /// Check controls against a set of existing file paths.
    pub fn check(
        framework: &ComplianceFramework,
        existing_paths: &[String],
    ) -> ComplianceCheckResult {
        let definitions = Self::expected_controls(framework);
        let mut controls = Vec::with_capacity(definitions.len());
        let mut next_steps = Vec::new();

        for def in &definitions {
            let status = if path_exists(existing_paths, &def.expected_path) {
                ComplianceCheckStatus::Present
            } else if has_partial_match(existing_paths, &def.partial_match_prefix) {
                ComplianceCheckStatus::Partial
            } else {
                ComplianceCheckStatus::Missing
            };

            if status == ComplianceCheckStatus::Missing {
                next_steps.push(format!("Create {} ({})", def.name, def.required_for));
            }

            controls.push(ComplianceControl {
                id: def.id.clone(),
                name: def.name.clone(),
                description: def.description.clone(),
                status,
                required_for: def.required_for.clone(),
                expected_path: def.expected_path.clone(),
            });
        }

        let controls_present = controls
            .iter()
            .filter(|c| c.status == ComplianceCheckStatus::Present)
            .count();
        let controls_total = controls.len();

        ComplianceCheckResult {
            framework: framework.clone(),
            controls,
            controls_present,
            controls_total,
            readiness_score: format!("{}/{}", controls_present, controls_total),
            next_steps,
        }
    }
}

/// Internal definition of a compliance control before assessment.
#[derive(Debug, Clone)]
pub struct ControlDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub required_for: String,
    pub expected_path: String,
    pub partial_match_prefix: String,
}

fn path_exists(existing: &[String], path: &str) -> bool {
    existing.iter().any(|p| p == path)
}

fn has_partial_match(existing: &[String], prefix: &str) -> bool {
    if prefix.is_empty() {
        return false;
    }
    existing.iter().any(|p| p.starts_with(prefix))
}

fn soc2_controls() -> Vec<ControlDefinition> {
    vec![
        ControlDefinition {
            id: "SOC2-CC1.1".to_string(),
            name: "governance_policy".to_string(),
            description: "Control environment: governance policies and organizational structure"
                .to_string(),
            required_for: "SOC2 CC1 (Control Environment)".to_string(),
            expected_path: "product/security/governance-policy.yaml".to_string(),
            partial_match_prefix: "governance/".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC2.1".to_string(),
            name: "security_awareness".to_string(),
            description: "Security awareness training and communication program".to_string(),
            required_for: "SOC2 CC2 (Communication & Information)".to_string(),
            expected_path: "product/security/security-awareness.yaml".to_string(),
            partial_match_prefix: "product/security/".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC3.1".to_string(),
            name: "risk_assessment".to_string(),
            description: "Risk assessment process and risk register".to_string(),
            required_for: "SOC2 CC3 (Risk Assessment)".to_string(),
            expected_path: "product/security/risk-assessment.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC5.1".to_string(),
            name: "control_activities".to_string(),
            description: "Policy enforcement and control activities".to_string(),
            required_for: "SOC2 CC5 (Control Activities)".to_string(),
            expected_path: "product/security/control-activities.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC6.1".to_string(),
            name: "access_control_policy".to_string(),
            description: "Logical access controls: authentication, authorization, MFA".to_string(),
            required_for: "SOC2 CC6 (Logical & Physical Access)".to_string(),
            expected_path: "product/security/access-control.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC6.2".to_string(),
            name: "encryption_policy".to_string(),
            description: "Encryption at rest and in transit".to_string(),
            required_for: "SOC2 CC6 (Logical & Physical Access)".to_string(),
            expected_path: "product/security/encryption.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC7.1".to_string(),
            name: "incident_response_plan".to_string(),
            description: "Security incident detection, response, and recovery procedures"
                .to_string(),
            required_for: "SOC2 CC7 (System Operations)".to_string(),
            expected_path: "product/security/incident-response.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC8.1".to_string(),
            name: "change_management".to_string(),
            description: "Change control process for infrastructure and code".to_string(),
            required_for: "SOC2 CC8 (Change Management)".to_string(),
            expected_path: "product/security/change-management.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-CC9.1".to_string(),
            name: "vendor_risk_management".to_string(),
            description: "Third-party vendor risk assessment and monitoring".to_string(),
            required_for: "SOC2 CC9 (Risk Mitigation)".to_string(),
            expected_path: "product/security/vendor-risk.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-A1.1".to_string(),
            name: "business_continuity".to_string(),
            description: "Business continuity and disaster recovery plan".to_string(),
            required_for: "SOC2 A1 (Availability)".to_string(),
            expected_path: "product/security/business-continuity.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-PI1.1".to_string(),
            name: "data_validation".to_string(),
            description: "Data input validation and processing integrity controls".to_string(),
            required_for: "SOC2 PI1 (Processing Integrity)".to_string(),
            expected_path: "product/security/data-validation.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "SOC2-C1.1".to_string(),
            name: "data_classification".to_string(),
            description: "Data classification and confidentiality labeling".to_string(),
            required_for: "SOC2 C1 (Confidentiality)".to_string(),
            expected_path: "product/security/data-classification.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
    ]
}

fn gdpr_controls() -> Vec<ControlDefinition> {
    vec![
        ControlDefinition {
            id: "GDPR-ART6".to_string(),
            name: "lawful_basis".to_string(),
            description: "Documented lawful basis for each processing activity".to_string(),
            required_for: "GDPR Article 6 (Lawfulness of processing)".to_string(),
            expected_path: "legal/privacy/lawful-basis.yaml".to_string(),
            partial_match_prefix: "legal/privacy/".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART13".to_string(),
            name: "privacy_notice".to_string(),
            description: "Privacy notice provided to data subjects at collection".to_string(),
            required_for: "GDPR Articles 13-14 (Information to data subjects)".to_string(),
            expected_path: "legal/privacy/privacy-notice.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART15".to_string(),
            name: "data_subject_rights".to_string(),
            description: "Procedures for data subject rights (access, rectification, erasure, portability)".to_string(),
            required_for: "GDPR Articles 15-22 (Data subject rights)".to_string(),
            expected_path: "legal/privacy/data-subject-rights.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART25".to_string(),
            name: "privacy_by_design".to_string(),
            description: "Data protection by design and by default".to_string(),
            required_for: "GDPR Article 25 (Data protection by design)".to_string(),
            expected_path: "product/security/privacy-by-design.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART28".to_string(),
            name: "processor_agreements".to_string(),
            description: "Data processing agreements with all processors".to_string(),
            required_for: "GDPR Article 28 (Processor)".to_string(),
            expected_path: "legal/privacy/processor-agreements.yaml".to_string(),
            partial_match_prefix: "legal/contracts/".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART30".to_string(),
            name: "processing_records".to_string(),
            description: "Records of processing activities (ROPA)".to_string(),
            required_for: "GDPR Article 30 (Records of processing)".to_string(),
            expected_path: "legal/privacy/processing-records.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART32".to_string(),
            name: "security_measures".to_string(),
            description: "Technical and organizational security measures".to_string(),
            required_for: "GDPR Article 32 (Security of processing)".to_string(),
            expected_path: "product/security/security-measures.yaml".to_string(),
            partial_match_prefix: "product/security/".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART33".to_string(),
            name: "breach_notification".to_string(),
            description: "Data breach notification procedures (72-hour authority, without undue delay to subjects)".to_string(),
            required_for: "GDPR Articles 33-34 (Breach notification)".to_string(),
            expected_path: "product/security/breach-notification.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART35".to_string(),
            name: "dpia".to_string(),
            description: "Data Protection Impact Assessment process".to_string(),
            required_for: "GDPR Article 35 (DPIA)".to_string(),
            expected_path: "legal/privacy/dpia.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
        ControlDefinition {
            id: "GDPR-ART37".to_string(),
            name: "dpo".to_string(),
            description: "Data Protection Officer designation (if required)".to_string(),
            required_for: "GDPR Articles 37-39 (DPO)".to_string(),
            expected_path: "people/roles/dpo.yaml".to_string(),
            partial_match_prefix: "".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soc2_has_12_controls() {
        let controls = ComplianceChecker::expected_controls(&ComplianceFramework::Soc2);
        assert_eq!(controls.len(), 12);
    }

    #[test]
    fn gdpr_has_10_controls() {
        let controls = ComplianceChecker::expected_controls(&ComplianceFramework::Gdpr);
        assert_eq!(controls.len(), 10);
    }

    #[test]
    fn all_missing_when_no_files() {
        let result = ComplianceChecker::check(&ComplianceFramework::Soc2, &[]);
        assert_eq!(result.controls_present, 0);
        assert_eq!(result.controls_total, 12);
        assert_eq!(result.readiness_score, "0/12");
        assert_eq!(result.next_steps.len(), 12);
    }

    #[test]
    fn present_when_exact_path_matches() {
        let existing = vec![
            "product/security/access-control.yaml".to_string(),
            "product/security/incident-response.yaml".to_string(),
        ];
        let result = ComplianceChecker::check(&ComplianceFramework::Soc2, &existing);
        assert_eq!(result.controls_present, 2);
        assert_eq!(result.readiness_score, "2/12");
    }

    #[test]
    fn partial_when_prefix_matches() {
        let existing = vec!["governance/decisions/0001-test.md".to_string()];
        let result = ComplianceChecker::check(&ComplianceFramework::Soc2, &existing);
        let governance_control = result
            .controls
            .iter()
            .find(|c| c.id == "SOC2-CC1.1")
            .unwrap();
        assert_eq!(governance_control.status, ComplianceCheckStatus::Partial);
    }

    #[test]
    fn next_steps_only_for_missing() {
        let existing = vec![
            "product/security/access-control.yaml".to_string(),
            "product/security/incident-response.yaml".to_string(),
        ];
        let result = ComplianceChecker::check(&ComplianceFramework::Soc2, &existing);
        // 2 present, 1 partial (CC2.1 matches product/security/ prefix), 9 missing
        assert_eq!(result.next_steps.len(), 9);
    }

    #[test]
    fn gdpr_all_missing_produces_next_steps() {
        let result = ComplianceChecker::check(&ComplianceFramework::Gdpr, &[]);
        assert_eq!(result.controls_present, 0);
        assert_eq!(result.controls_total, 10);
        assert_eq!(result.next_steps.len(), 10);
    }

    #[test]
    fn gdpr_partial_match_for_processor_agreements() {
        let existing = vec!["legal/contracts/vendor-a.yaml".to_string()];
        let result = ComplianceChecker::check(&ComplianceFramework::Gdpr, &existing);
        let processor = result
            .controls
            .iter()
            .find(|c| c.id == "GDPR-ART28")
            .unwrap();
        assert_eq!(processor.status, ComplianceCheckStatus::Partial);
    }

    #[test]
    fn frameworks_produce_different_controls() {
        let soc2 = ComplianceChecker::check(&ComplianceFramework::Soc2, &[]);
        let gdpr = ComplianceChecker::check(&ComplianceFramework::Gdpr, &[]);
        assert_ne!(soc2.controls.len(), gdpr.controls.len());
        assert!(soc2.controls[0].id.starts_with("SOC2"));
        assert!(gdpr.controls[0].id.starts_with("GDPR"));
    }

    #[test]
    fn readiness_score_format() {
        let existing = vec![
            "product/security/access-control.yaml".to_string(),
            "product/security/incident-response.yaml".to_string(),
            "product/security/encryption.yaml".to_string(),
        ];
        let result = ComplianceChecker::check(&ComplianceFramework::Soc2, &existing);
        assert_eq!(result.readiness_score, "3/12");
    }

    #[test]
    fn control_ids_are_unique() {
        let soc2 = ComplianceChecker::expected_controls(&ComplianceFramework::Soc2);
        let mut ids: Vec<&str> = soc2.iter().map(|c| c.id.as_str()).collect();
        let len_before = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), len_before);

        let gdpr = ComplianceChecker::expected_controls(&ComplianceFramework::Gdpr);
        let mut ids: Vec<&str> = gdpr.iter().map(|c| c.id.as_str()).collect();
        let len_before = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), len_before);
    }
}
