# Replay a booked service

Three invoices at [Tidepool Swim](../../examples/swim/) cover 11 places.
Each place includes six visits. A duplicate place number stopped admission
on April 18. By May 9 the school still owed six junior visits. On May 16
the replacement brought the total to 12 delivered sessions. Personal
absences account for the difference between 66 delivered visits and 64
attendances.

```sh
corpospec report sessions . --corpospec-dir examples/swim --as-of 2026-05-09
corpospec report sessions . --corpospec-dir examples/swim --as-of 2026-05-18 --check
corpospec-report sessions . --corpospec-dir examples/swim --as-of 2026-05-18 --json
```

| Series | Booked places | Delivered visits | Attended | Absent |
| --- | ---: | ---: | ---: | ---: |
| [Adult](../../examples/swim/operations/service-series/spring-adult.yaml) | 5 | 30 | 29 | 1 |
| [Junior](../../examples/swim/operations/service-series/spring-junior.yaml) | 6 | 36 | 35 | 1 |
| Total | 11 | 66 | 64 | 2 |

The [term review](../../examples/swim/knowledge/meetings/2026-05-18-term-close.yaml)
records these totals. The [incident](../../examples/swim/operations/incidents/2026-04-18-roster.yaml)
records the postponement and replacement. The daily absence distribution,
booking and rescheduling dates, register references and UTC offsets are
synthetic details. No attendance is attributed to a payer or individual.

## Model a fixed group

Use one [service-series](../../schemas/service-series.schema.json) record
per fixed group in `operations/service-series/`. A workshop, shared facility
or scheduled advice programme can use the same structure. A single appointment
can use one place and one visit.

- Identify the owner, product, exclusive location and booking date. Record
  capacity per session and visits per booked place. Optional `limits` bind
  both numbers to distinct, named, exact hard limits on a pricing plan in
  force at booking. The operator chooses which dimensions apply.
- Allocate each invoice line at most once using its customer, issued invoice
  and one-based line number. The quantity must be a positive whole number of
  places. The invoice must name the same owner and product.
  Exclude drafts, credit-noted invoices and invoices with a
  negative net or gross total. The selected line must have a nonnegative
  price and net amount. Free and unpaid places are valid.
  An optional execution must deliver the entire matching order line at the
  selected invoice position, even when two lines have the same product and
  quantity. Having a booking or an invoice alone establishes no delivery,
  attendance or payment.
- Give each session a unique positive key, scheduling date, operator and
  RFC 3339 start and end with known offsets. The end is exclusive. One
  operator and one location can each serve only one session at a time.
  Use separate locations for separate resources. The calendar resolves
  aliases and compares instants across offsets. Recorded service dates
  apply even when the operator has no stated employer. When supplied,
  the employer must match the series. A planned hire can have a booking.
  Actual delivery requires a serving operator.
- Record a cancellation with dated evidence and an optional incident.
  A cancellation frees the slot before new reservations on that day.
  Later cancellation cannot excuse an earlier overlapping reservation.
  A replacement names a cancelled key, has a higher key and is scheduled
  no earlier than cancellation. Only one direct successor may claim it.
  The successor can in turn be cancelled. There is no second charge or
  extra visit in the calculation.
- For delivery, give the recording date, a distinct register reference,
  anonymous positions `1..N` once each and an aggregate attendance count
  from zero to N. N is the number of booked places, including absences.
  Position numbers do not identify people or indicate who attended. An empty
  outcome leaves delivery open. A cancellation and delivery cannot coexist.

## Read the result

Dates use UTC days. The report includes bookings and scheduled sessions
known by the inclusive cutoff. A later cancellation or register does not
appear early. An elapsed slot without its recorded result awaits evidence.
Totals distinguish promised visits, visits offered in delivered sessions,
attendance and capacity. Divide attendance by delivered visits only when
that denominator is positive. For Swim the final fraction is 64/66, or
97.0% at one decimal place.

Use `--entity` for one legal entity by ID or extensionless record path.
Validation checks the entire stable checkout, including later dates and
other entities. `--check` prints the report and exits 1 if there are no
series in scope or any booked visits still due. Invalid inputs produce no
report. The Rust API is `corpospec_report::sessions::Report::review`.
The private data-room appendix also shows billing links and individual
session outcomes. A period selection includes booking details in their
own period, and sessions by end date or recorded outcome. It withholds
later outcomes and undated aggregate execution links.

This review replays the supplied dated entries. It cannot reconstruct
edits to earlier records, find omitted groups, prove attendance, verify
staff credentials or establish whether a credit is owed. Check the scope
separately with `report pillars --check`. The current model covers a fixed,
invoiced group. Changing enrolment, split invoices for one place, concurrent
operators on the same slot and cash adjustments need separate evidence.

## Review offline

Add `--html review.html` to either command. Use a fresh file in a private
directory. A valid snapshot is written even when `--check` reports a gap.
The file contains the same private identifiers and dates as the JSON review.

Use **Visits owed** to find series that still need service. **Cancellations**
keeps replaced sessions visible so the original slot, replacement and attendance
can be reviewed together. Times retain each session's recorded offset.

The counters always cover the selected scope. Filters only change the
visible cards. Printing includes the whole review. No network is needed.

Use the [training review](TRAINING.md) to check recorded qualifications
against the requirements in force on each operator's work days.
