//! Meeting record
//!
//! Board, shareholder, committee, and management-team meetings.
//! GmbH: §48 GmbHG (shareholder meetings — written form OK if all
//! agree). AG: §107 AktG (board meetings); §121 AktG (annual general
//! meeting). Delaware C-Corp: 8 Del. C. §141(f) (written consent in
//! lieu of meeting); §211 (annual meeting). SOC 2 CC1.4 / CC1.5
//! (governance oversight) maps to this record. Retention: 10y for
//! corporate-level minutes per HGB §257; permanent for foundational
//! resolutions.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Meeting kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MeetingKind {
    /// Shareholder / general assembly (Gesellschafterversammlung).
    Shareholder,
    /// Board of directors / Aufsichtsrat.
    Board,
    /// Audit committee.
    AuditCommittee,
    /// Compensation committee.
    CompensationCommittee,
    /// Nominating / governance committee.
    NominatingCommittee,
    /// Risk / compliance committee.
    RiskCommittee,
    /// Management leadership team.
    Leadership,
    /// All-hands / town-hall.
    TownHall,
    /// Works-council meeting (Betriebsversammlung).
    WorksCouncil,
    /// Special / ad-hoc.
    Special,
}

/// Meeting format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MeetingFormat {
    Inperson,
    Remote,
    Hybrid,
    /// Written consent in lieu of meeting (Umlaufverfahren / DGCL §141(f)).
    WrittenConsent,
}

/// Attendance role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AttendanceRole {
    Chair,
    Director,
    Officer,
    Shareholder,
    /// Voting member (committee).
    VotingMember,
    Observer,
    Secretary,
    /// External advisor (legal counsel, auditor, banker).
    Advisor,
    /// Guest / presenter.
    Guest,
}

/// Attendee.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Attendee {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    pub role: AttendanceRole,
    /// Whether they attended (false ⇒ absent / proxy).
    pub attended: bool,
    /// Voting weight (units / shares represented).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voting_units: Option<f64>,
}

/// Outcome of a motion voted on at a meeting.
///
/// Distinct from [`crate::governance::ResolutionOutcome`], which records the
/// outcome of a formal corporate resolution item (`approved`/`rejected`).
/// A meeting motion is `passed`/`failed` by vote tally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MeetingResolutionOutcome {
    Passed,
    Failed,
    Withdrawn,
    Deferred,
}

/// One resolution / decision recorded at the meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MeetingResolution {
    /// Internal short id.
    pub id: String,
    pub motion: String,
    pub outcome: MeetingResolutionOutcome,
    pub votes_for: f64,
    pub votes_against: f64,
    pub abstentions: f64,
    /// PathRef to the BDR that documents this decision (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_ref: Option<PathRef>,
}

/// Action item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ActionItem {
    pub id: String,
    pub description: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub due_date: IsoDate,
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_on: Option<IsoDate>,
}

/// Meeting record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MeetingRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: MeetingKind,
    pub format: MeetingFormat,
    pub title: String,
    pub held_on: IsoDate,
    /// Duration in minutes.
    pub duration_minutes: i32,
    /// PathRef to the chair.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub chair: PathRef,
    /// PathRef to the secretary / scribe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub secretary: Option<PathRef>,
    pub attendees: Vec<Attendee>,
    /// Agenda items (titles only).
    pub agenda: Vec<String>,
    pub resolutions: Vec<MeetingResolution>,
    pub action_items: Vec<ActionItem>,
    /// PathRef to detailed minutes artefact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub minutes_ref: Option<PathRef>,
    /// PathRef to AV recording (if any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub recording_ref: Option<PathRef>,
    /// Approved by attendees on this date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes_approved_on: Option<IsoDate>,
    pub retention_until: IsoDate,
    pub confidentiality: Confidentiality,
}

impl MeetingRecord {
    /// Whether quorum was met (a meeting-specific concept the schema
    /// holds via attendee voting_units summed against a quorum_units
    /// threshold caller passes in).
    pub fn quorum_met(&self, required_units: f64) -> bool {
        let present_units: f64 = self
            .attendees
            .iter()
            .filter(|a| a.attended)
            .filter_map(|a| a.voting_units)
            .sum();
        present_units >= required_units
    }

    /// Whether every resolution outcome aligns with vote totals
    /// (passed ⇒ for > against).
    pub fn resolutions_consistent(&self) -> bool {
        self.resolutions.iter().all(|r| match r.outcome {
            MeetingResolutionOutcome::Passed => r.votes_for > r.votes_against,
            MeetingResolutionOutcome::Failed => r.votes_for <= r.votes_against,
            _ => true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_meeting() -> MeetingRecord {
        MeetingRecord {
            id: PathRef("governance/meetings/2026-05-board".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: MeetingKind::Board,
            format: MeetingFormat::Hybrid,
            title: "Q2 2026 Board Meeting".into(),
            held_on: IsoDate("2026-05-15".into()),
            duration_minutes: 90,
            chair: PathRef("people/team/member".into()),
            secretary: Some(PathRef("people/team/general-counsel".into())),
            attendees: vec![
                Attendee {
                    person: PathRef("people/team/member".into()),
                    role: AttendanceRole::Chair,
                    attended: true,
                    voting_units: Some(12_000.0),
                },
                Attendee {
                    person: PathRef("people/team/board-member-a".into()),
                    role: AttendanceRole::Director,
                    attended: true,
                    voting_units: Some(4_000.0),
                },
                Attendee {
                    person: PathRef("people/team/board-member-b".into()),
                    role: AttendanceRole::Director,
                    attended: true,
                    voting_units: Some(4_000.0),
                },
            ],
            agenda: vec![
                "Approve Q1 financials".into(),
                "Approve the annual plan".into(),
                "Approve D&O renewal".into(),
            ],
            resolutions: vec![MeetingResolution {
                id: "R-2026-05-001".into(),
                motion: "Approve the annual plan".into(),
                outcome: MeetingResolutionOutcome::Passed,
                votes_for: 20_000.0,
                votes_against: 0.0,
                abstentions: 0.0,
                bdr_ref: Some(PathRef("governance/decisions/0001-sample".into())),
            }],
            action_items: vec![],
            minutes_ref: Some(PathRef("governance/meetings/minutes/2026-05.pdf".into())),
            recording_ref: None,
            minutes_approved_on: Some(IsoDate("2026-05-22".into())),
            retention_until: IsoDate("2036-05-15".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn quorum_met_when_above_threshold() {
        let m = sample_meeting();
        // 20_000 voting units present; require 15_000 → met.
        assert!(m.quorum_met(15_000.0));
        // require 25_000 → not met.
        assert!(!m.quorum_met(25_000.0));
    }

    #[test]
    fn resolutions_consistent_true() {
        let m = sample_meeting();
        assert!(m.resolutions_consistent());
    }

    #[test]
    fn resolutions_inconsistent_when_passed_with_no_votes() {
        let mut m = sample_meeting();
        m.resolutions[0].votes_for = 0.0;
        m.resolutions[0].votes_against = 10.0;
        assert!(!m.resolutions_consistent());
    }
}
