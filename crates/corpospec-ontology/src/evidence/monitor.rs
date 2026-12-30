//! Cumulative signed observations for an open or closed period. Each
//! authority independently sequences its snapshots. Callers must durably
//! commit the returned checkpoint even on a business hold.
use super::*;
use ring::digest::{SHA256, digest};
use std::fmt::Write;

version!(FrameVersion, "corpospec.feed/v1");
version!(StateVersion, "corpospec.checkpoint/v1");

record!(Frame {
    version: FrameVersion,
    source: String,
    book: String,
    start: String,
    end: String,
    sequence: u64,
    through: String,
    issued_on: String,
    observations: Vec<Observation>,
});

/// Sensitive. Keep in operator-controlled storage, separate from the feed.
/// Recheck the latest signatures before using any persisted observations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    version: StateVersion,
    checksum: String,
    as_of: String,
    latest: Vec<Envelope>,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub source: String,
    pub sequence: Option<u64>,
    pub through: Option<String>,
    pub issued_on: Option<String>,
    pub advanced: bool,
    pub holds: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub through: String,
    pub remaining: usize,
    /// A current match can pass before the period has ended.
    pub passed: bool,
    /// Only true when the entire period passed.
    pub complete: bool,
    pub feeds: Vec<Status>,
    pub reconciliation: Report,
}

// Bind the operator inputs, clock and exact signed snapshots together to
// detect accidental damage. The operator must protect against state rollback.
fn checksum(
    policy: &Policy,
    expected: &Expected,
    as_of: &str,
    envelopes: &[Envelope],
) -> Result<String> {
    let bytes = serde_json::to_vec(&(policy, expected, as_of, envelopes))
        .map_err(|_| Error("Invalid monitor scope."))?;
    let mut id = String::new();
    for byte in digest(&SHA256, &bytes).as_ref() {
        write!(id, "{byte:02x}").expect("write to string");
    }
    Ok(id)
}

impl Policy {
    fn frame(&self, envelope: &Envelope, as_of: &str) -> Result<Frame> {
        let (f, auth) = self.signed::<Frame>(envelope)?;
        if f.source != auth.id
            || f.book != self.book
            || f.start != self.start
            || f.end != self.end
            || f.sequence == 0
            || day(&f.through)? < day(&self.start)?
            || f.through > self.end
            || day(&f.issued_on)? < day(&f.through)?
            || f.issued_on.as_str() > as_of
            || f.issued_on < auth.valid_from
            || f.issued_on > auth.valid_through
            || f.observations
                .iter()
                .any(|r| r.event.date() > f.through.as_str())
        {
            return Err(Error(
                "Check feed identity, sequence, period, coverage and issue date.",
            ));
        }
        Ok(f)
    }

    /// Each bundle can update any subset of sources once. An empty bundle
    /// is a clock tick. Discard the whole update on transport errors.
    pub fn monitor(
        &self,
        expected: &Expected,
        state: Option<&Checkpoint>,
        update: &Bundle,
        as_of: &str,
    ) -> Result<(Checkpoint, Outcome)> {
        let mut checks = self.checks(expected, &self.end)?;
        if day(as_of)? < day(&self.start)? || update.envelopes.len() > self.authorities.len() {
            return Err(Error(
                "Start at or after the period opening and send at most one frame per source.",
            ));
        }
        let mut latest = BTreeMap::new();
        if let Some(old) = state {
            if old.checksum != checksum(self, expected, &old.as_of, &old.latest)?
                || day(&old.as_of)? > day(as_of)?
                || old.latest.len() > self.authorities.len()
            {
                return Err(Error(
                    "Checkpoint damaged, scope changed or monitor clock moved backwards.",
                ));
            }
            for envelope in &old.latest {
                let f = self.frame(envelope, &old.as_of)?;
                if latest
                    .insert(envelope.source.as_str(), (envelope, f))
                    .is_some()
                {
                    return Err(Error("Duplicate checkpoint source."));
                }
            }
        }
        let mut seen = BTreeSet::new();
        let mut advanced = BTreeSet::new();
        for envelope in &update.envelopes {
            let source = envelope.source.as_str();
            if !seen.insert(source) {
                return Err(Error("Duplicate feed source."));
            }
            let next = self.frame(envelope, as_of)?;
            if let Some((prior, prev)) = latest.get(source) {
                if prior.payload == envelope.payload {
                    continue;
                }
                if prev.sequence.checked_add(1) != Some(next.sequence)
                    || next.through < prev.through
                    || next.issued_on < prev.issued_on
                {
                    return Err(Error(
                        "Feed gap, conflict or rollback. Replay the next signed snapshot.",
                    ));
                }
            } else if next.sequence != 1 {
                return Err(Error("Start each source at sequence 1."));
            }
            advanced.insert(source);
            latest.insert(source, (envelope, next));
        }
        let through = as_of.min(self.end.as_str());
        checks.retain(|_, (event, _)| event.date() <= through);
        let remaining = expected.events.len() - checks.len();
        let mut unexpected = BTreeSet::new();
        let mut sources = BTreeSet::new();
        let mut feeds = Vec::new();
        for auth in &self.authorities {
            let source = auth.id.as_str();
            let mut holds = Vec::new();
            let f = latest.get(source).map(|(_, f)| f);
            if let Some(frame) = f {
                if frame.through != through {
                    holds.push("behind");
                }
                if (day(as_of)? - day(&frame.issued_on)?).num_days()
                    > i64::from(self.maximum_age_days)
                {
                    holds.push("stale");
                }
                if as_of > auth.valid_through.as_str() {
                    holds.push("expired");
                }
                if holds.is_empty() {
                    self.compare(&frame.observations, source, &mut checks, &mut unexpected)?;
                    sources.insert(source.to_owned());
                } else {
                    // Stale frames must be structurally valid but cannot vote.
                    self.compare(
                        &frame.observations,
                        source,
                        &mut BTreeMap::new(),
                        &mut BTreeSet::new(),
                    )?;
                }
            } else {
                holds.push("missing");
            }
            feeds.push(Status {
                source: source.to_owned(),
                sequence: f.map(|v| v.sequence),
                through: f.map(|v| v.through.clone()),
                issued_on: f.map(|v| v.issued_on.clone()),
                advanced: advanced.contains(source),
                holds,
            });
        }
        let reconciliation = self.report(as_of, checks, sources, unexpected);
        let passed = reconciliation.passed && feeds.iter().all(|s| s.holds.is_empty());
        let latest: Vec<_> = latest.into_values().map(|(e, _)| e.clone()).collect();
        let checkpoint = Checkpoint {
            version: StateVersion::V1,
            checksum: checksum(self, expected, as_of, &latest)?,
            as_of: as_of.to_owned(),
            latest,
        };
        Ok((
            checkpoint,
            Outcome {
                through: through.to_owned(),
                remaining,
                passed,
                complete: passed && through == self.end,
                feeds,
                reconciliation,
            },
        ))
    }
}
