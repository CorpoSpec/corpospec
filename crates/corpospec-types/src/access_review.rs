//! Periodic access review.
//!
//! ISO 27001:2022 A.5.18 (access control) + A.8.2 (privileged access)
//! require regular reviews of access rights to information and IT
//! services. SOC 2 CC6.2 mandates at minimum quarterly review of
//! user-access privileges to systems containing data covered by the
//! report. The cadence here is per-system: privileged accounts —
//! quarterly minimum; standard accounts — semi-annual minimum;
//! production-data accounts — quarterly with two-eye sign-off.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Access-review cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccessReviewCadence {
    Monthly,
    Quarterly,
    SemiAnnual,
    Annual,
}

/// Reviewer's decision on a given grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccessReviewDecision {
    Retain,
    Revoke,
    Downgrade,
    /// Held pending further info (and a follow-up grant review).
    Pending,
}

/// Review lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccessReviewStatus {
    Scheduled,
    Open,
    Closed,
    Overdue,
}

/// Decision on one access grant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GrantDecision {
    /// PathRef to the person holding the grant.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    /// Role / privilege label (e.g. "admin", "read-only", "billing").
    pub role: String,
    /// Reviewer's decision.
    pub decision: AccessReviewDecision,
    /// Free-form justification.
    pub justification: String,
    /// Effective date for any change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_at: Option<IsoDate>,
}

/// Periodic access-review record (per-system, per-period).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AccessReview {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the system being reviewed.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub system: PathRef,
    pub cadence: AccessReviewCadence,
    pub status: AccessReviewStatus,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub due_date: IsoDate,
    /// PathRef to the primary reviewer (system owner).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub reviewer: PathRef,
    /// PathRef to a secondary reviewer (two-eye / four-eye sign-off).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub second_reviewer: Option<PathRef>,
    /// Total grants reviewed.
    pub grants_reviewed: i32,
    /// Per-grant decisions.
    pub decisions: Vec<GrantDecision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<IsoDate>,
    /// PathRef to evidence (export of access list, signed log).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
    /// Control reference (e.g. "ISO 27001 A.5.18 + A.8.2; SOC 2 CC6.2").
    pub control_basis: String,
}

impl AccessReview {
    /// Count of grants revoked or downgraded as a fraction of total
    /// reviewed (signals access-creep severity).
    pub fn revocation_rate(&self) -> f64 {
        if self.grants_reviewed == 0 {
            return 0.0;
        }
        let changed = self
            .decisions
            .iter()
            .filter(|d| {
                matches!(
                    d.decision,
                    AccessReviewDecision::Revoke | AccessReviewDecision::Downgrade
                )
            })
            .count();
        changed as f64 / self.grants_reviewed as f64
    }

    /// Whether the review was completed on or before the due date.
    pub fn completed_on_time(&self) -> bool {
        match &self.completed_at {
            Some(c) => c.0.as_str() <= self.due_date.0.as_str(),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_review() -> AccessReview {
        AccessReview {
            id: PathRef("security/access_reviews/prod-db-2026-q2".into()),
            entity: PathRef("entity/sample-entity".into()),
            system: PathRef("infra/postgres/test".into()),
            cadence: AccessReviewCadence::Quarterly,
            status: AccessReviewStatus::Closed,
            period_start: IsoDate("2026-04-01".into()),
            period_end: IsoDate("2026-06-30".into()),
            due_date: IsoDate("2026-07-15".into()),
            reviewer: PathRef("people/team/cto".into()),
            second_reviewer: Some(PathRef("people/team/dpo".into())),
            grants_reviewed: 8,
            decisions: vec![
                GrantDecision {
                    person: PathRef("people/team/member".into()),
                    role: "admin".into(),
                    decision: AccessReviewDecision::Retain,
                    justification: "Active operator + on-call".into(),
                    effective_at: None,
                },
                GrantDecision {
                    person: PathRef("people/team/employee".into()),
                    role: "admin".into(),
                    decision: AccessReviewDecision::Revoke,
                    justification: "Left team in Q1; access not yet removed".into(),
                    effective_at: Some(IsoDate("2026-07-08".into())),
                },
                GrantDecision {
                    person: PathRef("people/team/reviewer".into()),
                    role: "admin".into(),
                    decision: AccessReviewDecision::Downgrade,
                    justification: "No longer needs write access; read-only sufficient".into(),
                    effective_at: Some(IsoDate("2026-07-08".into())),
                },
            ],
            completed_at: Some(IsoDate("2026-07-08".into())),
            evidence_ref: Some(PathRef(
                "security/access_reviews/prod-db-2026-q2-signed.pdf".into(),
            )),
            control_basis: "ISO 27001:2022 A.5.18 + A.8.2; SOC 2 CC6.2".into(),
        }
    }

    #[test]
    fn revocation_rate_2_of_8() {
        let r = sample_review();
        assert!((r.revocation_rate() - 0.25).abs() < 1e-9);
    }

    #[test]
    fn completed_on_time_true() {
        let r = sample_review();
        assert!(r.completed_on_time());
    }

    #[test]
    fn completed_on_time_false_when_overdue() {
        let mut r = sample_review();
        r.completed_at = Some(IsoDate("2026-08-01".into()));
        assert!(!r.completed_on_time());
    }
}
