//! Match independently signed observations to exact, expected events.
//! Policy is supplied by the verifier, never obtained from a statement.
//! A verification run is read-only. Replaying a batch cannot authorize a write.
use crate::close::{Posting, date, valid_currency, valid_entity, valid_id};
use crate::flow::MAX_AMOUNT;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub &'static str);
type Result<T> = std::result::Result<T, Error>;

macro_rules! version {
    ($name:ident, $version:literal) => {
        #[derive(Debug, Clone, Copy, Serialize, Deserialize)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        pub enum $name {
            #[serde(rename=$version)]
            V1,
        }
    };
}
version!(PolicyVersion, "corpospec.trust/v1");
version!(EventVersion, "corpospec.events/v1");
version!(StatementVersion, "corpospec.observations/v1");
version!(BundleVersion, "corpospec.evidence/v1");

macro_rules! record {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[cfg_attr(feature="schema",derive(schemars::JsonSchema))]
        #[serde(deny_unknown_fields)]
        pub struct $name {$(pub $field: $ty),*}
    };
}

record!(Policy {
    version: PolicyVersion,
    book: String,
    start: String,
    end: String,
    entities: Vec<String>,
    quorum: u8,
    maximum_age_days: u16,
    authorities: Vec<Authority>,
});
record!(Authority {
    id: String,
    organization: String,
    public_key_hex: String,
    valid_from: String,
    valid_through: String,
});
record!(Expected {
    version: EventVersion,
    book: String,
    start: String,
    end: String,
    events: Vec<Event>,
});
record!(Bundle {version: BundleVersion, envelopes: Vec<Envelope>});
record!(Envelope {
    source: String,
    payload: String,
    signature_hex: String
});
record!(Statement {
    version: StatementVersion,
    source: String,
    book:String,
    start:String,
    end:String,
    issued_on:String,
    observations:Vec<Observation>,
});
record!(Observation {
    reference: String,
    event: Event
});

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Cash {
        posting: Posting,
    },
    Activity {
        id: String,
        entity: String,
        date: String,
        action: String,
        subject: String,
        quantity: u64,
        unit: String,
    },
}

pub mod monitor;

impl Event {
    pub fn date(&self) -> &str {
        match self {
            Self::Cash { posting } => &posting.date,
            Self::Activity { date, .. } => date,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Cash { posting } => &posting.id,
            Self::Activity { id, .. } => id,
        }
    }
    fn validate(&self, policy: &Policy) -> Result<()> {
        let (entity, when, details) = match self {
            Self::Cash { posting: p } => (
                &p.entity,
                &p.date,
                valid_id(&p.account)
                    && valid_currency(&p.currency)
                    && (1..=MAX_AMOUNT).contains(&p.amount.unsigned_abs()),
            ),
            Self::Activity {
                entity,
                date,
                action,
                subject,
                quantity,
                unit,
                ..
            } => (
                entity,
                date,
                valid_id(action)
                    && valid_ref(subject)
                    && (1..=MAX_AMOUNT).contains(quantity)
                    && valid_id(unit),
            ),
        };
        if !valid_id(self.id())
            || !details
            || !policy.entities.contains(entity)
            || date(when).is_none()
            || when < &policy.start
            || when > &policy.end
        {
            return Err(Error("Invalid event identity, scope, date or quantity."));
        }
        Ok(())
    }
}

fn valid_ref(s: &str) -> bool {
    (1..=192).contains(&s.len())
        && s.bytes().any(|b| b.is_ascii_alphanumeric())
        && s.split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_./:".contains(&c))
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub book: String,
    pub as_of: String,
    pub quorum: u8,
    pub sources: Vec<String>,
    pub unexpected: Vec<String>,
    pub checks: Vec<Check>,
    pub passed: bool,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub id: String,
    pub confirmed_by: Vec<String>,
    pub contradicted_by: Vec<String>,
    pub passed: bool,
}

fn decode_hex<const N: usize>(s: &str) -> Result<[u8; N]> {
    let bad = Error("Check the length and hexadecimal encoding of the key or signature.");
    if s.len() != 2 * N || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad);
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)
            .map_err(|_| Error("Expected hexadecimal key or signature."))?;
    }
    Ok(out)
}

fn day(s: &str) -> Result<chrono::NaiveDate> {
    date(s).ok_or(Error("Supply a real date in YYYY-MM-DD."))
}

impl Policy {
    fn validate(&self, expected: &Expected, as_of: &str) -> Result<()> {
        if self.book != expected.book
            || self.start != expected.start
            || self.end != expected.end
            || !valid_id(&self.book)
            || day(&self.start)? > day(&self.end)?
            || day(&self.end)? > day(as_of)?
        {
            return Err(Error(
                "Policy and expectations must name the same completed book and window.",
            ));
        }
        let mut sources = BTreeSet::new();
        let mut orgs = BTreeSet::new();
        let mut keys = BTreeSet::new();
        let mut entities = BTreeSet::new();
        if self.quorum < 2
            || usize::from(self.quorum) > self.authorities.len()
            || self.authorities.len() > 32
            || self.maximum_age_days > 366
            || !(1..=128).contains(&self.entities.len())
            || !self
                .entities
                .iter()
                .all(|s| valid_entity(s) && entities.insert(s))
        {
            return Err(Error(
                "Require 2 to 32 independent authorities, a freshness window of at most 366 days and distinct entities.",
            ));
        }
        for auth in &self.authorities {
            if !valid_id(&auth.id)
                || !valid_id(&auth.organization)
                || !sources.insert(&auth.id)
                || !orgs.insert(&auth.organization)
                || !keys.insert(decode_hex::<32>(&auth.public_key_hex)?)
                || day(&auth.valid_from)? > day(&auth.valid_through)?
            {
                return Err(Error(
                    "Require distinct sources, organizations and keys with valid dates.",
                ));
            }
        }
        Ok(())
    }

    fn signed<T: serde::de::DeserializeOwned + Serialize>(
        &self,
        envelope: &Envelope,
    ) -> Result<(T, &Authority)> {
        let auth = self
            .authorities
            .iter()
            .find(|a| a.id == envelope.source)
            .ok_or(Error("Untrusted observation source."))?;
        let key = decode_hex::<32>(&auth.public_key_hex)?;
        let signature = decode_hex::<64>(&envelope.signature_hex)?;
        // Verify the exact UTF-8 bytes before decoding any signed field. No
        // reserialization or conversion of dates, numbers or whitespace.
        let bytes = envelope.payload.as_bytes();
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(Error("Limit each statement to 4 MiB."));
        }
        UnparsedPublicKey::new(&ED25519, key)
            .verify(bytes, &signature)
            .map_err(|_| Error("Observation signature verification failed."))?;
        let statement: T = serde_json::from_slice(bytes)
            .map_err(|_| Error("Invalid signed observation shape or duplicate field."))?;
        // Serde also accepts positional arrays for structs. Require the exact
        // object representation throughout the signed payload.
        let raw: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| Error("Invalid observation JSON."))?;
        if serde_json::to_value(&statement).ok().as_ref() != Some(&raw) {
            return Err(Error("Invalid signed object representation."));
        }
        Ok((statement, auth))
    }

    fn authenticate(&self, envelope: &Envelope, as_of: &str) -> Result<Statement> {
        let (statement, auth) = self.signed::<Statement>(envelope)?;
        if statement.source != auth.id
            || statement.book != self.book
            || statement.start != self.start
            || statement.end != self.end
        {
            return Err(Error(
                "Signed statement is for another source, book, window or format.",
            ));
        }
        let issued = day(&statement.issued_on)?;
        let today = day(as_of)?;
        if issued < day(&self.end)?
            || issued > today
            || issued < day(&auth.valid_from)?
            || today > day(&auth.valid_through)?
            || (today - issued).num_days() > i64::from(self.maximum_age_days)
        {
            return Err(Error(
                "Statement predates close, is future-dated, expired or outside key validity.",
            ));
        }
        Ok(statement)
    }

    /// Prepare a scoped inventory from an operator's system of record.
    /// This validates input only. It never produces a verification verdict.
    pub fn inventory(&self, events: Vec<Event>) -> Result<Expected> {
        let expected = Expected {
            version: EventVersion::V1,
            book: self.book.clone(),
            start: self.start.clone(),
            end: self.end.clone(),
            events,
        };
        self.checks(&expected, &self.end)?;
        Ok(expected)
    }

    fn checks<'a>(
        &self,
        expected: &'a Expected,
        as_of: &str,
    ) -> Result<BTreeMap<&'a str, (&'a Event, Check)>> {
        self.validate(expected, as_of)?;
        if !(1..=10_000).contains(&expected.events.len()) {
            return Err(Error("Use 1 to 10,000 expected events."));
        }
        let mut checks = BTreeMap::new();
        for event in &expected.events {
            event.validate(self)?;
            let id = event.id();
            let check = Check {
                id: id.to_owned(),
                confirmed_by: vec![],
                contradicted_by: vec![],
                passed: false,
            };
            if checks.insert(id, (event, check)).is_some() {
                return Err(Error("Duplicate expected event ID."));
            }
        }
        Ok(checks)
    }

    /// Check a complete set. Every event needs independent confirmations.
    /// A signed contradiction or unplanned observation always prevents a pass.
    pub fn verify(&self, expected: &Expected, evidence: &Bundle, as_of: &str) -> Result<Report> {
        let mut checks = self.checks(expected, as_of)?;
        if evidence.envelopes.len() > self.authorities.len() {
            return Err(Error("Supply at most one envelope per source."));
        }
        let mut sources = BTreeSet::new();
        let mut unexpected = BTreeSet::new();
        for envelope in &evidence.envelopes {
            if !sources.insert(envelope.source.clone()) {
                return Err(Error("Duplicate source."));
            }
            let statement = self.authenticate(envelope, as_of)?;
            self.compare(
                &statement.observations,
                &envelope.source,
                &mut checks,
                &mut unexpected,
            )?;
        }
        Ok(self.report(as_of, checks, sources, unexpected))
    }

    fn compare(
        &self,
        observations: &[Observation],
        source: &str,
        checks: &mut BTreeMap<&str, (&Event, Check)>,
        unexpected: &mut BTreeSet<String>,
    ) -> Result<()> {
        if observations.len() > 10_000 {
            return Err(Error("Too many observations."));
        }
        let mut ids = BTreeSet::new();
        let mut refs = BTreeSet::new();
        for row in observations {
            row.event.validate(self)?;
            let id = row.event.id();
            if !valid_ref(&row.reference) || !refs.insert(&row.reference) || !ids.insert(id) {
                return Err(Error(
                    "Require distinct event IDs and external references per source.",
                ));
            }
            if let Some((wanted, check)) = checks.get_mut(id) {
                if *wanted == &row.event {
                    check.confirmed_by.push(source.to_owned());
                } else {
                    check.contradicted_by.push(source.to_owned());
                }
            } else {
                unexpected.insert(id.to_owned());
            }
        }
        Ok(())
    }

    fn report(
        &self,
        as_of: &str,
        checks: BTreeMap<&str, (&Event, Check)>,
        sources: BTreeSet<String>,
        unexpected: BTreeSet<String>,
    ) -> Report {
        let mut report = Report {
            book: self.book.clone(),
            as_of: as_of.to_owned(),
            quorum: self.quorum,
            sources: sources.into_iter().collect(),
            passed: unexpected.is_empty(),
            unexpected: unexpected.into_iter().collect(),
            checks: vec![],
        };
        for (_, mut check) in checks.into_values() {
            check.confirmed_by.sort();
            check.contradicted_by.sort();
            check.passed = check.contradicted_by.is_empty()
                && check.confirmed_by.len() >= usize::from(self.quorum);
            report.passed &= check.passed;
            report.checks.push(check);
        }
        report
    }
}
