//! Single-entity history. Callers resolve aliases and verify the source
//! payloads before replay. No wall clock, repository or filesystem access.
use super::{EntityLifecycleEvent as Event, LifecycleEvent as Kind, StatusActive};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Applied,
    Superseded,
    Scheduled,
}

/// Minimal trace. Deliberately omit the registry reference, free text,
/// counterparty names, document paths and source control information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decision {
    pub id: String,
    pub event: Kind,
    pub effective_date: String,
    pub recorded_date: Option<String>,
    pub corrects: Option<String>,
    pub disposition: Disposition,
    pub status_after: Option<StatusActive>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Timeline {
    /// None means no applied event has established a state.
    pub status: Option<StatusActive>,
    /// Formation or registration was observed. This does not imply that
    /// every later business event has been recorded.
    pub anchored: bool,
    /// First effective termination, even when registry deletion followed later.
    pub terminal_on: Option<String>,
    pub events: Vec<Decision>,
}

/// Apply changes effective by `as_of` using information recorded by
/// `known_on`. Both days are inclusive. A correction replaces its target
/// from the day it was recorded, even if it moves the effective date forward.
pub fn replay(events: &[Event], as_of: &str, known_on: &str) -> Result<Timeline, &'static str> {
    calendar(as_of)?;
    calendar(known_on)?;
    fold(events, as_of, Some(known_on))
}

/// Full supplied history, including scheduled events. Unlike [replay],
/// ordinary events need no recording date. Corrections always need both
/// recording dates to prove their order.
pub fn latest(events: &[Event]) -> Result<Timeline, &'static str> {
    fold(events, "9999-12-31", None)
}

// Keep the model crate portable. Only a strictly validated ISO calendar
// date may participate in lexical ordering.
fn calendar(s: &str) -> Result<(), &'static str> {
    let bad = "use a real YYYY-MM-DD date";
    if s.len() != 10
        || !s.is_ascii()
        || s.as_bytes()[4] != b'-'
        || s.as_bytes()[7] != b'-'
        || !s
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
    {
        return Err(bad);
    }
    let year = s[..4].parse::<u32>().map_err(|_| bad)?;
    let days = match &s[5..7] {
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        "04" | "06" | "09" | "11" => 30,
        "02" if year.is_multiple_of(400) || year.is_multiple_of(4) && !year.is_multiple_of(100) => {
            29
        }
        "02" => 28,
        _ => return Err(bad),
    };
    if year == 0 || !s[8..].parse::<u32>().is_ok_and(|n| (1..=days).contains(&n)) {
        return Err(bad);
    }
    Ok(())
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Unknown,
    Forming,
    Active,
    Dormant,
    Resolved,
    Liquidating,
    Ended,
    Deleted,
}

impl Phase {
    fn status(self) -> Option<StatusActive> {
        Some(match self {
            Self::Unknown => return None,
            Self::Forming => StatusActive::PreIncorporation,
            Self::Active => StatusActive::Active,
            Self::Dormant | Self::Resolved | Self::Liquidating => StatusActive::Inactive,
            Self::Ended | Self::Deleted => StatusActive::Dissolved,
        })
    }

    fn apply(self, kind: Kind) -> Result<Self, &'static str> {
        use Kind::*;
        use Phase::*;
        Ok(match (self, kind) {
            (Ended, Deregistration) => Deleted,
            (Ended | Deleted, _) => return Err("unsupported event after termination"),
            (Unknown, FormationDeed) => Forming,
            (Unknown | Forming, RegistryEntry) => Active,
            (_, FormationDeed | RegistryEntry) => {
                return Err("repeated or out-of-order formation or registration");
            }
            (Unknown | Active, DormancyDeclared) => Dormant,
            (Unknown | Dormant, DormancyLifted) => Active,
            (_, DormancyDeclared | DormancyLifted) => {
                return Err("unsupported dormancy transition");
            }
            (Resolved | Liquidating, LiquidationResolved) | (Liquidating, LiquidationStarted) => {
                return Err("repeated or out-of-order liquidation milestone");
            }
            (_, LiquidationResolved) => Resolved,
            (_, LiquidationStarted) => Liquidating,
            (_, LiquidationCompleted | MergerInto) => Ended,
            (_, Deregistration) => Deleted,
            (
                _,
                CapitalPaidIn | CapitalIncrease | CapitalDecrease | MergerOf | Demerger
                | AcquisitionBy | Conversion | Redomiciliation | RegisteredSeatChange | NameChange
                | ShareClassCreated | ShareClassRetired,
            ) => self,
        })
    }
}

// Known legal sequences can share a day. IDs order neutral changes for
// display only. They must never decide between incompatible states.
fn order(kind: Kind) -> u8 {
    match kind {
        Kind::FormationDeed => 0,
        Kind::RegistryEntry => 1,
        Kind::DormancyDeclared | Kind::DormancyLifted => 3,
        Kind::LiquidationResolved => 4,
        Kind::LiquidationStarted => 5,
        Kind::LiquidationCompleted | Kind::MergerInto => 6,
        Kind::Deregistration => 7,
        _ => 2,
    }
}

fn fold(events: &[Event], as_of: &str, known_on: Option<&str>) -> Result<Timeline, &'static str> {
    let mut keys = BTreeMap::new();
    for event in events {
        if event.entity.0.is_empty() || event.entity != events[0].entity {
            return Err("supply events for one entity");
        }
        if event.id.0.is_empty() || keys.insert(&event.id.0, event).is_some() {
            return Err("use distinct lifecycle event ids");
        }
        if event.counterparty.as_ref() == Some(&event.entity) {
            return Err("the entity cannot be its own counterparty");
        }
        calendar(&event.effective_date.0)?;
        if let Some(recorded) = &event.recorded_date {
            calendar(&recorded.0)?;
        } else if known_on.is_some() {
            return Err(
                "recorded_date is missing, so historical knowledge cannot be reconstructed",
            );
        }
    }
    let mut replaced = BTreeSet::new();
    let mut visible = Vec::new();
    for event in events {
        let recorded = event.recorded_date.as_ref().map(|d| d.0.as_str());
        if recorded
            .zip(known_on)
            .is_some_and(|(day, cutoff)| day > cutoff)
        {
            continue;
        }
        if let Some(target) = &event.corrects {
            let previous = keys
                .get(&target.0)
                .ok_or("correction must reference an event of the same entity")?;
            // Strictly increasing recording dates rule out self-links and cycles.
            if previous
                .recorded_date
                .as_ref()
                .zip(recorded)
                .is_none_or(|(a, b)| a.0.as_str() >= b)
            {
                return Err("a correction needs a later recording date than its target");
            }
            if !replaced.insert(&target.0) {
                return Err("a second correction must replace the preceding correction");
            }
        }
        visible.push(event);
    }
    visible.sort_unstable_by_key(|e| (&e.effective_date.0, order(e.event), &e.id.0));
    let mut phase = Phase::Unknown;
    let mut timeline = Timeline {
        status: None,
        anchored: false,
        terminal_on: None,
        events: Vec::new(),
    };
    let mut dormancy_day = None;
    for e in visible {
        let day = &e.effective_date.0;
        let disposition = if replaced.contains(&e.id.0) {
            Disposition::Superseded
        } else if day.as_str() > as_of {
            Disposition::Scheduled
        } else {
            if matches!(e.event, Kind::DormancyDeclared | Kind::DormancyLifted)
                && dormancy_day.replace(day) == Some(day)
            {
                return Err("ambiguous same-day dormancy changes");
            }
            phase = phase.apply(e.event)?;
            timeline.anchored |= e.is_genesis();
            if e.is_terminal() && timeline.terminal_on.is_none() {
                timeline.terminal_on = Some(day.clone());
            }
            Disposition::Applied
        };
        timeline.events.push(Decision {
            id: e.id.0.clone(),
            event: e.event,
            effective_date: day.clone(),
            recorded_date: e.recorded_date.as_ref().map(|d| d.0.clone()),
            corrects: e.corrects.as_ref().map(|c| c.0.clone()),
            disposition,
            status_after: if disposition == Disposition::Applied {
                phase.status()
            } else {
                None
            },
        });
    }
    timeline.status = phase.status();
    Ok(timeline)
}
