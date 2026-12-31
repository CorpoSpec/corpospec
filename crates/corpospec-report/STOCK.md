# Which quantity needs investigation?

Forge moved 396 sleeves to dispatch. The team shipped 360. If a counter finds
35 sleeves on May 24, the bin is one piece short of its book balance. Compare
the [dispatch training sheet](../../examples/flows/inventory/dispatch.json)
to the records first. It declares 36 sleeves and zero rings.

```sh
corpospec report stock . --corpospec-dir examples/forge --as-of 2026-05-24 --counts examples/flows/inventory/dispatch.json --check --html dispatch.html
```

Change 36 to 35 in a local copy of the JSON file and run the command again
with the copy and a new HTML filename. The difference is −1. The report
prints the transfer, shipment and running balances. Review the shipment,
count time and bin before entering a correction. Running a report cannot
post an adjustment or change a company file.

## Follow a customer return

Forge's [authorization](../../examples/forge/operations/returns/cedar-bend.yaml)
covers five sleeves from one earlier shipment. The original delivery,
invoice and payment remain intact. Each event changes the FF-0507 position
in the dispatch bin. Count **all physical units**, including those on hold.

| End of day | Event | Physical book | Held | Usable |
| --- | --- | ---: | ---: | ---: |
| May 24 | May count | 36 | 0 | 36 |
| June 8 | Authorization | 36 | 0 | 36 |
| June 10 | Five received for inspection | 41 | 5 | 36 |
| June 11 | Four released | 41 | 1 | 40 |
| June 12 | One written off | 40 | 0 | 40 |

The case owner and each operator need a recorded service start on or
before their action. Planned appointments cannot support a handoff.
Departed operators need a dated end covering the action. These bounds
also apply when no employer is listed. An explicit employer must match
the entity. Service dates alone cannot prove attendance or authority.

```sh
corpospec-report stock . --corpospec-dir examples/forge --as-of 2026-06-10 --counts examples/flows/inventory/dispatch-hold.json --check --json
corpospec report stock . --corpospec-dir examples/forge --as-of 2026-06-12 --counts examples/flows/inventory/dispatch-inspected.json --check --html inspection.html
```

The `returns` list shows each authorization, receipt and disposition through
the selected day. A release has zero physical delta. The running `held`
balance falls when goods become usable. A count of 36 on June 10 would be
five pieces short despite agreeing with the usable balance. A full count
checks physical totals only. It cannot verify inspection status, case
completeness or the value of the goods. The USD 68 claim dated June 12
is a customer request. It provides no evidence of a credit or a cash refund.

The Rust SDK exposes cases and positions together via
`corpospec_validate::layers::stock::inventory`. Existing `reconstruct` callers
receive the same physical positions. Each has a `held` quantity and a
`usable()` accessor at the same scale. See the [custody rules](../corpospec-types/COMMERCE.md#return-a-shipped-item).

## How to read the result

- **Book only** reconstructs transactions through the end of the selected
  day. The full history must validate, including later transactions. On May 7
  Forge had consumed the blanks. Finished goods enter the ledger on May 8.
- **No activity** means no movement reached this scope by the cutoff. Nothing
  establishes a starting quantity. Recorded zero balances remain visible.
- **Sample matched** compares only the listed lots or a single observation.
  Other rows remain unchecked.
- **Matched** requires a full sheet for a single owner and exact location.
  Every positive book position must appear. An exhausted lot can be omitted
  or explicitly counted as zero.
- **Differences** distinguish a missing count, an unexpected lot and a
  numerical variance. Only a quantity present on both sides has a difference.
  The sign is counted minus book.

Use `--check` to require **Matched**. A scope without a full matching sheet
fails the check after producing its report. Invalid documents, a date
mismatch or an ambiguous reference stop processing before a report is issued.
`--entity` and `--location` filter the ledger. A count selects its own scope
and must agree with any filters. Parent locations exclude their child bins.
Identifiers and filenames can reveal business information. Keep these reports
private. Use `--format json` or `corpospec-report stock ... --json` to obtain
decimal strings without rounding.

## Count format

The local JSON input has a version, one date in YYYY-MM-DD format, one
owner, one exact location, a scope of `full` or `sample`, a reference to
count evidence and one or more lines. A zero needs an explicit 0 on a
counted line. Give each item revision and lot at most once. Use object keys
at every level. The [green coffee example](../../examples/flows/inventory/roastery.json)
uses 180000 at scale 3 for 180 kg. Prefer the same unit used on the item.
The maximum scale is 9. Counts must be nonnegative and their integer
coefficients cannot exceed 9,007,199,254,740,991. A sheet is limited to
4 MiB and 50,000 lines. The evidence reference stays local and is never
opened or printed. Its presence cannot establish who counted the stock.

Alternatively, supply one `--observation`. The point-in-time measurement must
use the report day for both start and end, a compatible quantity unit, and
exactly three dimensions named `location`, `item` and `lot`. Use a matching
stock movement or an import receipt as evidence. This comparison still counts
as a sample even if the selected location contains only one positive lot.

```sh
corpospec report stock . --corpospec-dir examples/roastery --as-of 2026-09-30 --observation metrics/observations/reserve-bags
```

## From kilograms to bags

At Harbor Roast, each run uses 180 kg of green coffee. The ledger records
153 kg of usable output and 27 kg of thermal mass loss. The example uses
the rejected quantity for that loss. Packing consumes one kilogram per café
bag and 0.3 kg per retail bag. Four wholesale drops of 60 bags exhaust
the café allocation. The four retail windows sell 1,200 of 1,240 bags,
leaving 40 from the last lot. See the [stock review](../../examples/roastery/knowledge/meetings/2026-09-30-stock.yaml)
for the illustrative allocation of monthly totals to days and lots.

The [separate monetary reconciliation](../../examples/roastery/financials/reconciliations/2026-09-stock.yaml)
values 180 kg of green stock at USD 1,710 and 12 kg in the remaining bags
at USD 204. Quantity checks alone cannot determine cost, condition, ownership
rights, completeness of receipts or whether a reported inspection took place.

## Source boundaries

Use the registered paths and lowercase `.yaml` extension for movements, returns,
executions, locations and revisions. The stock report stops if it encounters
a YAML file in one of these collections that it would otherwise skip.
Local notes outside those collections remain available to the field inventory.

A physical observation can use the category itself or a concrete unit of
the same dimension. For example, weight accepts kg, volume accepts mL and
area accepts ha. Use the general `units` category for custom units such as
pieces or retail bags. A count uses the exact unit of its revision. There is
no implicit conversion from grams to kilograms or between packaging sizes.
