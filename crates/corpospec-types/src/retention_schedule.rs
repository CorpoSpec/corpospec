//! Data-retention schedule
//!
//! Catalogues every retention rule the entity is bound by: GDPR Art.
//! 5(1)(e) storage-limitation, DE HGB §257 (10y commercial records),
//! AO §147 (10y tax records), GoBD (audit-quality retention),
//! BetrAVG §11 (BAV records 30y), US FLSA §516.5 (3y wage records),
//! Sarbanes-Oxley §802 (7y audit records). Named schedules link to
//! `asset_inventory.rs` entries — the asset answers "what" while this
//! pillar answers "how long + how disposed."

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Regulatory regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RetentionRegime {
    /// GDPR Art. 5(1)(e) storage-limitation principle.
    Gdpr,
    /// DE HGB §257 commercial records.
    DeHgb,
    /// DE AO §147 tax records.
    DeAo,
    /// DE GoBD (audit-grade retention).
    DeGoBd,
    /// DE BUrlG (vacation records).
    DeBUrlG,
    /// DE BetrAVG (BAV — 30 years).
    DeBetrAvg,
    /// US FLSA (Fair Labor Standards Act).
    UsFlsa,
    /// US IRS §6001 (3y income-tax records, 4y employment).
    UsIrs,
    /// US Sarbanes-Oxley §802.
    UsSox,
    /// UK Companies Act §388.
    UkCompaniesAct,
    /// UK HMRC tax retention.
    UkHmrc,
    /// PCI DSS v4.0 retention.
    PciDss,
    /// HIPAA 6-year retention (45 CFR §164.530(j)).
    Hipaa,
    /// ISO 27001 A.5.34 (records retention).
    Iso27001,
    /// Internal / contractual policy.
    Internal,
    Other,
}

/// Trigger that starts the retention clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RetentionTrigger {
    /// From creation date.
    Creation,
    /// From end of fiscal year (typical for HGB §257).
    EndOfFiscalYear,
    /// From end of contract / relationship.
    EndOfRelationship,
    /// From last access / activity.
    LastActivity,
    /// From employee separation.
    EmployeeSeparation,
    /// From customer churn.
    CustomerChurn,
    /// From data-subject consent withdrawal.
    ConsentWithdrawal,
    /// From statutory event (audit close, legal hold release).
    StatutoryEvent,
}

/// Disposition action when retention expires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DispositionAction {
    /// Cryptographic erase / DEK rotation.
    CryptoErase,
    /// Physical destruction.
    PhysicalDestruction,
    /// Secure wipe.
    SecureWipe,
    /// Anonymise (statistical aggregation preserved).
    Anonymise,
    /// Pseudonymise (linkability removed).
    Pseudonymise,
    /// Archive to cold storage.
    ArchiveColdStorage,
    /// Transfer to data-subject / counterparty.
    TransferOut,
    /// No action — retain indefinitely (rare; must be justified).
    NoAction,
}

/// Schedule lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScheduleStatus {
    Draft,
    Approved,
    InRevision,
    Retired,
}

/// One retention-schedule entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RetentionSchedule {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub status: ScheduleStatus,
    pub name: String,
    /// Data category narrative.
    pub data_category: String,
    /// Statutory citation.
    pub regime: RetentionRegime,
    pub citation: String,
    /// PathRefs to asset_inventory entries this schedule covers.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub covers_assets: Vec<PathRef>,
    /// PathRefs to ROPA entries that cite this schedule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-processing-record"])))]
    pub ropa_refs: Vec<PathRef>,
    pub trigger: RetentionTrigger,
    /// Retention period in months.
    pub retention_months: i32,
    /// Disposition action on expiry.
    pub disposition: DispositionAction,
    /// Whether the schedule supports legal-hold suspension.
    pub supports_legal_hold: bool,
    /// Justification narrative (especially when retention exceeds
    /// statutory floor).
    pub justification: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub effective_from: IsoDate,
    pub next_review_due: IsoDate,
}

impl RetentionSchedule {
    /// Whether the period exceeds a given floor in months.
    pub fn exceeds_floor(&self, floor_months: i32) -> bool {
        self.retention_months > floor_months
    }

    /// Whether the disposition is "destructive" (vs archive).
    pub fn destructive_disposition(&self) -> bool {
        matches!(
            self.disposition,
            DispositionAction::CryptoErase
                | DispositionAction::PhysicalDestruction
                | DispositionAction::SecureWipe
                | DispositionAction::Anonymise
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_schedule() -> RetentionSchedule {
        RetentionSchedule {
            id: PathRef("legal/retention/de-hgb-257-commercial".into()),
            entity: PathRef("entity/sample-entity".into()),
            status: ScheduleStatus::Approved,
            name: "DE HGB § 257 — Commercial records (10y)".into(),
            data_category: "Commercial books + records (Geschäftsbücher, Inventare, Bilanzen, Eröffnungsbilanzen, Jahresabschlüsse, Lageberichte, Konzernabschlüsse, Konzernlageberichte sowie zu ihrem Verständnis erforderliche Arbeitsanweisungen)".into(),
            regime: RetentionRegime::DeHgb,
            citation: "HGB § 257 Abs. 1 Nr. 1; § 257 Abs. 4 (10y)".into(),
            covers_assets: vec![PathRef("security/assets/financial-system".into())],
            ropa_refs: vec![],
            trigger: RetentionTrigger::EndOfFiscalYear,
            retention_months: 120,
            disposition: DispositionAction::CryptoErase,
            supports_legal_hold: true,
            justification: "Statutory minimum 10y per HGB §257; aligned with AO §147.".into(),
            owner: PathRef("people/team/cfo".into()),
            effective_from: IsoDate("2026-01-01".into()),
            next_review_due: IsoDate("2027-01-01".into()),
        }
    }

    #[test]
    fn exceeds_floor_true() {
        let s = sample_schedule();
        // 120 > 36 → true.
        assert!(s.exceeds_floor(36));
    }

    #[test]
    fn destructive_disposition_true() {
        let s = sample_schedule();
        assert!(s.destructive_disposition());
    }

    #[test]
    fn non_destructive_when_archived() {
        let mut s = sample_schedule();
        s.disposition = DispositionAction::ArchiveColdStorage;
        assert!(!s.destructive_disposition());
    }
}
