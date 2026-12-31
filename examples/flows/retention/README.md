# Swim's withdrawal receipt

On 10 April 2026 Swim [confirmed removal of a progress image](../../swim/privacy/subject-requests/erase-progress-copy.yaml).
The separate [acknowledgement batch](../../swim/privacy/retention-actions/withdrawal-evidence.yaml)
remains pending on 1 June. Its [internal schedule](../../swim/privacy/retention/withdrawal-evidence.yaml)
covers the [permission ledger](../../swim/legal/security/assets/permission-ledger.yaml)
and calls for secure wipe twelve calendar months after withdrawal.

[This simulation](withdrawal-evidence.yaml) extends just that batch in a temporary
copy. It assumes the same schedule remains in use after its 12 January 2027
review date. It supplies no review decision. The three evidence references are
synthetic, content-free locators. Nothing contacts a provider or deletes data.

| End of day | Observed state | Days after deadline | Unheld days | Operational check |
| --- | --- | ---: | ---: | --- |
| 2026-04-09 | No triggered actions | — | — | Needs review |
| 2026-06-01 | Pending | 0 | 0 | Pass |
| 2027-04-08 | Held for review | 0 | 0 | Pass |
| 2027-04-10 | Held on nominal deadline | 0 | 0 | Pass |
| 2027-04-12 | Held | 2 | 0 | Pass |
| 2027-04-13 | Released and due | 3 | 0 | Needs review |
| 2027-04-14 | Secure wipe recorded | 4 | 1 | Needs review |

Placement includes the placement day. Release ends the hold at the start of
the release day. Count elapsed days from the deadline inclusive to the earlier
of completion and the cutoff exclusive. Subtract the union of hold intervals
within that window. In this example the hold covers 10–12 April. Recording
completion on 13 April would have left zero unheld days. Recording it on
14 April preserves one unheld day in every subsequent review.

## Replay

From the repository root, build both CLIs and run the [scenario checks](../../../scripts/check_retention.py).
The script compares the full timeline with copies containing only the events
visible on each earlier date. It also checks typed links and rejects malformed
evidence, timing, asset and disposition changes.

```sh
cargo build --locked -p corpospec-cli -p corpospec-report
python3 scripts/check_retention.py
```

To inspect individual days, run the baseline in place and the simulation on a copy.

```sh
bin="${CARGO_TARGET_DIR:-target}/debug"
"$bin/corpospec" report retention . --corpospec-dir examples/swim --as-of 2026-06-01 --check

sandbox=$(mktemp -d)
cp -R examples/swim "$sandbox/swim"
cp examples/flows/retention/withdrawal-evidence.yaml "$sandbox/swim/privacy/retention-actions/withdrawal-evidence.yaml"
"$bin/corpospec" report retention "$sandbox" --corpospec-dir swim --as-of 2027-04-12 --format json --check
"$bin/corpospec-report" retention "$sandbox" --corpospec-dir swim --as-of 2027-04-14 --json --html review.html
```

Open `review.html` offline to review the elapsed intervals, filter actions or
print a copy with the source record identifiers. Printing includes all actions
in the export, including those hidden by search. Use a new filename for each
review. Keep the report private. A failed operational check still writes the
review so that the reason is visible.

## Interpretation

Both CLIs use `corpospec_report::retention::Report::review(root, directory, as_of, entity)`.
Use `--entity` for one legal entity, identified by local ID or extensionless record
path. The report includes actions from their trigger date, masks future releases
and completions, and leaves each nominal deadline unchanged. It omits batch
identifiers, hold reasons, evidence locators, consent references and performers.
Treat the output as private because record IDs can still identify people.

The SDK's `enforce()` and the CLI's `--check` require at least one triggered
action, no outstanding due actions and zero elapsed unheld days on every
included action. A later hold cannot erase an earlier gap. The CLI prints the
report and returns exit code 1 on a failed check. Without the flag inspect
`passed` in the output.

Use a stable checkout. The report validates the entire supplied company before
selecting dated events, so invalid future evidence prevents even an earlier
report. It cannot reconstruct missing files or prior policy revisions.
A pass measures the recorded operational timeline only. It does not certify
compliance, authenticate evidence or confirm disposal.
