# Verify a business outcome

Start with a question that has a measurable answer. For example, how much
land did Fieldwork plant, and did the area meet the agreed target? A payment
can support the cost calculation. The area comes from a field survey. Neither
quantity establishes that the plants survived.

```sh
corpospec report measures . --corpospec-dir examples/fieldwork \
  --plan examples/flows/measures/fieldwork.json --html area.html --check
corpospec-report measures . --corpospec-dir examples/fieldwork \
  --plan examples/flows/measures/fieldwork.json --json
corpospec report measures --schema
```

Open the new HTML file locally and select the planting comparison. Follow its
operands back to the [observation](../../examples/fieldwork/sustainability/observations/planted-area.yaml).
The measured value is 60 tenths of an acre. The recorded target is six acres.
They agree. The [full plan](../../examples/flows/measures/fieldwork.json)
also compares the supplier's invoice, area, costs and funding. The [eight
examples](../../examples/flows/measures/README.md) include journal entries,
cash positions, manufacturing yields and service delivery.

## Run a small independent target check

Save this file as `target.json`. The higher target is a deliberate planning
assumption. It leaves the company's records intact.

```json
{
  "version": "corpospec.measures/v1",
  "title": "Fieldwork planting against a proposed target",
  "entity": "entity/fieldwork",
  "start": "2026-01-01",
  "end": "2026-03-31",
  "as_of": "2026-04-07",
  "inputs": [
    {
      "id": "area",
      "label": "Surveyed area",
      "source": {
        "kind": "field",
        "record": "sustainability/observations/planted-area",
        "schema": "impact-observation",
        "pointer": "/value",
        "unit": "acre",
        "require": [
          { "pointer": "/boundary", "equals": "Southern marsh plots" }
        ]
      }
    },
    {
      "id": "target",
      "label": "Proposed target",
      "source": { "kind": "assumption", "units": 7, "scale": 0, "unit": "acre" }
    }
  ],
  "checks": [
    { "label": "Area planted", "left": "area", "comparison": "at_least", "right": "target" }
  ]
}
```

```sh
corpospec report measures . --corpospec-dir examples/fieldwork \
  --plan target.json --html shortfall.html --format json --check
```

Expect a difference of **−1 acre** and a failing exit status. Removing
`--check` returns the same comparison with a successful command status.
An invalid plan, missing input, incompatible unit or invalid checkout
stops evaluation before any report is written. Keep generated files private.
They include selected figures, assumptions, record paths and source pointers.

## Choose the evidence

Each plan covers one local entity. Use the exact entity ID. For every input,
give a unique lowercase ID and a label. Input and step IDs can include digits
and single internal hyphens. The three sources have different meanings.

| Source | Required selection | Meaning |
| --- | --- | --- |
| `field` | `record`, `schema`, `pointer` | One registered scalar, amount or quantity in the company |
| `stock` | `item`, optionally `location` and `lot` | Closing book quantity reconstructed from movements through `end` |
| `assumption` | integer `units`, decimal `scale` and `unit` | A plan parameter, such as a minimum result or expected conversion |

Use a local record ID or extensionless record path. Select named schema
fields and canonical zero-based array indices. A path such as
`/lines/1/original_amount` selects the second journal line. Pair it with
`"currency": "/lines/1/original_currency"`. A journal debit or credit uses
`/currency` instead. For a cash position the ledger amount and the converted
reporting amount each have their own currency on that row. The plan cannot
perform implicit currency conversions.

Select a whole money or quantity object to preserve its scale. Use
`"unit": "acre"` to require that exact unit. For a unit price, use
`"per": "kg"` when the associated item is measured in kilograms. Bill of
materials quantities use the output item's unit as their denominator.

Legacy numeric fields require an explicit unit or matching currency pointer.
Supported fields include statement subtotals, journal entries, invoices,
account balances, pricing, commercial offers, activity readings, objectives
and creator statistics. The [scalar mappings](src/measures/sources/dimensions.rs)
define which fields can supply a calculation. Unknown scalar meanings fail
closed. Invoice line quantities and usage limits have no built-in physical
unit. The plan supplies that interpretation. Use `require` to guard the
invoice, line product, price bracket, status, scope and other relevant facts.
Conditions compare exact string, boolean or integer values. A condition on a
milestone uses that row's actual dates. Requiring a paid status also checks
the listed bank entries through the review date. These constraints are
assumptions about context and never contribute numeric evidence themselves.

Use `company_scope: true` only for company-wide inputs without direct
entity ownership. The report flags these. The reader still checks known
owners through bank accounts, channels, sponsorships and products.
Duplicate readings, overlapping stock positions, missing fields, extension
data and cross-company references cannot supply a second independent input.
A closing physical quantity includes held customer returns. It inherits the
contributing movement and return posting IDs. Use the date of the selected
event for a receipt or disposition, the opening date for the authorization
and the request date for any claimed amount. A claim is not cash. An opening
posting alone cannot confirm an independent physical count. Use a separate
count observation for that claim.

A denominator on a legacy price is a plan assumption. A one-off base price
must use the unit in any active linked offers when supplied as a rate. For
example, Roastery sells a 300 g bag for USD 16. The base price is per bag.
Use an explicit mass conversion before comparing prices per kilogram.

## Define the period

`start` and `end` include both dates. Set `as_of` to the date the evidence
was available, on or after the interval end. A March journal posted April 1
can support a March close reviewed on April 1. It cannot support a review
performed on March 31. Timestamps retain the calendar date of the source's
offset. The reader uses each source's dates and the selected row. Statements
must match the interval. Reported monthly amounts require the complete month.
Dated agreements can precede the period and receipts can arrive later,
through `as_of`. Use `during` with a date pointer to require an event in
the reporting interval itself. Dates in another array row do not qualify.

Cohort size is known from acquisition. A retention row belongs to the
acquisition date plus its offset in calendar months, clamped to the last
day of a shorter month. The observation must fall within the selected
interval. A depreciation row must use a unique accounting period for the
asset within the interval. That period must overlap its lifetime. A schedule
can start mid-life and omit periods. An explicit posting limits charges
allocated in that currency but cannot establish which asset incurred them.

These checks use available dates. An undated amount or mutable status on
a current document cannot establish an earlier state. For historical claims
use a dated checkout and independently retained evidence.

## Calculate and compare

A step names two earlier values. For example, the following divides direct
site costs by planted area. The result has units of USD per acre when the
costs are in USD. Additional steps can refer to the ID `per-acre`.

```json
{ "id": "per-acre", "label": "Cost per acre", "op": "divide",
  "left": "site-spend", "right": "planted", "round_to": 2 }
```

Use `add`, `subtract`, `multiply` or `divide`. Addition and subtraction
require identical units. Products and ratios combine and cancel unit factors.
The unit `1` denotes a dimensionless number. The engine reduces signed
fractions and rejects division by zero and arithmetic overflow. Recurring
decimals stay fractions. Only an explicit `round_to` rounds a step, to zero
through nine places with ties away from zero. The rounded value feeds all
later steps. Legacy decimals use the canonical parsed JSON number with a
bounded coefficient. Use scaled integers for precision-sensitive sources.

Compare two like units with `equals`, `at_least` or `at_most`. Each difference
is left minus right. The left side must depend on recorded evidence. Two
sides with the same set of measured inputs cannot corroborate one another.
The same restriction applies to subtraction and division of measured
expressions. These structural checks cannot prove statistical independence,
a causal relationship or the soundness of every formula. Review the
measurement method, source population and assumptions separately.

## Embed a plan

The CLI reads a regular JSON file up to 1 MiB. A plan accepts at most 128
inputs, 128 ordered steps and 128 named comparisons. Every input and step
must contribute to a comparison. No external commands or network requests
are available to a plan.

A Rust producer can construct `corpospec_report::measures::Plan`, serialize
it with `serde_json` and pass the file explicitly. For in-process use, call
`Plan::decode` on untrusted JSON bytes and `Plan::evaluate` on a validated,
stable `inventory::Snapshot`. Run the seven company validation layers before
using an SDK result as a gate, as the CLI does. Call `Report::enforce` when
a missed comparison must stop a workflow.
