# corpospec-report

Use [population comparisons](../../examples/flows/population/) to check exact keys, values
and per-group counts across all registered types. Run `corpospec-report population --schema`
for the plan format or call `population::review` with a private plan and required scope.
Use `report.enforce()?` for a blocking check.

The optional `close` feature adds an offline [group close](../corpospec-ontology/CONSOLIDATION.md)
report. Use `corpospec close --html <new.html>` with the linked programs, book,
policy, evidence and reference date, or pass an evaluated report to `close::html`.
Review the control results, individual confirmations and disputes, translations,
eliminations, financing schedule and expansion scenarios without a network connection.

PDF briefing generator for
[CorpoSpec](https://corpospec.com) Company as Code repositories.

Loads a `.corpospec/` tree into a typed `CompanyData` aggregate, then
renders a multi-section briefing via [Typst](https://typst.app)
templates. Sections cover the entity profile, people, product, market,
financials, governance, brand, legal, integrations, cap table, plus
data-room appendices.

## CLI

```bash
corpospec-report generate <root>             # produce company-briefing.pdf
corpospec-report coverage <root>             # verify schema → model field coverage
```

For a complete field inventory and an interactive HTML view, see
[lifecycle reviews](LIFECYCLE.md). Run `corpospec-report fields . --json`
for documented fields and `corpospec-report fields . --sources --json`
for a private list of local keys and files.

Use the [private field register](REGISTER.md) to review exactly what is
summarized, counted or withheld. For example, `corpospec-report register .
--corpospec-dir examples/acme --schema incident --html incident.html` separates
one incident from two corrective actions and omits the names of the owners.
Choose the separate `field-register` PDF section for a minimized template input.

### Select a period and sections

From the workspace root, generate a January investor update with three sections.

```bash
corpospec-report generate examples --corpospec-dir acme --profile monthly-update \
  --period 2026-01 --sections financial-highlights,key-metrics,okr-progress \
  --output january.pdf
```

The profiles are `founder-briefing`, `monthly-update`, `board-pack` and
`data-room`. Use `--section-order` to move selected sections to the front.
Each ID must be unique. Ordinary reports retain the primary entity's
identity. Their custom templates receive a reporting aggregate. Review
their contents before sharing. The separate field register has no cover
and only receives its reduced projection.

- `YYYY`, `YYYY-QN` and `YYYY-MM` select inclusive calendar windows.
  Financial statements and sustainability periods must fit entirely inside.
  Decisions, resolutions, meetings, incidents, changes and releases use the
  event date. Overlapping objectives keep their original dates and latest
  progress. Other registers describe current state.
- The summary uses the primary entity's latest actual by closing date, then
  its model if no actual exists. Forecasts remain labelled separately.
  When no statements exist, local bank rows are counted by currency and
  value date. These counts cannot establish a balance or completeness.
- Optional company snapshots in `metrics/snapshots/*.yaml` use a local
  convention. Supply a metric definition reference in `metric`, an ISO
  `date`, a finite numeric `value` and optionally an inclusive `as_of` date.
  Alternatively use a monthly batch with `period` (YYYY-MM), `recorded_at`
  (an ISO date within the month) and a `values` array of `metric` and
  `value` pairs. A null batch value represents a missing reading. Zero counts.
  The latest complete reading per metric uses the supplied unit, such as
  `EUR` or `kg`. An omitted unit falls back to the definition's unit family.
  Summary tables label free-form units as `custom` and preserve the recorded
  quantity without conversion. Incompatible units stop the report.
  A metric with a declared calculation requires an observation with evidence.
  A null batch row can still mark that metric as unavailable.
  Duplicate readings on a closing date are ambiguous and stop generation.
- Progress is `(current − start) / (target − start)`. A missing or
  unchanged baseline has no progress percentage.

### Read observations alongside snapshots

```sh
corpospec-report generate examples --corpospec-dir relay --profile monthly-update \
  --period 2026-05 --sections key-metrics --output may.pdf
```

Relay reports USD 12,000 in captures for May and records that measurement
on June 3. The May PDF shows both dates. A period selects observations
whose entire measurement interval fits inside it. The report can therefore
include later evidence and does not reconstruct what was known at month end.
Snapshots remain a separate summary. The report never adds the two sources.

For a single entity, unsegmented observations retain their recorded scale
and currency or unit. A scoped count shows how many observations share the
same metric, interval and recording date. It keeps values and identifiers
private for dimensions, multiple entities and custom unit labels. For
example, Relay has two scoped booking records for May. Inspect the
confidential data-room appendix to review their values and evidence.
“Outside window” means a reading exists but no complete interval fits.
“No reading on file” means the checkout has no reading for that definition.

## Confirm local measurements

```sh
dir=examples/flows/confirmations/fieldwork
corpospec-report confirmations . --corpospec-dir examples/fieldwork \
  --plan examples/flows/measures/fieldwork.json --as-of 2026-04-07 \
  --policy "$dir/policy.json" --evidence "$dir/evidence.json" --check
```

[Confirmations](../../examples/flows/confirmations/README.md) compare exact
metric and impact records with signed observations. The default
`confirmations` feature includes the offline verifier. The example uses
synthetic statements and public keys for testing only.

## Review recurring service

```sh
corpospec-report subscriptions . --corpospec-dir examples/acme --from 2026-03-01 --as-of 2026-03-31 --known-on 2026-04-01 --check
```

[Subscription history](SUBSCRIPTIONS.md) separates closing commitments
by currency, dated access, activity readings and billed intervals.

## Check invoice collections and payments

[Review invoice cash](COLLECTIONS.md) by entity and currency. ACME's three
receipts have a February 27 value date and a March 2 booking date.

```sh
corpospec-report collections . --corpospec-dir examples/acme --as-of 2026-03-02 --check --json
```

## Review a disclosure

[Fieldwork’s draft](DISCLOSURE.md) covers 1.20 tonnes CO2e from three activities.
Check its scope coverage and compare the March field shifts with the April 9 record.

```sh
corpospec-report disclosure . --corpospec-dir examples/fieldwork --as-of 2026-04-09 \
  --sum-impact metrics/observations/volunteer-hours-march --check --json
```

## Review the operating model

Use `corpospec-report pillars . --corpospec-dir examples/forge --require-link customer-return=trade-order --html supply.html`
to require an original order on every customer return. A direct requirement
also checks the chosen model and the complete reference audit. Explore
connections by source and destination pillar. Exclude shared entity, person
or role records to see where two processes depend on a common directory.
In a mixed collection, [select by enum or boolean](../../PILLARS.md#require-a-link-for-one-kind-of-record).
For example, `--require-link 'trade-order[side=sell].party=customer'` checks
both sales at Harbor Roast and excludes the purchase. The report shows the
selection, counts and missing classifications. A selection cannot be empty.

[Measure plans](MEASURES.md) trace business outcomes through dated evidence,
assumptions and exact calculations. For example, check a restoration target
against the measured area and the cost of the work.

```sh
corpospec-report measures . --corpospec-dir examples/fieldwork --plan examples/flows/measures/fieldwork.json --check --html area.html
```

Use `corpospec-report pillars . --json` to compare all fifteen pillars with
the [company model](../../PILLARS.md). Add `--check` to enforce the company’s
chosen requirements. Use `--html review.html` to save a local review without
record values, owner names or source paths. The data-room PDF includes operating
records with their values. Treat that PDF as confidential.

### Read the private registers

```sh
corpospec-report generate examples --corpospec-dir creator-acme --profile data-room \
  --sections operating-records --period 2026-10 --output october.pdf
```

Only the data-room profile can include `operating-records`. Its register summaries
cover product settings and milestones, brand guidance, declared privacy and
control status, board appointments and account registers across entities.
Undated settings describe the current checkout. The report selects milestones
by their date and sponsorships by their complete agreement period. An instant
covers one day. Board terms and accounts appear if their recorded intervals
overlap the requested window, including either boundary. An omitted end date
leaves the recorded interval open.

The private appendix shows German incorporation filing references on the
registration date and direct ownership references on the inclusion date.
The [survey response rate](../corpospec-types/COMMERCE.md#survey-participation)
appears here as a whole-survey percentage without the survey reference,
respondents or cohort results. General metric sections omit that reading
even in a single-entity company. The source files and private link explorer
still contain the relationship.

Use `--period` to select the measurement window. A January result entered
in April can appear in the January appendix, which also shows the date of
entry. Use [consistency with a review date](../corpospec-cli/ANALYTICS.md)
and `--metric-freshness` to ask what was recorded by January 31 instead.

Creator ACME's three Q3 campaign videos have 34,128, 42,107 and 29,814 lifetime
views at the October 1 sync. Video snapshots use the UTC sync date. Only public,
processed videos with usable publication and sync times appear. These counters
cannot establish unique viewers, ad impressions or views gained during October.
An agreed sponsorship amount alone cannot establish payment.

Cash positions use the position date and show the preparation date separately.
Review native and reporting amounts separately for each entity. Runway comes
from the position record. See `corpospec report trial-balance` to check the
referenced books.

The register summaries omit bank identifiers, board member and sponsor contact
details, file locations, deep-link destinations and string-valued feature
settings. PDF template inputs omit connector configuration payloads, input
port addresses and credential binding locations. The private register shows
the connector family, binding count and whether an endpoint is declared.
For age checks it shows the selected method and whether that method names a
provider or consent flow. Those free-text labels remain private. Other sections
can include identity and account details. Review free text and select sections
deliberately before sharing.

## Replay booked sessions and attendance

```sh
corpospec-report sessions . --corpospec-dir examples/swim --as-of 2026-05-18 --check --html visits.html
```

[Service delivery](SESSIONS.md) explains how a replacement fulfils the
original booking and how to review outstanding visits at an earlier cutoff.

## Replay a legal entity’s history

The [transition review](TRANSITION.md) separates the effective date from
what had been recorded by a chosen day. It also lists handoff candidates
when the history records a termination.

```sh
corpospec report transition . --corpospec-dir examples/acme --entity entity/company-eu-gmbh --as-of 2025-09-18 --known-on 2025-09-19 --check
```
## Review appointments and onboarding

```sh
corpospec-report workforce . --corpospec-dir examples/acme --as-of 2026-04-07 --check --json --html tasks.html
```

The [workforce review](WORKFORCE.md) checks dated task completion against
the plan in force for each appointment. The data-room appendix groups starts
and completed mandatory tasks by employer.

## Follow up on meetings

```sh
corpospec-report meetings . --corpospec-dir examples/acme --as-of 2026-04-30 --check --json
```

The [meeting review](MEETINGS.md) shows one completed action and two
upcoming deadlines. The recorded minutes approval supplies a date.
The voting weights remain unknown.

## Review procedures and recovery evidence

```sh
corpospec-report readiness . --corpospec-dir examples/acme --as-of 2026-07-15 --from knowledge/artefacts/run-creation-review
```

The [procedure review](READINESS.md) follows the published incident analysis
to a runbook with an overdue drill. Inspect owners, deadlines and support
records together. Add `--html procedures.html` for a private offline view.

## Check training on service days

```sh
corpospec-report training . --corpospec-dir examples/swim --as-of 2026-06-01 --check --json
```

The [training review](TRAINING.md) compares recorded completions with the
current role requirements and each delivered session day. The output
withholds personal details. It cannot authenticate training receipts.

## Compare inventory to a counted quantity

```sh
corpospec-report stock . --corpospec-dir examples/forge --as-of 2026-05-24 --counts examples/flows/inventory/dispatch.json --check --html dispatch.html
```

[Stock reconciliation](STOCK.md) explains the count sheet, complete and sampled
checks, exact quantities and historical movement view.

## Trace record connections

```sh
corpospec-report links . --corpospec-dir examples/acme --html records.html --check
corpospec report links . --corpospec-dir examples/forge --require-connected --format json
corpospec-report links . --corpospec-dir examples/acme --from governance/decisions/0032-run-latency-check.md --json
corpospec-report links . --corpospec-dir examples/forge --from metrics/observations/ff-0507 --to operations/incidents/2026-05-07-reference-drift --check
```

A Forge observation cites the run in `evidence[0]`. The run cites the incident
in its own `evidence[0]`. Each arrow is one declared reference, so you can
review the source fields directly. A shared neighbour or matching text cannot
join two unrelated records. A connection alone cannot establish cause or
confirm that a reported event happened.

- Omit `--from` to include all registered records, including isolated ones.
  Use an ID, company-relative filename or extensionless path to select a start.
  The default neighbourhood covers one step both ways. Choose
  `--direction outgoing` for dependencies or `--direction incoming` to find uses.
- Add `--to` for a shortest route. By default this searches outgoing fields
  up to 32 steps. Use `--depth 1` through `--depth 32` to change the limit.
  `both` searches each direction separately. Equal routes favour outgoing,
  then filename order. Incoming searches preserve the source and target of
  every original field. Read `scope.route` in traversal order.
- In the offline report, search filenames, types and outgoing fields. Choose a
  result or follow a reference. Use the browser’s Back command to retrace
  your steps. Scoped reports show only the selected connections and boundaries
  on the visible records. For an unrestricted view, regenerate without filters.
- `--check` fails if there is no typed connection, the requested route is
  absent or any visible record has a broken field. An invalid registered
  document or ambiguous identity anywhere stops the scan. Use `validate`
  separately to check domain rules and calculations.
- `--require-connected` runs `--check` and also fails if any registered
  record has no typed link to or from another registered record in that
  checkout. Use it without `--from`. Separate groups of linked records
  can pass. A record can legitimately stand alone, so review each gap
  before deciding whether to add a reference.
- Read `isolated` in JSON or choose **Isolated records** in the HTML filter.
  Type part of a filename and press Enter to open the first match. A path
  report lists only visible records. A connection outside the selected
  route still counts when deciding whether a visible record is isolated.

The report follows `x-corpospec-ref` on validated YAML and decision metadata.
It skips self-links and prose. Indexed field names preserve array positions.
Company-specific files and opaque artifact pointers are separate boundaries.
A local operating requirement needs a typed target. External references, when
accepted by the source schema, stay outside the graph. The report never opens
a path supplied in a field. Reference values are withheld from boundary output.
Filenames and dynamic field keys can still reveal private information. The HTML
writer requires a new file. Scans reject symbolic links and stop when the
index exceeds 100,000 reference fields or its 32 MiB allocation budget.

## Coverage gate

Run `coverage` on a root containing the complete set of published schemas.
The check rejects missing schema files, unknown slugs and canonical fields absent from the model.
Template coverage runs separately in the [integration tests](tests/coverage_test.rs).

## Templates

Default templates live under `template/`. Per-section files in
`template/sections/` consume `data.<pillar>` keys populated by the
loader.

## Tests

Run `cargo test -p corpospec-report` from the workspace. The PDF tests use
the Typst CLI and the templates' pinned packages. For an offline run, populate
`TYPST_PACKAGE_CACHE_PATH` with the packages and their dependencies first.
The tests load `examples/acme` and `examples/creator-acme` and check the
schemas in `schemas/`. Set `CORPOSPEC_DIR` to an absolute directory containing
`manifest.yaml` to use another dataset for the general report tests.
Example-specific tests continue to exercise the bundled fixtures.

## License

The source and templates use [Apache-2.0](../../LICENSE).
The bundled font files use the SIL Open Font License 1.1. Each family
includes its copyright and license notice.

| Family | Upstream files | Notice |
| --- | --- | --- |
| Inter | [4.1 release, `extras/ttf/`](https://github.com/rsms/inter/releases/tag/v4.1) | [LICENSE.txt](fonts/Inter/LICENSE.txt) |
| JetBrains Mono | [2.304 release, `fonts/ttf/`](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304) | [OFL.txt](fonts/JetBrainsMono/OFL.txt) |
| Space Grotesk | [2.000, `fonts/ttf/static/`](https://github.com/floriankarsten/space-grotesk/tree/03507d024a01282884232081fc6011c09ff4e849/fonts/ttf/static) | [OFL.txt](fonts/SpaceGrotesk/OFL.txt) |
