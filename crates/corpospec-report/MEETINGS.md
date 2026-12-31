# Follow up on meetings

[ACME’s April 29 review](../../examples/acme/knowledge/meetings/2026-04-29-run-creation.yaml)
has three actions. The next day, the minutes were approved and one action
was completed. Two actions remained open. Review that day with either CLI.

```sh
corpospec report meetings . --corpospec-dir examples/acme \
  --as-of 2026-04-30 --entity entity/company --check --format json

corpospec-report meetings . --corpospec-dir examples/acme \
  --as-of 2026-04-30 --entity entity/acme-corp --check --json
```

The two selectors refer to the same entity by file stem and ID. A local
filename such as `entity/company.yaml` works too. Omit `--entity` for all
entities. The unified command also accepts `--format yaml`. Both print
text by default.

## Read the result

- `--as-of` includes the stated calendar day. A meeting enters the report on
  `held_on`. An approval or completion enters on its recorded date. The
  report hides later approvals and completions. A deadline can be in the
  future. The current checkout supplies undated labels, owners and votes.
  Use an earlier checkout to reconstruct edits.
- `open` is the sum of `upcoming`, `due` and `overdue`. An item becomes
  overdue the day after its deadline. A dated completion closes it, even
  when late. The `late` count is included in `completed`. A claim of
  completion without a date stays open and prompts review.
- For open items the [procedure roster](READINESS.md) checks current
  service for the meeting entity. An unconfirmed owner calls for a
  handoff check. Owners need not have attended. Closed items have
  `owner_in_service: null`. A completion date cannot identify who did the work.
- The report numbers entities by first appearance and meetings by date,
  breaking ties by local filename. Action and motion numbers follow source
  order within each meeting. These numbers apply only to this result.
  Names, local paths, IDs, title, agenda, motion text, action descriptions
  and evidence references are withheld. Keep the output private because
  dates and small counts may still identify a meeting.

Try the [Fieldwork board meeting](../../examples/fieldwork/knowledge/meetings/2026-04-award-review.yaml)
on April 15 and 16. The first deadline moves from due to overdue. Neither
review has a dated minutes approval. Compare the [Swim register](../../examples/swim/knowledge/meetings/)
on May 17, 18 and 20. The second meeting appears on May 18 with its action
open. On May 20 both recorded actions are complete.

## Compare a vote

[Forge](../../examples/forge/knowledge/meetings/2026-03-26-release.yaml)
records four attendees, three voting units and a motion totaling three
units. The fourth attendee has an explicit weight of zero. ACME records
three attendees and three votes but supplies no weights. The comparison
therefore reports `unknown_weights`.

```sh
corpospec report meetings . --corpospec-dir examples/forge --as-of 2026-07-03
```

Each motion's `cast` sums votes for, votes against and abstentions. Each
motion is compared independently. The report never adds votes across
motions. Missing weights leave the relevant sum unknown. Recorded zero
weights count as zero. The report uses the parsed number's shortest
decimal form with up to nine fractional places and a coefficient at most
9,007,199,254,740,991. It adds integer billionths and emits decimal strings.

The complete list, including absentees, sets an upper bound when each
weight is recorded. A tally above this bound contradicts the record.
When the tally exceeds the known weight present but could include a proxy,
`check_proxy` calls for review. The schema contains no proxy authorization
or rule for quorum. The SDK's `MeetingRecord::quorum_met` only compares
present weight against a positive caller-supplied threshold. It returns
false for incomplete weights. Validate the company first to detect aliases.

A passed motion is compared with more votes for than against, and a failed
motion with at least as many against as for. Abstentions count toward the
total only. Divergence prompts a check of the actual decision rule. Deferred
and withdrawn items have no majority comparison. The report preserves the
declared outcome in all cases. Minutes approval, voting authority and
execution of an action are separate questions. This review establishes
neither authority nor legal effect.

## Use the operational check

Both CLIs print a valid report before enforcing `--check`. The check needs
at least one held meeting, dated minutes approval for each meeting, and
attendance by the named chair except for written consent. It fails on
overdue work, undated completions, unconfirmed open owners, votes without
a participation list, unresolved representation or a majority discrepancy.
Upcoming and due items can pass. Late completions remain visible. Missing
weights alone do not fail this follow-up check. No command reads the
minutes or recording.

Company validation runs before filtering and stops invalid input before
projection. Keep each action on its originating meeting. Action deadlines,
completion, minutes approval and retention cannot predate that meeting.
Separate actions and motions need distinct IDs within their respective
lists. Attendees must be unique after resolving aliases. Use a single
entry per person, including anyone with several roles. A record marked
incomplete cannot carry a completion date.

## Rust SDK

```rust
use corpospec_report::meetings::Report;
use std::path::Path;

fn follow_up() -> anyhow::Result<()> {
    let report = Report::review(
        Path::new("."), "examples/acme", "2026-04-30", Some("entity/company"),
    )?;
    assert_eq!(report.actions.open, 2);
    report.enforce()
}
```

Review a stable checkout. One selection supports up to 4,096 meetings and
65,536 combined attendance, action and motion rows.
