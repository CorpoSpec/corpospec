# Publication, knowledge, retention and impact records

These six collections are independent. Choose the ones that describe the
business. Each record has an entity and an ID equal to its file path without
the YAML extension. Paths below start at the company data directory.

| Collection | Schema | Example |
| --- | --- | --- |
| `brand/uses/` | `brand-use` | [US launch wordmark](../../examples/acme/brand/uses/launch-wordmark.yaml) |
| `creator/outlets/` | `publication-outlet` | [Email outlet](../../examples/creator-acme/creator/outlets/course-letter.yaml) |
| `creator/publications/` | `publication` | [First issue](../../examples/creator-acme/creator/publications/week-one.yaml) |
| `knowledge/terms/` | `knowledge-term` | [Annual recurring revenue](../../examples/acme/knowledge/terms/annual-recurring-revenue.yaml) |
| `privacy/retention-actions/` | `retention-action` | [Withdrawal evidence](../../examples/swim/privacy/retention-actions/withdrawal-evidence.yaml) |
| `sustainability/observations/` | `impact-observation` | [Planted area](../../examples/fieldwork/sustainability/observations/planted-area.yaml) |

Run the validator from the repository root with
`corpospec-validate validate . --corpospec-dir examples/creator-acme`.
The schema checks shape. Typed references resolve to registered records.
Evidence marked as an opaque artefact can stay in a restricted store. The
validator does not retrieve it, verify its contents or perform any operation
on the source system.

## Release an issue

1. Register the outlet and its operator. A creator business can start with
   its own outlet before it has revenue. Existing tenants may still use the
   legacy channel and revenue-stream combination, which is checked across
   the tenant. An outlet belongs to one entity and only qualifies that entity.
2. Record a permission for each controlled asset revision. Link a portfolio,
   catalogue, campaign, contract or IP registration when applicable. An
   asset named against a catalogue must match exactly one slug. Record
   approval evidence and scope separately for each medium.
3. Record a publication for each placement. An undated record is a draft.
   The validator uses the actual release date when present and otherwise
   the scheduled date. Both outlet and permission must cover that day.
   The named medium and operator must match. A restricted permission needs
   explicit outlet territories within its scope. Approval and end dates are
   inclusive. Withdrawal takes effect at the start of its date.
4. Add only observed aggregate measurements. Keep the quantity unit stable
   and use one observation per metric and period. In the example the
   release moved from June 1 to June 2. Changing the permission's end date
   to June 1 produces a validation error even though the plan was in range.

These checks concern the placement at release. Continuing display rights,
contract interpretation and unlinked assets require separate review. Links
to sponsorships, invoices and revenue streams identify business context.
They do not recognise revenue or establish payment.

## Define a term once per context

Use the term, its aliases, language, entity and context to distinguish
meanings. Matching trims whitespace and lowercases labels, language and
context. A definition can cite operational procedures, metrics, training or
meeting records. Its retirement date is the first day a replacement may
use the same label. A review date is a reminder and does not retire a term.

## Track a retention decision

The example tracks evidence of withdrawal separately from the photograph.
Its schedule covers the permission ledger and points to the processing
record. The trigger must match the linked consent withdrawal. The nominal
deadline is twelve calendar months later. Month addition clamps to the last
valid day, so one month from 31 January 2028 ends on 29 February.

Use a distinct opaque batch token per asset and schedule. A hold records
a reason, placement day and evidence. Release requires a date and evidence.
Holds leave the nominal deadline unchanged and block completion through the
day before release. Completion records the actual date, actor, disposition
and evidence. It must respect the schedule and all holds. Indefinite
schedules cannot produce dated actions. Validation does not erase data,
infer legal authority, or confirm that every affected batch was recorded.

## Compare an impact measurement

A quantity has integer `units`, decimal `scale` and a named `unit`.
The fieldwork observation records 60 at scale 1, which is six acres.
`ImpactObservation::target_met()` compares integers across scales without
floating-point rounding. A missed target is a valid measurement. The
comparison does not assert that the result was attained before the deadline.
A baseline must cover an earlier period for the same entity, indicator,
boundary and unit. A linked disclosure must cover the observation period.

For existing emissions inventories the validator requires nonnegative gross
activity, factors and tonnes. It checks the method on
Scope 2 lines, category on Scope 3 lines and reported tonnes against
activity times kilograms per unit divided by 1,000. It allows half a gram
of rounding plus binary floating-point error. `scope2_total(method)`
distinguishes missing data from zero. The existing
`total_tco2e_scope(Scope2)` selects the location basis if present, otherwise
the market basis. The two estimates are never added.
