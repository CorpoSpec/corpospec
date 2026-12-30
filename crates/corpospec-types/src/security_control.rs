//! Security control catalogue
//!
//! One control = one implemented capability mapped to *many*
//! framework clauses. ISO/IEC 27001:2022 Annex A (93 controls);
//! SOC 2 TSC 2017 (CC1–CC9 + A1 + C1 + PI1 + P1–P8); NIST CSF 2.0
//! (Govern, Identify, Protect, Detect, Respond, Recover); NIST SP
//! 800-53 Rev. 5; PCI DSS v4.0; HIPAA Security Rule; CIS Controls
//! v8; COBIT 2019. This pillar produces the "single source of
//! truth" the audit_evidence pillar references.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Implementation status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ImplementationStatus {
    /// Not in scope for this entity.
    NotApplicable,
    /// Recognised but not yet started.
    NotImplemented,
    /// In-flight (partial coverage).
    PartiallyImplemented,
    /// In place + operating.
    Implemented,
    /// Implemented + continuous-monitoring evidence.
    ImplementedMonitored,
}

/// Maturity (CMMI-style 1–5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ControlMaturity {
    /// Initial / ad-hoc.
    Initial,
    /// Managed / repeatable.
    Managed,
    /// Defined / documented.
    Defined,
    /// Quantitatively managed.
    QuantitativelyManaged,
    /// Optimising / continuously improved.
    Optimising,
}

/// Control category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ControlCategory {
    Organizational,
    People,
    Physical,
    Technological,
    /// Process / procedural.
    Process,
}

/// Control type (preventive / detective / corrective).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SecurityControlType {
    Preventive,
    Detective,
    Corrective,
    /// Compensating (substitute).
    Compensating,
    Deterrent,
    Recovery,
}

/// External framework mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ControlFrameworkMapping {
    /// Framework name (e.g. "ISO 27001:2022 Annex A", "SOC 2 TSC
    /// 2017", "NIST CSF 2.0", "NIST SP 800-53 Rev.5", "PCI DSS v4.0",
    /// "HIPAA Security Rule", "CIS v8", "COBIT 2019").
    pub framework: String,
    /// Clause / control identifier (e.g. "A.5.18", "CC6.2", "PR.AC-1",
    /// "AC-3", "8.3.1", "164.312(a)(1)", "5.1").
    pub clause: String,
}

/// Security control record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SecurityControlRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Short identifier (e.g. "AC-1", "IR-1") for internal reference.
    pub short_id: String,
    pub name: String,
    pub description: String,
    pub category: ControlCategory,
    pub control_type: SecurityControlType,
    pub status: ImplementationStatus,
    pub maturity: ControlMaturity,
    pub framework_mappings: Vec<ControlFrameworkMapping>,
    /// PathRefs into SOPs / runbooks that operationalise this control.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sop", "runbook"])))]
    pub procedure_refs: Vec<PathRef>,
    /// PathRef into the owning team / role.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    /// Test cadence ISO 8601 duration (e.g. "P3M" — quarterly).
    pub test_cadence: String,
    pub last_tested: IsoDate,
    pub next_test_due: IsoDate,
    /// PathRefs to evidence collected for this control.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["audit-evidence"])))]
    pub evidence_refs: Vec<PathRef>,
    /// Risk treated (PathRef to a risk register entry, if used).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["risk-register"])))]
    pub risk_refs: Vec<PathRef>,
}

impl SecurityControlRecord {
    /// Whether the control is operationally in force.
    pub fn is_operational(&self) -> bool {
        matches!(
            self.status,
            ImplementationStatus::Implemented | ImplementationStatus::ImplementedMonitored
        )
    }

    /// Whether the next test is overdue against the given `today`.
    pub fn test_overdue(&self, today: &IsoDate) -> bool {
        today.0.as_str() > self.next_test_due.0.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_control() -> SecurityControlRecord {
        SecurityControlRecord {
            id: PathRef("security/controls/access-management".into()),
            entity: PathRef("entity/sample-entity".into()),
            short_id: "AC-1".into(),
            name: "Identity and access management".into(),
            description: "Centralised SSO + MFA, RBAC enforced at API + DB layer.".into(),
            category: ControlCategory::Technological,
            control_type: SecurityControlType::Preventive,
            status: ImplementationStatus::ImplementedMonitored,
            maturity: ControlMaturity::Defined,
            framework_mappings: vec![
                ControlFrameworkMapping {
                    framework: "ISO 27001:2022 Annex A".into(),
                    clause: "A.5.18".into(),
                },
                ControlFrameworkMapping {
                    framework: "ISO 27001:2022 Annex A".into(),
                    clause: "A.8.2".into(),
                },
                ControlFrameworkMapping {
                    framework: "SOC 2 TSC 2017".into(),
                    clause: "CC6.1".into(),
                },
                ControlFrameworkMapping {
                    framework: "NIST CSF 2.0".into(),
                    clause: "PR.AC-1".into(),
                },
                ControlFrameworkMapping {
                    framework: "NIST SP 800-53 Rev.5".into(),
                    clause: "AC-2".into(),
                },
            ],
            procedure_refs: vec![PathRef("operations/sops/review-supplier".into())],
            owner: PathRef("people/team/security".into()),
            test_cadence: "P3M".into(),
            last_tested: IsoDate("2026-04-15".into()),
            next_test_due: IsoDate("2026-07-15".into()),
            evidence_refs: vec![],
            risk_refs: vec![],
        }
    }

    #[test]
    fn maturity_orderable() {
        assert!(ControlMaturity::Optimising > ControlMaturity::Defined);
    }

    #[test]
    fn is_operational_true() {
        let c = sample_control();
        assert!(c.is_operational());
    }

    #[test]
    fn test_overdue_false_before_due() {
        let c = sample_control();
        assert!(!c.test_overdue(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn test_overdue_true_after_due() {
        let c = sample_control();
        assert!(c.test_overdue(&IsoDate("2026-08-01".into())));
    }
}
