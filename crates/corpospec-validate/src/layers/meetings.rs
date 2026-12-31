//! Structural contradictions in meeting records. Follow-up timing, owner
//! availability and simple majority comparisons are dated report questions.
use super::{demand, foundation::Record, stock::visible_label};
use chrono::NaiveDate;
use corpospec_types::{
    common::IsoDate,
    meeting_record::{MeetingFormat, MeetingRecord},
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

type Check<T> = Result<T, &'static str>;

fn day(date: &IsoDate) -> Check<NaiveDate> {
    let raw = &date.0;
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && !raw.starts_with("0000") && d.to_string() == *raw)
        .ok_or("Use real calendar dates for the meeting and its follow-up.")
}

fn has_text(s: &str) -> bool {
    s.chars().any(|c| visible_label(c.encode_utf8(&mut [0; 4])))
}

fn check(meeting: &MeetingRecord, index: &BTreeMap<&str, Option<Record<'_>>>) -> Check<()> {
    let held = day(&meeting.held_on)?;
    if day(&meeting.retention_until)? < held
        || meeting
            .minutes_approved_on
            .as_ref()
            .map(day)
            .transpose()?
            .is_some_and(|d| d < held)
    {
        return Err("Minutes approval and retention cannot predate the meeting.");
    }
    if meeting.duration_minutes < 0
        || (meeting.duration_minutes == 0 && meeting.format != MeetingFormat::WrittenConsent)
    {
        return Err("Supply a positive meeting duration or zero for written consent.");
    }
    if !has_text(&meeting.title) {
        return Err("Give the meeting a visible title.");
    }
    for key in [&meeting.minutes_ref, &meeting.recording_ref]
        .into_iter()
        .flatten()
    {
        if key.0.split('/').any(|s| matches!(s, "" | "." | "..")) {
            return Err("Use a document reference without dot segments.");
        }
    }

    let local = |key: &str, slug: &str| {
        index.get(key).copied().flatten().filter(|r| r.slug == slug)
            .map(|r| r.path).ok_or("Resolve each meeting participant and entity to a unique local record of the declared type.")
    };
    local(&meeting.entity.0, "entity")?;
    local(&meeting.chair.0, "person")?;
    if let Some(key) = &meeting.secretary {
        local(&key.0, "person")?;
    }
    let mut people = BTreeSet::new();
    for a in &meeting.attendees {
        if !people.insert(local(&a.person.0, "person")?) {
            return Err("List each attendee once, including aliases.");
        }
    }
    let units = meeting
        .voting_units()
        .ok_or("Use nonnegative voting weights with supported decimal precision.")?;
    let mut motions = BTreeSet::new();
    for r in &meeting.resolutions {
        if !visible_label(&r.id) || !motions.insert(r.id.trim()) || !has_text(&r.motion) {
            return Err("Use distinct visible resolution IDs and a motion for each one.");
        }
        let cast = r
            .cast_nanos()
            .ok_or("Use nonnegative vote counts with supported decimal precision.")?;
        // An absent participant can be represented by proxy. Their recorded
        // weight sets an upper bound but does not prove proxy authority.
        if units.listed.is_some_and(|n| cast > n) {
            return Err("A motion's votes and abstentions exceed all listed voting units.");
        }
    }
    let mut actions = BTreeSet::new();
    for action in &meeting.action_items {
        if !visible_label(&action.id)
            || !actions.insert(action.id.trim())
            || !has_text(&action.description)
        {
            return Err("Use distinct visible action IDs and a description for each one.");
        }
        local(&action.owner.0, "person")?;
        if day(&action.due_date)? < held
            || action
                .completed_on
                .as_ref()
                .map(day)
                .transpose()?
                .is_some_and(|d| d < held)
        {
            return Err("Action deadlines and completions cannot predate the originating meeting.");
        }
        if !action.completed && action.completed_on.is_some() {
            return Err("An incomplete action cannot have a completion date.");
        }
    }
    Ok(())
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if !records.iter().any(|r| r.slug == "meeting-record") {
        return;
    }
    let index = demand::index(records);
    for r in records.iter().filter(|r| r.slug == "meeting-record") {
        if let Err(why) = MeetingRecord::deserialize(r.value)
            .map_err(|_| "Cannot read the typed meeting record.")
            .and_then(|meeting| check(&meeting, &index))
        {
            errors.push(format!("Layer 4: {}: {why}", r.path));
        }
    }
}
