//! Leave policy + leave ledger
//!
//! DE BUrlG (24 Werktage minimum vacation), MuSchG (maternity protection),
//! BEEG (parental leave), PflegeZG (care leave); US FMLA; UK Working Time
//! Regulations. LeavePolicy is the entity-wide rule; LeaveLedger is the
//! per-person balance + entry log.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Statutory leave type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaveType {
    Vacation,
    Sick,
    Parental,
    Sabbatical,
    Bereavement,
    Jury,
    /// PflegeZG care leave (DE).
    Care,
    Military,
    Study,
    Religious,
    Personal,
}

/// Accrual unit cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccrualUnit {
    Monthly,
    Quarterly,
    Annual,
    /// Granted at hire date (full year up front).
    UponHire,
}

/// Accrual rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AccrualRule {
    pub days_per_year: i32,
    pub accrual_unit: AccrualUnit,
    pub carryover_days: i32,
    /// Months after year-end after which carry-over expires (DE BUrlG
    /// §7 Abs. 3 typical: 3 months).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_months: Option<i32>,
}

/// Leave-policy record (per-entity, per-leave-type).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LeavePolicy {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub jurisdiction: IsoCountry,
    pub leave_type: LeaveType,
    pub accrual_rule: AccrualRule,
    /// Percentage of normal pay during leave (e.g. 100 for vacation in
    /// most jurisdictions; 0 for some unpaid leave).
    pub paid_pct: f64,
    /// Statutory basis (e.g. `"BUrlG § 3"`, `"FMLA"`, `"PflegeZG §3"`).
    pub statutory_basis: String,
    pub approval_required: bool,
}

/// Leave-request lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaveStatus {
    Requested,
    Approved,
    Rejected,
    Taken,
    Cancelled,
}

/// One entry in a person's leave ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LeaveEntry {
    /// Start date of the leave window.
    pub date: IsoDate,
    pub leave_type: LeaveType,
    pub days: f64,
    pub status: LeaveStatus,
    /// PathRef into supporting document (medical certificate,
    /// parental-leave registration, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

/// Per-person leave ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LeaveLedger {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["leave", "leave-policy"])))]
    pub policy: PathRef,
    pub balance_days: f64,
    pub entries: Vec<LeaveEntry>,
}

impl LeaveLedger {
    /// Days taken so far in the ledger (entries with status: Taken).
    pub fn days_taken(&self) -> f64 {
        self.entries
            .iter()
            .filter(|e| e.status == LeaveStatus::Taken)
            .map(|e| e.days)
            .sum()
    }

    /// Days requested but not yet taken / rejected (Requested + Approved).
    pub fn days_pending(&self) -> f64 {
        self.entries
            .iter()
            .filter(|e| matches!(e.status, LeaveStatus::Requested | LeaveStatus::Approved))
            .map(|e| e.days)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledger_roundtrip_and_aggregates() {
        let l = LeaveLedger {
            id: PathRef("people/leave/ledger/member-2026".into()),
            person: PathRef("people/team/member".into()),
            policy: PathRef("people/leave/policy/de-vacation".into()),
            balance_days: 22.5,
            entries: vec![
                LeaveEntry {
                    date: IsoDate("2026-07-15".into()),
                    leave_type: LeaveType::Vacation,
                    days: 5.0,
                    status: LeaveStatus::Taken,
                    document: None,
                },
                LeaveEntry {
                    date: IsoDate("2026-12-20".into()),
                    leave_type: LeaveType::Vacation,
                    days: 5.0,
                    status: LeaveStatus::Approved,
                    document: None,
                },
                LeaveEntry {
                    date: IsoDate("2026-10-01".into()),
                    leave_type: LeaveType::Vacation,
                    days: 3.0,
                    status: LeaveStatus::Requested,
                    document: None,
                },
            ],
        };
        assert_eq!(l.days_taken(), 5.0);
        assert_eq!(l.days_pending(), 8.0);
        let json = serde_json::to_string(&l).unwrap();
        let parsed: LeaveLedger = serde_json::from_str(&json).unwrap();
        assert_eq!(l, parsed);
    }
}
