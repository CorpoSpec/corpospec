# Review workforce entry

A hire can have a signed contract and a payslip while a required rehearsal
is still outstanding. Check the appointment and its tasks as of a particular
day. The report reads the current checkout without issuing payments, changing
access, opening receipts or contacting providers.

```sh
corpospec report workforce . --corpospec-dir examples/acme --as-of 2026-01-26
corpospec report workforce . --corpospec-dir examples/acme --as-of 2026-02-13 --check
corpospec-report workforce . --corpospec-dir examples/acme --as-of 2026-04-07 --entity entity/acme-eu-gmbh --json --check
```

## Two appointments

The [platform appointment](../../examples/acme/people/hiring/entries/platform-operations.yaml)
fills the single [requisition](../../examples/acme/people/hiring/reqs/platform-operations.yaml)
seat. A November authorization precedes the January 8 signature. The
[assignment](../../examples/acme/people/assignments/platform-operations.yaml)
starts January 15. The [plan](../../examples/acme/people/onboarding/platform-operations.yaml)
requires equipment, sandbox access, a restore and a release rehearsal. The
restore was due January 25 and recorded complete January 27. The final
rehearsal finished February 13.

The [Berlin appointment](../../examples/acme/people/hiring/entries/berlin-pilot.yaml)
is a direct hire for [fixed-term work](../../examples/acme/people/contracts/berlin-pilot.yaml).
The subsidiary allocates all 32 contracted hours to the assignment. Its
[plan](../../examples/acme/people/onboarding/berlin-pilot.yaml) requires two
tasks and offers an optional introduction.

| Review day in 2026 | Active assignments ready | Result across both employers |
| --- | ---: | --- |
| January 8 | 0 of 0 | Signed, start pending. Empty active scope fails. |
| January 25 | 0 of 1 | Restore due today |
| January 26 | 0 of 1 | Restore overdue by one calendar day |
| January 27 | 0 of 1 | Restore completed two days late. Release rehearsal pending. |
| February 13 | 1 of 1 | All four tasks complete |
| April 1 | 1 of 2 | Sample import pending in Berlin |
| April 7 | 2 of 2 | Both initial assignments ready |
| September 30 | 2 of 2 | Last day of the Berlin contract |
| October 1 | 1 of 1 | Berlin assignment ended. Reviewing only Berlin now fails. |

## Add an appointment

Put one `workforce-entry` in `people/hiring/entries/<key>.yaml` and use the
path without its extension as the ID. Existing standalone employment records
remain valid without entries. Use `corpospec schema show workforce-entry`
to inspect the fields.

1. Choose `route: requisition` and identify the posting and a one-based
   `seat` no greater than its headcount. Sign during the posting window.
   A direct appointment uses `route: direct`, `seat: 1` and no requisition.
   A direct appointment cannot close a filled posting.
2. Record `approved_on`, `approved_by` and `funding_ref`. The authorization
   must precede or coincide with signature. A position is unique by employer,
   funding reference and seat. One authorization may cover several numbered
   seats. Give each direct hire a distinct authorization reference. An
   approver can belong to a group office. The directory must show service
   on the approval day.
3. Link the signed `contract`, initial `assignment` and `plan`. Both employment
   records must agree on employer, person, role and start date. Use each
   contract and assignment once. A plan with no listed roles covers the
   employer. Otherwise the role must be listed. Keep the revision effective
   at hire when issuing new plans.
4. Record executed `tasks` using the plan keys. Offsets count calendar days
   from the hire date. Zero means the first day. Negative offsets support
   pre-start checks. Supply an owner and the calculated due date. A completed
   task also requires a date between signature and the last assignment day,
   a person serving on that date and an `evidence_ref`. Omitted, blocked
   and skipped mandatory tasks stay outstanding. Optional tasks do not
   determine readiness.
5. Classify the personal data in the appointment with `pii_class`. The
   links to individual workers and approvers exclude `none`. Use short,
   opaque `evidence/…` references for funding and task receipts.
   Keep the actual evidence in a restricted system.

### One reference per completed task

Each recorded completion needs its own reference across all appointments,
including optional tasks. A signed checklist may cover multiple tasks.
Identify the individual rows in the evidence register, for example
`evidence/hire-27/checklist/sandbox` and `evidence/hire-27/checklist/restore`.
Use a distinct reference for each person who completed the same exercise.

Keep the contract's `signed_documents`, seat funding, pay statements and
task receipts separate. A multi-seat funding approval can still cover
several numbered seats. Validation compares exact references throughout
the checkout, even outside the review date and employer filter. The software
never opens the checklist. It cannot detect two names for one receipt,
authenticate signatures, confirm available funds or establish staff competence.

## Read the result

Dates include both endpoints. A successor contract takes over on its first
day. The report omits unsigned future appointments and withholds completion
dates beyond the review day. It uses today's checkout, so a corrected task
can change past results. To reproduce what was recorded at the time, retain
the corresponding checkout.

Use `--entity` to select an employer by canonical ID or extensionless record
path. An invalid checkout blocks the report even if the invalid record falls
outside the selected scope. The optional `--check` writes the review first
and exits unsuccessfully unless all of the following hold.

- At least one linked initial assignment is currently in service.
- Every active entry has mandatory tasks and all are complete. An open task
  with a future deadline is pending. Late completion restores readiness and
  preserves the delay.
- Every current signed employment contract in scope has a current linked
  assignment. Every requisition marked filled at its closing date has entries
  for its headcount. When a filled requisition lacks a closing date, it is
  checked from its opening day.

The check cannot detect an omitted hire if all underlying records were also
omitted. It evaluates the selected plan, without granting production access
or certifying separate training obligations. A replacement assignment or
contract may need a fresh review. For Rust consumers,
`corpospec_validate::layers::workforce_entry::review` takes the complete
validated inventory. Reports accept up to 50,000 registered records and
100,000 expanded plan tasks.

Use [training coverage](TRAINING.md) to check dated module completions
and renewals separately, including the days on which staff taught a class.

## Private outputs

The CLI returns operational IDs, mandatory task keys, dates and counts.
Choose neutral IDs. Avoid personally identifying details in identifiers
and task keys. The new data-room summary groups starts by employer and
omits individual identifiers, task keys, notes and receipt locations.
With a period filter, only hires starting in that period contribute and
only completions through period end count. Without a filter it includes
all recorded starts and completions. Other data-room sections can include
individual assignment details. Restrict access to all these reports.

## Review offline

Add `--html review.html` to either command. Use a fresh file in a private
directory. A valid snapshot is written even when `--check` reports a gap.
The file contains the same private identifiers and dates as the JSON review.

Use **Open requirements** for active appointments with outstanding tasks
or missing requirements. **Late tasks** also includes tasks completed after
their due date. The exact task key identifies the row in the onboarding plan.

The counters always cover the selected scope. Filters only change the
visible cards. Printing includes the whole review. No network is needed.
