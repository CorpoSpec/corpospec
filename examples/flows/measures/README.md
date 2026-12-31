# Check business outcomes against company records

Each JSON plan selects one company, one reporting interval and a review date.
Run from the repository root with a debug build.

```sh
cargo build --locked -p corpospec-cli -p corpospec-report
target/debug/corpospec report measures . --corpospec-dir examples/acme \
  --plan examples/flows/measures/acme.json --html march.html --check
```

Open `march.html` locally. Follow **Months covered at the March operating
burn** back to the cash position and March journal. The four operating
accounts hold USD 6,200,000. The separate USD 1,100,000 tax reserve brings
total cash to USD 7,300,000. Dividing available cash by USD 355,000 of
monthly burn gives **17.46 months** after rounding. This assumes March's
burn continues. It makes no prediction about future collections or financing.

The report includes source paths, values and calculations. Treat it as
private company data. Use a new path for each HTML file. For automation,
use `--format json` on the unified CLI or run the standalone command.

```sh
target/debug/corpospec-report measures . --corpospec-dir examples/acme \
  --plan examples/flows/measures/acme.json --json --check
```

## What each plan tests

Use the same company name in `examples/<company>` and the plan filename.

| Plan | Evidence and result | Limit |
| --- | --- | --- |
| [ACME](acme.json) | March collections of USD 675,000 less payments of USD 1,030,000 agree with operating cash flow. The [cash position](../../acme/financials/cash-positions/2026-03-31.yaml) gives the reserve and runway. | The March close uses one monthly interval. |
| [Creator ACME](creator-acme.json) | Five October streams total USD 92,600. The [PipelineCo invoice](../../creator-acme/financials/subledger/invoices-issued/pipelineco-q3.yaml) cleared for USD 18,500 on October 12. | The [three videos](../creator-q3/README.md) had 106,049 cumulative views on October 1. The check bounds this sum by later channel views. Unique viewers and ad impressions remain unknown. Course revenue equals 35 seats at list price against an illustrative 80-seat limit. |
| [Fieldwork](fieldwork.json) | Site bills of USD 48,000 and survey charges of USD 6,000 consume 45% of the award. Six [recorded planted acres](../../fieldwork/sustainability/observations/planted-area.yaml) give a direct site cost of USD 8,000 per acre. | Survey and coordination spending are outside that rate. Plant survival needs later observations. |
| [Forge](forge.json) | The [sleeve lot](../../forge/operations/executions/ff-0507.yaml) reports 396 accepted units, including ten recovered, and four rejects. First-pass yield is 96.5% and scrap is 1%. Dispatch holds 36 sleeves at month end. | The May lot tests the current quarterly update. The quarter remains open. |
| [Relay](relay.json) | Of USD 11,400 [settled rental volume](../relay.md), USD 1,710 cleared Relay's commission account on June 2. Reported host payouts account for USD 9,690. | Individual host shares use a uniform hire price. Provider transfers to each host require separate evidence. |
| [Roastery](roastery.json) | Eight deliveries explain USD 26,880 in sales. [Closing inventory](../../roastery/financials/reconciliations/2026-09-stock.yaml) comprises USD 1,710 of green coffee and USD 204 in retail bags. Purchased coffee activity matches the 900 kg receipt. | Retail stock uses the average cost per kilogram sold. The activity comparison cannot verify emission factors. |
| [Studio](studio.json) | The [two accepted phases](../../studio/product/roadmap/mill-house.yaml) explain USD 62,400 in revenue. USD 38,400 remains due. Net income of USD 22,400 reconciles to negative USD 16,000 of operating cash. | The plan treats the won fee as one project billed in phases. Open proposals are excluded. |
| [Swim](swim.json) | Three payments total EUR 1,320 for 11 places. The [course plan](../../swim/commercial/plans/six-lessons.yaml) gives 66 booked lesson places against 72 in a two-class scenario. | The [session register](../../../crates/corpospec-report/SESSIONS.md) shows 64 attendances and one replacement across both groups. |

## Read a comparison

- A field names a local record, its schema and a JSON pointer. Conditions
  guard context such as a depot, an account key or a campaign. The `during`
  pointer limits a date to the inclusive interval. An explicit `as_of`
  allows review of later evidence such as Relay's June receipts for May.
- `company_scope` marks sources without a direct entity field. For example,
  the account registry identifies the owner of a bank transaction.
  A stock input reconstructs a closing quantity from movements.
- A step combines two earlier values. Units follow the calculation.
  A rate can carry a denominator such as kilograms. Arithmetic stays exact
  until a step specifies `round_to`. A declared assumption appears separately.
- A difference is the left amount minus the right amount. A positive
  difference can pass a minimum and fail a maximum. With `--check`, a
  failed comparison produces the report and exits with status 1. An invalid
  source or conflicting context stops evaluation before the report.

Agreement only covers the selected records and assumptions. Check the
completeness of the records, the independence of their sources and the
underlying evidence separately.

## Reproduce the checks

```sh
python3 scripts/check_measures.py
```

[The checker](../../../scripts/check_measures.py) compares both CLI reports
and their embedded offline data. It starts with reviewed values and units for
the published fixtures, then independently computes each step, rounded result,
difference and comparison using Python fractions. A changed copy of each
company must still validate and fail the expected comparisons. For example,
moving one cent from sponsorship to ads in both the streams and statement
keeps October revenue unchanged but breaks the payment match. A separate
conflicting context must fail without writing a report.

Use `--bin-dir PATH` for another build or `--examples-root PATH` for a
matching export containing all eight company directories. Plans come from
this checkout. The tests expect the published YAML field spelling and
update only temporary copies.
