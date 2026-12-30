# Continuous event reconciliation

A live system can change yesterday's payment after the first review. Keep
an expected inventory and an independently administered [trust policy](EVIDENCE.md)
for the monitoring window. Deliver signed, cumulative snapshots from each
source. The CLI verifies the latest view of the period on every update,
including when only one provider changes its records.

## Reproduce a correction

Use the public, synthetic Creator ACME campaign. It has a delivery and a
payment. No private signing keys are needed to replay the snapshots.

```sh
d=examples/flows/group-close
work=$(mktemp -d)
review() {
  corpospec monitor examples/flows/close/creator-events.json \
    --policy "$d/trust.json" --state "$work/state" "$@"
}
review --as-of 2026-10-14 --initialize --update "$d/initial.json"
review --as-of 2026-10-14 --update "$d/revised.json"       # expected exit 1
review --as-of 2026-10-14 --tick                          # still held
review --as-of 2026-10-14 --update "$d/corrected.json"
review --as-of 2026-10-22 --tick                          # stale, exit 1
```

Both sources initially confirm 1,850,000 USD cents. The counterparty then
reports one cent less. Only the payment is disputed. The next revision
resolves the difference. Eight days later both reports exceed the policy's
seven-day age limit. Keep historical replays separate from live checkpoints.

## Connect a source

1. Define a `corpospec.events/v1` inventory for the whole period. Use the
   `--events` export from [ownership](OWNERSHIP.md) or [adjustments](ADJUSTMENTS.md)
   to monitor a passing book's original cash movements. Add expected deliveries
   or other activity from the operational system if relevant. Supply a matching
   `corpospec.trust/v1` policy with the same book and dates. Verify control of
   the sources and keys out of band.
2. Inspect `corpospec monitor --schema frame` for the signed UTF-8 JSON
   object and `corpospec monitor --schema update` for transport. Each
   `corpospec.feed/v1` frame names `source`, `book`, `start`, `end`,
   `sequence`, `through`, `issued_on` and `observations`. Use the original
   period end even in an interim run. A provider should finish fetching
   all pages and validating its coverage before signing. Send one external
   reference and a fully specified event per observed record. Include
   unexpected observations even if the operator has no matching expectation.
3. Each provider signs the exact frame bytes with its own Ed25519 key.
   Enclose the unchanged payload string, `source` and hexadecimal
   `signature_hex` in a `corpospec.evidence/v1` bundle. Send at most one
   envelope per source per bundle. Start each source at 1 and increment
   by one for every correction or refresh. Repeat the last exact payload
   for retries. Missing, conflicting or decreasing sequence numbers, backward
   coverage or issue dates, invalid signatures and out-of-scope events reject
   the update as a unit. Never skip over an error. Recover from the last
   committed checkpoint and replay the missing revisions in order.
4. Send one compact JSON bundle per line on stdin. Each output JSON line
   is flushed after persistence. Omit `--as-of` for live UTC dates.
   Send explicit heartbeats with an empty `envelopes` array, or let an idle
   live pipe trigger a freshness check every 60 seconds. This is day-level
   coverage. A provider outage within a day can require a separate transport
   alarm. A disconnected producer ends the stream. Supervise it and alert on
   unexpected termination. On restart omit `--initialize`.

```sh
corpospec monitor events.json --policy trust.json --state /private/book.state \
  --initialize --update - --format json
```

The Rust API is [`Policy::monitor`](src/evidence/monitor.rs) with feature
`evidence`. It returns a new checkpoint and the current outcome. A valid
hold must advance the checkpoint so an older pass cannot erase a dispute.
A stream exits nonzero if any result was held. Malformed input stops it.
Capture individual outcomes and provider acknowledgements for audit and
recovery. A failed stdout write may follow a committed update.

## Read the outcome

- `through` is the earlier of the review date and the end of the period.
  Only events due by that date are checked. `remaining` counts later events.
- `feeds` lists each cursor, whether it advanced, and missing, behind, stale
  or expired sources. Every authority must be current. Only current sources
  contribute votes. The nested `reconciliation` describes those votes.
- Use top-level `passed` for a current review. It requires current feeds,
  sufficient independent agreement per due event, no contradictions and
  no unexpected events. A new snapshot replaces that provider's observations
  in full. It may withdraw a vote. `complete` additionally requires the entire
  period to be covered. Neither flag approves a payment or journal.

## Storage and recovery

Use a private directory controlled by a single operator and a local
filesystem with hard links and atomic rename. The CLI exclusively creates
a sibling `.lock` and writes a synced `.next` file before publication.
It creates a new checkpoint without overwriting, then replaces it on
subsequent commits. On Unix it uses mode 0600 and syncs the directory.
After interruption, stop competing writers, verify the last committed
checkpoint and quarantine any stale staging file and lock before replay.
Do not promote an incomplete staging file.

The checkpoint contains the latest signed payloads, including sensitive
provider references. Its checksum binds the exact policy, expected events,
clock and snapshots. Keep reliable backups, a separate audit history and
an external latest-cursor record. A local checksum cannot prevent a storage
administrator from rolling back the entire file. Use a separate approved
window for policy changes, expectation changes and key rotation. The CLI
limits JSON inputs and individual stream lines to 16 MiB, each signed frame
to 4 MiB and the checkpoint to 64 MiB. See [event limits](EVIDENCE.md)
for the entity, authority and observation bounds.
