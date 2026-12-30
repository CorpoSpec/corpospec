//! Committee membership, responsibilities and decision authority.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Committee kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CommitteeKind {
    /// Audit (financial-reporting + internal controls).
    Audit,
    /// Compensation (officer pay, equity).
    Compensation,
    /// Nominating + corporate governance.
    NominatingGovernance,
    /// Risk + compliance.
    RiskAndCompliance,
    /// ESG / sustainability (CSRD compliance oversight).
    Esg,
    /// Technology / cybersecurity.
    Technology,
    /// Investment / strategy.
    Investment,
    /// People / culture.
    People,
    /// Independent special-purpose (M&A, conflict-of-interest).
    Special,
    /// Disclosure (10-Q / 10-K + 6-K controls).
    Disclosure,
}

/// Committee status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CommitteeStatus {
    /// Forming (yet to ratify charter).
    Forming,
    Active,
    Paused,
    /// Dissolved (folded back into board).
    Dissolved,
}

/// Member role in the committee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CommitteeRole {
    Chair,
    Member,
    Observer,
    Secretary,
    /// Non-voting advisor.
    Advisor,
}

/// One committee member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CommitteeMember {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    pub role: CommitteeRole,
    /// Whether the member is independent (per NYSE / DGCL § 141
    /// independence definitions).
    pub independent: bool,
    pub joined_on: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub departed_on: Option<IsoDate>,
}

/// Board / governance committee.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Committee {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: CommitteeKind,
    pub name: String,
    pub status: CommitteeStatus,
    /// PathRef to the committee charter.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub charter_ref: PathRef,
    /// Approved by which body.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "resolution", "board"])))]
    pub approved_by: PathRef,
    /// Date the charter was last ratified.
    pub charter_ratified_on: IsoDate,
    /// Next charter-review due date.
    pub charter_next_review: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub chair: PathRef,
    pub members: Vec<CommitteeMember>,
    /// Meeting cadence (ISO duration).
    pub meeting_cadence: String,
    /// Next planned meeting.
    pub next_meeting_date: IsoDate,
    /// Quorum required (number of voting members).
    pub quorum: i32,
    /// PathRefs to recent meeting records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["meeting-record"])))]
    pub recent_meetings: Vec<PathRef>,
    /// PathRefs to BDRs the committee has authority over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_refs: Vec<PathRef>,
    pub confidentiality: Confidentiality,
}

impl Committee {
    /// Whether the committee has the required independent-member
    /// composition (NYSE / SEC convention: audit + comp committees
    /// must be fully independent).
    pub fn is_fully_independent(&self) -> bool {
        self.members
            .iter()
            .filter(|m| !matches!(m.role, CommitteeRole::Advisor | CommitteeRole::Observer))
            .all(|m| m.independent)
    }

    /// Whether quorum can be reached by present voting members.
    pub fn quorum_met(&self, present: i32) -> bool {
        present >= self.quorum
    }

    /// Count of voting members.
    pub fn voting_member_count(&self) -> usize {
        self.members
            .iter()
            .filter(|m| matches!(m.role, CommitteeRole::Chair | CommitteeRole::Member))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_committee() -> Committee {
        Committee {
            id: PathRef("governance/committees/audit".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: CommitteeKind::Audit,
            name: "Audit Committee".into(),
            status: CommitteeStatus::Active,
            charter_ref: PathRef("governance/committees/charters/audit-2026".into()),
            approved_by: PathRef("governance/decisions/0001-sample".into()),
            charter_ratified_on: IsoDate("2026-04-01".into()),
            charter_next_review: IsoDate("2027-04-01".into()),
            chair: PathRef("people/team/board-member-a".into()),
            members: vec![
                CommitteeMember {
                    person: PathRef("people/team/board-member-a".into()),
                    role: CommitteeRole::Chair,
                    independent: true,
                    joined_on: IsoDate("2026-04-01".into()),
                    departed_on: None,
                },
                CommitteeMember {
                    person: PathRef("people/team/board-member-b".into()),
                    role: CommitteeRole::Member,
                    independent: true,
                    joined_on: IsoDate("2026-04-01".into()),
                    departed_on: None,
                },
            ],
            meeting_cadence: "P3M".into(),
            next_meeting_date: IsoDate("2026-07-15".into()),
            quorum: 2,
            recent_meetings: vec![PathRef("governance/meetings/2026-04-audit".into())],
            bdr_refs: vec![],
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn is_fully_independent_true() {
        let c = sample_committee();
        assert!(c.is_fully_independent());
    }

    #[test]
    fn is_fully_independent_false_when_member_not_independent() {
        let mut c = sample_committee();
        c.members[1].independent = false;
        assert!(!c.is_fully_independent());
    }

    #[test]
    fn quorum_met_at_threshold() {
        let c = sample_committee();
        assert!(c.quorum_met(2));
        assert!(!c.quorum_met(1));
    }

    #[test]
    fn voting_member_count_excludes_advisors() {
        let c = sample_committee();
        assert_eq!(c.voting_member_count(), 2);
    }
}
