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

/// Arithmetic on the declared attendance list, in billionths of one voting
/// unit. Missing weights stay unknown. Neither value establishes authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VotingUnits {
    /// Only attendees marked present.
    pub present: Option<i128>,
    /// Everyone listed, including absentees who may have designated a proxy.
    pub listed: Option<i128>,
}

// Use the shortest decimal representation of the legacy number. Never round
// a fractional vote, or count a non-finite or negative weight against a motion.
fn nanos(value: f64) -> Option<i128> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let raw = value.to_string();
    let decimals = raw.split_once('.').map_or(0, |(_, tail)| tail.len());
    let places = 9usize.checked_sub(decimals)?;
    let coefficient = raw.replace('.', "").parse::<i128>().ok()?;
    (coefficient <= 9_007_199_254_740_991).then(|| coefficient * 10i128.pow(places as u32))
}

impl MeetingResolution {
    /// Votes for, votes against and abstentions on this motion only.
    pub fn cast_nanos(&self) -> Option<i128> {
        nanos(self.votes_for)?
            .checked_add(nanos(self.votes_against)?)?
            .checked_add(nanos(self.abstentions)?)
    }

    /// Compare a decided motion with the simple majority convention. A
    /// difference calls for checking the actual rule, which is not recorded.
    pub fn matches_simple_majority(&self) -> Option<bool> {
        match self.outcome {
            MeetingResolutionOutcome::Passed => Some(self.votes_for > self.votes_against),
            MeetingResolutionOutcome::Failed => Some(self.votes_for <= self.votes_against),
            MeetingResolutionOutcome::Withdrawn | MeetingResolutionOutcome::Deferred => None,
        }
    }
}

impl MeetingRecord {
    /// Reject duplicate references and malformed weights. Use company
    /// validation as well to detect aliases of the same attendee.
    pub fn voting_units(&self) -> Option<VotingUnits> {
        let mut people = std::collections::BTreeSet::new();
        let mut present = Some(0i128);
        let mut listed = Some(0i128);
        for a in &self.attendees {
            if !people.insert(&a.person.0) {
                return None;
            }
            if let Some(value) = a.voting_units {
                let units = nanos(value)?;
                if let Some(n) = &mut listed {
                    *n = n.checked_add(units)?;
                }
                if a.attended
                    && let Some(n) = &mut present
                {
                    *n = n.checked_add(units)?;
                }
            } else {
                listed = None;
                if a.attended {
                    present = None;
                }
            }
        }
        if self.attendees.is_empty() {
            listed = None;
            present = None;
        }
        Some(VotingUnits { present, listed })
    }

    /// Compare a complete list's present weight with a positive caller-supplied
    /// threshold. False also covers unknown weights and unsupported numbers.
    /// This does not establish entitlement, proxy authority or a legal quorum.
    pub fn quorum_met(&self, required_units: f64) -> bool {
        let (Some(units), Some(required)) = (self.voting_units(), nanos(required_units)) else {
            return false;
        };
        required > 0 && units.listed.is_some() && units.present.is_some_and(|n| n >= required)
    }

    /// Check declared capacity where available and simple majority arithmetic.
    /// Missing weights cannot establish quorum even when the arithmetic fits.
    pub fn resolutions_consistent(&self) -> bool {
        let Some(units) = self.voting_units() else {
            return false;
        };
        self.resolutions.iter().all(|r| {
            r.cast_nanos()
                .is_some_and(|cast| units.present.is_none_or(|n| cast <= n))
                && r.matches_simple_majority() != Some(false)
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

    #[test]
    fn no_quorum_from_partial_duplicate_or_nonsensical_weights() {
        let mut m = sample_meeting();
        for threshold in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(!m.quorum_met(threshold));
        }
        m.attendees[1].voting_units = None;
        assert!(!m.quorum_met(1.0));
        m.attendees[1].voting_units = Some(0.0);
        assert!(m.quorum_met(1.0));
        m.attendees.push(m.attendees[0].clone());
        assert!(!m.quorum_met(1.0));
        assert!(!m.resolutions_consistent());
    }

    #[test]
    fn declared_units_bound_each_tally_including_abstentions() {
        let mut m = sample_meeting();
        m.resolutions[0].abstentions = 1.0;
        assert!(!m.resolutions_consistent());
        m.resolutions[0].abstentions = 0.0;
        for value in [
            -1.0,
            f64::NAN,
            f64::INFINITY,
            0.0000000001,
            9007199254740992.0,
        ] {
            m.resolutions[0].votes_against = value;
            assert!(!m.resolutions_consistent());
        }
        m.resolutions[0].votes_against = 0.1;
        m.resolutions[0].votes_for = 0.2;
        m.attendees[0].voting_units = Some(0.3);
        m.attendees[1].voting_units = Some(0.0);
        m.attendees[2].voting_units = Some(0.0);
        assert!(m.resolutions_consistent());
        m.resolutions[0].abstentions = 0.000000001;
        assert!(!m.resolutions_consistent());
    }
}
