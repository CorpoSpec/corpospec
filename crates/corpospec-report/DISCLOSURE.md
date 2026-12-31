# Review an emissions estimate and its supporting periods

Fieldwork’s [first-quarter draft](../../examples/fieldwork/sustainability/disclosures/marsh-review.yaml)
reports planting, volunteer time and emissions. Each claim needs different
evidence. Review the [inventory](../../examples/fieldwork/sustainability/emissions/2026-q1.yaml)
as of the day the draft was created.

```sh
corpospec report disclosure . --corpospec-dir examples/fieldwork \
  --as-of 2026-04-07 --check --html emissions.html
```

| Scope | Recorded activity | Illustrative factor in kg CO2e per unit | Tonnes CO2e |
| --- | ---: | ---: | ---: |
| 1 | 300 litres of fuel | 2.4 | 0.72 |
| 2, location method | 800 kWh | 0.3 | 0.24 |
| 3 | 400 km of deliveries | 0.6 | 0.24 |
| **Selected activities** | | | **1.20** |

The company recorded the inventory on April 2. The April 7 review includes
these activities only. The draft excludes grading machinery. It declares
no assurance and claims no carbon removal. The CLI adds inventory lines
and leaves the draft’s prose uninterpreted.

The same review gives 6.71 tonnes for [Forge](../../examples/forge/sustainability/emissions/2026-05.yaml)
on June 4 and 3.6835 for [Roastery](../../examples/roastery/sustainability/emissions/2026-09.yaml)
on October 5. Their reporting periods and activity boundaries differ.

## Compare a dated field log

Fieldwork’s [metric definition](../../examples/fieldwork/metrics/definitions/volunteer-hours.yaml)
describes four March field shifts of 24 volunteers working three hours each.
The example represents each as a separate [72-hour entry](../../examples/fieldwork/sustainability/observations/volunteer-hours-07.yaml)
on March 7, 14, 21 or 28. The [monthly reading](../../examples/fieldwork/metrics/observations/volunteer-hours-march.yaml)
is a synthetic aggregate recorded on April 9, when the
[review agenda](../../examples/fieldwork/knowledge/meetings/2026-04-award-review.yaml)
called for comparison with the logs. The meeting supplies context.
It provides no signed proof of attendance or approval.

```sh
corpospec report disclosure . --corpospec-dir examples/fieldwork \
  --as-of 2026-04-09 --sum-impact metrics/observations/volunteer-hours-march \
  --check --html hours.html
```

The four entries add to **288 hours**. Repeat with April 7 and a fresh output
path. The emissions estimate is visible, the aggregate is unavailable and
`--check` fails. Component records have period dates only. Their creation
dates are unknown. Missing or offsetting entries can leave a sum unchanged.

Use `--sum-impact` only when the metric represents a quantity that adds across
time. Select one disclosure and one unsegmented metric observation within
its period. The report compares all overlapping components linked to that
disclosure and metric, after resolving IDs and file aliases. Each component
must fall wholly inside the observation window. Their periods cannot overlap.
They need distinct opaque evidence keys, the same indicator, method, owner
entity, boundary and unit. Days without a recorded shift add no hours.
The comparison cannot establish that every shift was logged or that two
keys represent different physical sources. Evidence keys may name documents
such as `evidence/shifts/march-07.pdf`. Empty or dot path segments are invalid.
The indicator, boundary and method each need visible text. The check rejects
known rate or score labels such as `%` and `bps` even with the generic
`units` family. Confirm that custom units and signed corrections make sense
for the selected quantity before adding them.

The six planted acres have separate [measurement and cost checks](MEASURES.md).
A field shift total cannot verify map acceptance, parcel boundaries or plant survival.

## Interpret the checks

- The validator requires unambiguous local links and unique inventories
  owned by the reporting entity. Each inventory period must fit within
  the disclosure period. A filing date must follow or equal the end of the
  reporting period and the creation dates of the disclosure and its inventories.
  A filed status without a filing date, or a draft with a filing date already
  reached, requires review. The arithmetic remains available in either case.
- `--as-of` includes completed periods and records created by the end of the
  given day. A draft can acquire a later inventory. The report withholds
  combined totals until all referenced inventories are available. Undated
  metadata reflects the checkout. Use a historical checkout to examine an
  earlier revision. Validation always covers the full input tree.
- The report keeps each disclosure separate. Select by `--entity` or
  `--disclosure` using an ID or a relative file path without the extension.
  A combined estimate requires one organisational boundary and contiguous,
  non-overlapping coverage of the whole period for each reported scope and
  Scope 2 method. At least one line per Scope 1, 2 and 3 is required for this
  check. A zero value is distinct from a missing line. A narrower inventory
  can still be reviewed individually.
- Within one inventory, repeated inputs for the same scope, method or category,
  activity, quantity, unit, factor and factor source need review. The report
  withholds the affected subtotal and combined estimates. Two vans can use
  equal amounts of fuel. Distinguish the vehicles in the activity descriptions
  or record their combined activity once. The check cannot detect the same
  purchase recorded under different descriptions or prove separate purchases.
- Scope 2 location and market estimates are alternatives. When both are
  present, energy totals must match by period and activity unit. Different
  periods need reconciliation before combining the estimates. Each result
  uses only one of them. The program performs no unit conversion or review
  of the underlying purchases, methodologies or factor sources.
- The validator compares activity times factor divided by 1,000 with each
  reported line, allowing half a gram and floating-point tolerance.
  The report adds the parsed tonnes and compares Scope 2 activity quantities
  using checked arithmetic at up to nine decimal places. JSON uses decimal
  strings and `null` for unavailable amounts.
- A declared assurance level above none requires a named provider for this
  check. A disclosure also needs a valid opinion reference. An opinion reference
  with level none prompts review. The CLI reads no opinion or evidence files.
  Passing establishes arithmetic and coverage checks only. It cannot establish
  regulatory compliance, filing acceptance or independent confirmation.
- `--check` exits unsuccessfully if the selection is empty, the scope checks
  require review or a requested impact comparison fails. Valid reviews are
  printed and saved before enforcing this gate. Invalid inputs stop the report.
  Keep these outputs private. They contain identifiers, dates and amounts.
  HTML output is offline and requires a new path.

Use `--format json` or `--format yaml` on the unified CLI. The standalone
command uses `corpospec-report disclosure` with the same options and `--json`.
