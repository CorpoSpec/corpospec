//! Entity lifecycle events — append-only log replacing the single
//! `Entity.status` scalar.
//!
//! Captures formation, capital changes, dormancy,
//! mergers, demergers, acquisitions, conversions, redomiciliation,
//! liquidation, and deregistration as typed events with effective dates,
//! counterparty PathRefs, source-document references, content hashes,
//! and Git commit SHAs. Drives the derived current `StatusActive`.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// The 19 typed lifecycle events an entity can undergo.
///
/// Each event records *when* it took legal effect (the notary deed date,
/// the registry-entry date, the resolution effective date). The
/// append-only log resolves the current entity status (`StatusActive`) by
/// folding from `formation_deed` through the latest unreversed event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LifecycleEvent {
    /// Gründungsurkunde / signed certificate of incorporation. Entity
    /// exists in formation (i.G.) from this date onward.
    FormationDeed,
    /// Handelsregister eintragung / state filing acceptance. Entity gains
    /// full legal personality.
    RegistryEntry,
    /// Stammkapital deposit confirmation / bank-letter receipt.
    CapitalPaidIn,
    /// Kapitalerhöhung — share-capital increase.
    CapitalIncrease,
    /// Kapitalherabsetzung — share-capital decrease.
    CapitalDecrease,
    /// Formal dormancy declaration.
    DormancyDeclared,
    /// Lift dormancy, return to active operations.
    DormancyLifted,
    /// Verschmelzung — this entity is absorbed by the counterparty
    /// (this entity ceases to exist).
    MergerInto,
    /// Verschmelzung — this entity absorbs the counterparty
    /// (counterparty ceases to exist).
    MergerOf,
    /// Spaltung / Aufspaltung / Ausgliederung — demerger.
    Demerger,
    /// Share-acquisition by the counterparty (control change). The entity
    /// continues to exist; ownership shifts.
    AcquisitionBy,
    /// Formwechsel — change of legal form (GmbH → AG, UG → GmbH,
    /// LLC → C-Corp flip per BDR 0042).
    Conversion,
    /// Sitzverlegung across jurisdictions.
    Redomiciliation,
    /// Auflösungsbeschluss — resolution to liquidate.
    LiquidationResolved,
    /// Eintritt in Liquidation — liquidator appointed.
    LiquidationStarted,
    /// Löschung wegen Vermögenslosigkeit / liquidation complete.
    LiquidationCompleted,
    /// Registry deletion.
    Deregistration,
    /// Sitzverlegung within jurisdiction (HRB change but same court).
    RegisteredSeatChange,
    /// Statutory name change.
    NameChange,
    /// New share class created (cross-references BDR 0067 cap-table event).
    ShareClassCreated,
    /// Share class retired.
    ShareClassRetired,
}

impl LifecycleEvent {
    /// Whether this event ends the entity's separate legal existence.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::MergerInto | Self::LiquidationCompleted | Self::Deregistration
        )
    }

    /// Whether this event marks the start of a new legal entity.
    pub fn is_genesis(&self) -> bool {
        matches!(self, Self::FormationDeed | Self::RegistryEntry)
    }

    /// Whether this event implies dormancy (no operations).
    pub fn implies_dormant(&self) -> bool {
        matches!(self, Self::DormancyDeclared)
    }

    /// Whether this event implies the entity is in liquidation.
    pub fn implies_in_liquidation(&self) -> bool {
        matches!(self, Self::LiquidationResolved | Self::LiquidationStarted)
    }
}

/// Append-only lifecycle event record. File layout:
/// `.corpospec/entity/lifecycle/<entity>/<YYYY-MM-DD>-<event>.yaml`.
///
/// Never overwrite an existing file; corrections post a sibling
/// `correction` event referencing the original via the `corrects`
/// optional field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EntityLifecycleEvent {
    /// PathRef identifier, conventionally
    /// `entity/lifecycle/<entity>/<YYYY-MM-DD>-<event>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The subject entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Which event this record captures.
    pub event: LifecycleEvent,
    /// When the event takes legal effect (notary deed date,
    /// registry-entry date, resolution date).
    pub effective_date: IsoDate,
    /// When the record was authored. Defaults to commit date if unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_date: Option<IsoDate>,
    /// Counterparty for merger / acquisition / demerger events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub counterparty: Option<PathRef>,
    /// PathRef into `legal/contracts/<slug>` for the deed, resolution, or
    /// certificate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract", "resolution"])))]
    pub document: Option<PathRef>,
    /// Registry reference (e.g. "HRB 765497 vom 2026-05-25").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry_reference: Option<String>,
    /// SHA-256 of the canonicalised event payload (excluding this field).
    /// Compare to a trusted record to establish origin.
    pub content_hash: String,
    /// Git commit SHA recorded by the pre-commit hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit_sha: Option<String>,
    /// When this event corrects an earlier event (rare; typically resolved
    /// via a sibling note rather than correction).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity-lifecycle"])))]
    pub corrects: Option<PathRef>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl EntityLifecycleEvent {
    /// Whether this event ends the entity's separate legal existence.
    pub fn is_terminal(&self) -> bool {
        self.event.is_terminal()
    }

    /// Whether this event marks formation.
    pub fn is_genesis(&self) -> bool {
        self.event.is_genesis()
    }
}

mod replay;
pub use replay::{Decision, Disposition, Timeline, latest, replay};

/// Compatibility projection using all recorded events. Use [replay()] with
/// explicit cutoffs, or [latest], to distinguish missing evidence from errors.
/// This scalar cannot represent either. It never revives a dissolved entity
/// on an invalid sequence, or interprets a name change as activation.
pub fn derive_status(events: &[EntityLifecycleEvent]) -> StatusActive {
    match latest(events) {
        Ok(history) => history.status.unwrap_or(StatusActive::Planned),
        Err(_)
            if events.iter().any(EntityLifecycleEvent::is_terminal)
                && events
                    .windows(2)
                    .all(|pair| pair[0].entity == pair[1].entity) =>
        {
            StatusActive::Dissolved
        }
        Err(_) => StatusActive::Planned,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event(event: LifecycleEvent, date: &str) -> EntityLifecycleEvent {
        EntityLifecycleEvent {
            id: PathRef(format!("entity/lifecycle/sample-entity/{}-event", date)),
            entity: PathRef("entity/sample-entity".into()),
            event,
            effective_date: IsoDate(date.into()),
            recorded_date: None,
            counterparty: None,
            document: None,
            registry_reference: None,
            content_hash: "sha256:test".into(),
            git_commit_sha: None,
            corrects: None,
            note: None,
        }
    }

    #[test]
    fn is_terminal_categorisation() {
        assert!(LifecycleEvent::MergerInto.is_terminal());
        assert!(LifecycleEvent::LiquidationCompleted.is_terminal());
        assert!(LifecycleEvent::Deregistration.is_terminal());
        assert!(!LifecycleEvent::FormationDeed.is_terminal());
        assert!(!LifecycleEvent::CapitalIncrease.is_terminal());
    }

    #[test]
    fn is_genesis_categorisation() {
        assert!(LifecycleEvent::FormationDeed.is_genesis());
        assert!(LifecycleEvent::RegistryEntry.is_genesis());
        assert!(!LifecycleEvent::MergerInto.is_genesis());
    }

    #[test]
    fn derive_status_from_empty_log_returns_planned() {
        let status = derive_status(&[]);
        assert_eq!(status, StatusActive::Planned);
    }

    #[test]
    fn derive_status_from_formation_returns_pre_incorporation() {
        let events = vec![sample_event(LifecycleEvent::FormationDeed, "2026-05-20")];
        let status = derive_status(&events);
        assert_eq!(status, StatusActive::PreIncorporation);
    }

    #[test]
    fn derive_status_from_registry_entry_returns_active() {
        let events = vec![
            sample_event(LifecycleEvent::FormationDeed, "2026-05-20"),
            sample_event(LifecycleEvent::RegistryEntry, "2026-05-25"),
        ];
        let status = derive_status(&events);
        assert_eq!(status, StatusActive::Active);
    }

    #[test]
    fn derive_status_capital_increase_preserves_active() {
        let events = vec![
            sample_event(LifecycleEvent::RegistryEntry, "2026-05-25"),
            sample_event(LifecycleEvent::CapitalIncrease, "2026-09-01"),
        ];
        let status = derive_status(&events);
        assert_eq!(status, StatusActive::Active);
    }

    #[test]
    fn derive_status_liquidation_completed_returns_dissolved() {
        let events = vec![
            sample_event(LifecycleEvent::RegistryEntry, "2020-01-01"),
            sample_event(LifecycleEvent::LiquidationResolved, "2025-09-01"),
            sample_event(LifecycleEvent::LiquidationStarted, "2025-10-01"),
            sample_event(LifecycleEvent::LiquidationCompleted, "2026-03-01"),
        ];
        let status = derive_status(&events);
        assert_eq!(status, StatusActive::Dissolved);
    }

    #[test]
    fn derive_status_dormancy_then_lifted() {
        let events = vec![
            sample_event(LifecycleEvent::RegistryEntry, "2020-01-01"),
            sample_event(LifecycleEvent::DormancyDeclared, "2024-06-01"),
            sample_event(LifecycleEvent::DormancyLifted, "2026-01-01"),
        ];
        let status = derive_status(&events);
        assert_eq!(status, StatusActive::Active);
    }

    #[test]
    fn derive_status_orders_events_chronologically() {
        // Insert events out of order; derive_status should sort.
        let events = vec![
            sample_event(LifecycleEvent::RegistryEntry, "2026-05-25"),
            sample_event(LifecycleEvent::FormationDeed, "2026-05-20"),
        ];
        let status = derive_status(&events);
        assert_eq!(status, StatusActive::Active);
    }

    #[test]
    fn administrative_events_cannot_reactivate_an_entity() {
        for (cause, expected) in [
            (LifecycleEvent::DormancyDeclared, StatusActive::Inactive),
            (LifecycleEvent::LiquidationStarted, StatusActive::Inactive),
            (LifecycleEvent::Deregistration, StatusActive::Dissolved),
        ] {
            let events = [
                sample_event(LifecycleEvent::RegistryEntry, "2024-01-01"),
                sample_event(cause, "2025-02-01"),
                sample_event(LifecycleEvent::NameChange, "2025-02-02"),
            ];
            assert_eq!(derive_status(&events), expected);
        }
    }

    fn noted(kind: LifecycleEvent, day: &str, recorded: &str) -> EntityLifecycleEvent {
        let mut event = sample_event(kind, day);
        event.id = PathRef(format!("entity/lifecycle/{recorded}-{kind:?}"));
        event.recorded_date = Some(IsoDate(recorded.into()));
        event
    }

    #[test]
    fn knowledge_is_inclusive_and_replacement_can_change_the_effective_date() {
        use LifecycleEvent::*;
        let registration = noted(RegistryEntry, "2024-02-29", "2024-03-01");
        let deletion = noted(Deregistration, "2024-04-04", "2024-04-05");
        let mut replacement = noted(Deregistration, "2024-07-01", "2024-05-01");
        replacement.corrects = Some(deletion.id.clone());
        let mut correction = noted(DormancyDeclared, "2024-04-04", "2024-05-02");
        correction.corrects = Some(replacement.id.clone());
        let mut events = [correction, registration, replacement, deletion];
        let history = |known| replay(&events, "2024-04-04", known).unwrap();
        assert!(history("2024-02-29").events.is_empty());
        assert_eq!(history("2024-04-04").status, Some(StatusActive::Active));
        assert_eq!(history("2024-04-05").status, Some(StatusActive::Dissolved));
        let revised = history("2024-05-01");
        assert_eq!(revised.events.len(), 3);
        assert_eq!(revised.status, Some(StatusActive::Active));
        assert_eq!(revised.events[1].disposition, Disposition::Superseded);
        assert_eq!(revised.events[2].disposition, Disposition::Scheduled);
        let last = history("2024-05-02");
        assert_eq!(last.status, Some(StatusActive::Inactive));
        events.reverse();
        assert_eq!(last, replay(&events, "2024-04-04", "2024-05-02").unwrap());
        assert_eq!(derive_status(&events), StatusActive::Inactive);
    }

    #[test]
    fn an_unknown_start_or_recording_day_never_substitutes_for_evidence() {
        let mut event = sample_event(LifecycleEvent::NameChange, "2024-10-01");
        assert_eq!(latest(std::slice::from_ref(&event)).unwrap().status, None);
        assert!(replay(std::slice::from_ref(&event), "2024-10-01", "2024-10-01").is_err());
        event.event = LifecycleEvent::Deregistration;
        let partial = latest(&[event]).unwrap();
        assert!(!partial.anchored);
        assert_eq!(partial.status, Some(StatusActive::Dissolved));
        for day in [
            "2023-02-29",
            "0000-01-01",
            "1900-02-29",
            "2026-04-31",
            "2024-1-01",
            "é026-07-01",
        ] {
            assert!(replay(&[], day, "2025-01-01").is_err());
            assert!(replay(&[], "2000-02-29", day).is_err());
        }
    }

    #[test]
    fn order_same_day_legal_sequences_and_reject_ambiguous_or_impossible_transitions() {
        use LifecycleEvent::*;
        let entry = |kind| noted(kind, "2026-02-10", "2026-02-11");
        let mut events = [
            entry(RegistryEntry),
            entry(FormationDeed),
            entry(LiquidationCompleted),
            entry(LiquidationStarted),
            entry(LiquidationResolved),
            entry(Deregistration),
        ];
        let trace = latest(&events).unwrap();
        assert_eq!(trace.terminal_on.as_deref(), Some("2026-02-10"));
        assert_eq!(trace.events.first().unwrap().event, FormationDeed);
        events.reverse();
        assert_eq!(trace, latest(&events).unwrap());
        for invalid in [
            [entry(DormancyDeclared), entry(DormancyLifted)],
            [
                entry(Deregistration),
                noted(CapitalIncrease, "2026-02-11", "2026-02-12"),
            ],
            [
                entry(LiquidationStarted),
                noted(DormancyLifted, "2026-02-11", "2026-02-12"),
            ],
            [entry(RegistryEntry), entry(RegistryEntry)],
            [entry(MergerInto), entry(LiquidationCompleted)],
        ] {
            assert!(latest(&invalid).is_err());
        }
        let a = entry(RegistryEntry);
        let mut b = noted(RegistryEntry, "2026-02-09", "2026-02-12");
        b.corrects = Some(a.id.clone());
        let mut c = noted(RegistryEntry, "2026-02-08", "2026-02-13");
        c.corrects = Some(a.id.clone());
        let mut branch = [a, b, c];
        assert!(latest(&branch).is_err());
        branch[2].corrects = Some(branch[1].id.clone());
        assert!(latest(&branch).is_ok());
        branch[1].corrects = Some(branch[2].id.clone());
        assert!(latest(&branch).is_err());
        branch[1].corrects = Some(branch[0].id.clone());
        branch[2].entity = PathRef("entity/other".into());
        assert!(latest(&branch).is_err());
    }
}
