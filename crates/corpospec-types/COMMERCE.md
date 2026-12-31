# Items, commitments, fulfilment and measurements

The records in [commerce.rs](src/commerce.rs) connect a product or material
to the work performed, quantities moved, prices accepted and results observed.
Run these commands from the repository root.

```sh
corpospec validate . --corpospec-dir examples/forge
corpospec validate . --corpospec-dir examples/swim
corpospec validate . --corpospec-dir examples/creator-acme
corpospec validate . --corpospec-dir examples/acme
```

Use the YAML path without its extension as the record ID. Dates are inclusive.
Keep the same owning entity across a chain of linked records. A counterparty
can be a customer on a sale or a vendor on a purchase.

| Record | Collection | What to record |
| --- | --- | --- |
| Location | `operations/locations/` | Accountable person or role and optional parent, from a site to a bin |
| Item revision | `product/revisions/` | SKU, revision, unit, validity and optional bill of materials |
| Offer | `market/offers/` | Item, direction, channel, net price per unit, validity and optional minimum |
| Trade order | `market/orders/` | Accepted offers, quantities, line amounts, net subtotal and optional invoice |
| Execution | `operations/executions/` | Completed work, location, operator, dates, disposition and evidence |
| Customer return | `operations/returns/` | Authorization, custody and disposition for a previously shipped lot |
| Stock movement | `operations/stock-movements/` | Dated lot movement or opening quantity at a location |
| Integration binding | `integrations/bindings/` | Direction, non-secret account alias, dataset, key fields and local schema |
| Integration run | `integrations/runs/` | Idempotency key, disposition, counts and links to accepted records |
| Metric observation | `metrics/observations/` | Entity, interval, exact value, dimensions and supporting records |
| Metric snapshot | `metrics/snapshots/` | Existing company-level reporting files, single readings or monthly batches |

For end-of-day positions, individual movement histories and count comparisons,
see [Stock reconciliation](../corpospec-report/STOCK.md). The SDK exposes the
same ledger through `corpospec_validate::layers::stock::reconstruct`.

## Follow one lot

Forge [buys 400 blanks](../../examples/forge/market/orders/blanks.yaml) at
USD 16.50 each. The [sleeve revision](../../examples/forge/product/revisions/m42.yaml)
requires one blank per started sleeve. The
[release](../../examples/forge/operations/executions/ff-0507.yaml) records
396 accepted pieces, including ten recovered after rework, and four rejects.
Material consumption therefore totals 400 pieces. An entirely rejected lot
consumes its inputs and contributes zero to usable stock.

Replay movements in `(date, sequence)` order per entity. A sequence is unique
within that day. Each opening precedes all other movements for that item and
lot. A transfer debits one location and credits another. Balances stay
nonnegative at every step for each revision, lot and location. Receipts,
production and shipments must match the execution's accepted quantity on
its completion date. Consume the required components during the execution
before releasing output. A write-off requires evidence. Old stock can
still move after the offer closes. Only declared components are reconciled.
Check bill completeness, historical revisions and inventory condition independently. Location parents and
component dependencies cannot form cycles.

Forge moves the 396 sleeves to dispatch and
[ships 360](../../examples/forge/operations/stock-movements/sleeves.yaml),
leaving 36. Its [sales order](../../examples/forge/market/orders/cedar-bend.yaml)
also ships all 120 opening rings. The two lines reconcile to
[USD 29,520 net](../../examples/forge/financials/subledger/invoices-issued/ff-0521.yaml).
The movement ledger checks quantities only. Opening values, costing, taxes,
and independent inspection of physical inventory require separate work.

## Return a shipped item

A [customer return](../../examples/forge/operations/returns/cedar-bend.yaml)
references the original `ship` movement. Its delivery identifies the exact sales
order and line. The case must agree on customer, company, item revision, lot
and unit. It can name another receiving bin of the same company. An in-house
owner or operator must serve that company on the day of their action.

1. Open a case on or after shipment. The positive authorized quantity reserves
   part of that shipment. It does not change stock. Give the authorization,
   each event and any claim their own `evidence/` pointers, unique per entity
   across returns. Use a separate line reference for each part of a shared
   document. The validator checks the pointers and never opens an artifact.
2. Append positive quantities in increasing `(date, sequence)` order after the
   shipment. All stock and return postings of an entity share the day's sequence
   numbers. A case permits at most 4,096 events and a company permits 200,000
   return events. A `receive` adds physical units on hold. A `release` makes held
   units usable without changing physical quantity. A `write_off` removes held
   units. Dispositions draw only from the same case. Other stock movements draw
   only from usable units. Move a released item elsewhere with a normal transfer.
3. Close physical handling only when no units remain held. An unused authorization
   expires at the end of `closed_on`. Across all cases for one shipment, units
   already received and remaining live authorizations together cannot exceed the
   original shipment. This includes units subsequently written off or resold.
4. An optional dated request during handling can specify a repair, replacement,
   refund or credit. Only the last two take a positive net amount, in the order
   currency and scale, capped by authorized quantity times the agreed unit price.
   Taxes, fees, decisions, credit notes, replacement shipments, payments and
   accounting entries require separate records. Closing the case says nothing
   about whether the request succeeded.

The [stock report](../corpospec-report/STOCK.md#follow-a-customer-return)
replays these events by day. A period-specific data-room appendix includes
overlapping cases and their custody history through the period end.

## Price and deliver a commitment

Use integer `units` or `minor` and a decimal `scale` from 0 through 9.
For example, `{ minor: 1650, scale: 2, currency: USD }` means USD 16.50.
Quantities can differ in decimal scale but must use the item's unit. Monetary
amounts in one order share currency and scale. Each line must equal the
quantity times the accepted unit price exactly. If the offer links a one-off
plan, its base price must agree. A linked invoice covers one order in full.
List its lines in the same order. The comparison uses the parsed decimal
values in the existing invoice format and checks quantities, unit prices,
products when specified and net totals. If a receipt or delivery cites
an invoice as evidence, link that same invoice on the order.

For a linked invoice, line VAT amounts must sum to the stated VAT and
gross must equal net plus VAT. The validator checks reported arithmetic
up to nine decimal places. It leaves the choice of tax rate and tax
rounding to the issuer. A sales invoice cannot be due before issue.
A supplier invoice may arrive after its due date.

Apply payments in the invoice currency. A paid invoice must account for
the amount payable, after any declared supplier withholding. A partially
paid invoice needs a positive application and a remaining balance.
Applications refer to a bank entry for the same entity. A sale uses an
inflow and a purchase uses an outflow. Several invoices may share a
receipt. Their same-currency applications cannot exceed its amount.
When the bank marks the receipt reconciled, it must link back to the
invoices. If those applications account for every reconciliation target
in the same currency, their sum must equal the receipt. For a foreign
payment provide a positive `fx_rate`. Conversion, fees and settlement
differences still need independent reconciliation.

### Check standalone invoices and shared deposits

An invoice can exist without a trade order. Issued invoices outside draft
status need distinct numbers within each issuing entity. A local statement
must identify an invoice or journal unambiguously. A directory cannot stand
in for an entry. For example, Studio records its
[appointment](../../examples/studio/legal/contracts/mill-house.yaml),
[survey invoice](../../examples/studio/financials/subledger/invoices-issued/mill-survey.yaml)
and [receipt](../../examples/studio/financials/subledger/bank-transactions/mill-survey.yaml)
separately. Run `corpospec validate . --corpospec-dir examples/studio --layer 4`.
Once a non-draft invoice lists payments or a reconciled statement names it,
check the line totals, tax, gross and withholding. The line net must equal
the exact quantity times the unit price. A source that rounds fractional
line extensions needs an explicit adjustment before it can be reconciled.
The validator checks status against stated applications. A standalone
invoice marked paid with no payment details is still an assertion. It does
not prove a bank receipt.

Check both directions. A bank statement cannot assign a second receipt to
an invoice already covered elsewhere. Where several reconciled deposits
share invoices, the remaining balances must admit a joint allocation. With
USD 24,000 and USD 38,400 open, three deposits of USD 20,800 can fit exactly.
Adding a cent to one deposit fails even when every deposit fits either
invoice by itself. The validator checks feasibility without assigning a
specific split to the books.

Prefer signed refunds on credit notes. An unsigned legacy payment may
reflect the original charge or a refund. Keep both possibilities within
the available credit. On a dedicated transaction the sign of the bank entry
determines which leg it covers. For a negative invoice with only signed
refunds, check status against those refunds. An additional bank-side claim
can explain a missing application. An original payment mixed with refunds
can leave the status unresolved.

For up to eight ambiguous same-currency applications across statements
sharing outstanding balances, try every direction and test the remaining
balances together. This covers two equal credits that might offset in one
statement but have already been refunded elsewhere. Larger sets use
necessary bounds and directions forced by individual statements. They may
still need an explicit split. Incomplete imports, unallocated journals and
foreign receipts can also leave the result undetermined. Keep bank links
local to the company. A successful validation does not certify the existence
of a payment or settle an FX difference.

### Record delivery

Use separate executions for partial receipts or deliveries. An open order can
be partially fulfilled. All lines must be satisfied for `fulfilled`, and none
can be satisfied for `cancelled`. The due date is a commitment, so a late
delivery still records when work finished. Services and digital goods do
not move through stock. Swim [delivers five sponsored course places](../../examples/swim/operations/executions/club.yaml)
against [one EUR 600 order](../../examples/swim/market/orders/club.yaml)
without recording individual learners.

## Trace observations

An [import receipt](../../examples/creator-acme/integrations/runs/channel-october.yaml)
records one accepted local record per successful row. Key fields must agree
with a declared data contract. Each binding has unique run keys. Success
has no rejected rows, partial success has both accepted and rejected rows,
and failure has no accepted rows. An imported observation and its receipt
reference one another. One observation cannot be imported twice. Validation
does not contact providers, authenticate receipts or execute queries.
Keep tokens, secrets and provider payloads outside these records.

Use one observation per entity, metric, interval and set of dimensions.
Currency readings include the currency code. For a physical measure use a
specific unit such as `kg`. No conversion between physical units is inferred.
Ordinary readings assert an observed value. For a production percentage, set the
same `calculation` on both the percentage definition and each observation.
The validator checks the value against distinct manufacturing executions in
the interval with a common unit. The denominator is total accepted plus
rejected quantity. A `lot` dimension must match the single released lot
of every cited execution with output. A fully rejected run has no release
to compare. Other dimension labels remain assertions. Round to the observation's decimal scale, ties up.

| Calculation | Numerator | Forge |
| --- | --- | --- |
| `first_pass_yield` | Accepted less recovered | 386 / 400 = 96.5% |
| `acceptance_rate` | Accepted | 396 / 400 = 99% |
| `scrap_rate` | Rejected | 4 / 400 = 1% |

In a copy of Forge, change the
[reported first-pass yield](../../examples/forge/metrics/observations/ff-0507.yaml)
from 965 to 966 at scale 1. Validation reports a discrepancy even though
the observation still has the correct shape.

For existing report snapshots, a single file contains `metric`, `date`,
optional `as_of` and numeric `value`. Its ID may be omitted. A monthly file
has `id`, `period` in YYYY-MM form, `recorded_at` in that month and `values`
rows. A row needs both `metric` and `value`. Null means unavailable, and zero
is a reading. Supply a date and reason together for a restatement. Duplicate
metric readings on one closing date are rejected. Keep company-specific scalar
annotations under `custom`. The legacy report reader still uses snapshots.
Scoped observations are separately validated and are never silently combined
into a company total.

When a monthly row names a unit, check it against the linked definition,
even on an unavailable row. For example, a count of video views cannot use
`USD`. A currency row can use a three-letter uppercase code such as `EUR`.
An area may use `acre`. The report uses the definition when a unit is
omitted and withholds company-specific labels on the `units` family.

The same unit checks apply to a publication measurement or impact observation
linked to a metric. A link to a KPI instead requires its exact unit, the same
entity and a measurement period inside the KPI’s effective dates, including
the endpoints. A measurement without a definition remains a local assertion.

For a definition with a checked `calculation`, record the result as a
metric observation with the supporting records. A snapshot, publication
counter or impact quantity cannot stand in for that calculation. A null
monthly row may still mark it as unavailable.

## Survey participation

Set `calculation: survey_response_rate` on a percentage definition and on
the corresponding observation. Cite exactly one local engagement survey
in `evidence`. The two records must resolve to the same entity. Set `start`
and `end` to the opening and closing days and record the result from closing
through `retention_until`, inclusive. The survey must be closed, analysed
or archived. Both the whole response count and all disclosed cohort and
question counts must meet the survey's own positive anonymity floor.
Cohort labels must be unique within the survey and question keys within
each cohort. Cohorts may overlap. Each must leave enough people outside
it to account for the remaining responses. For example, with 30 of 38
responses, a group of 36 reporting only 20 cannot be correct. The two
remaining invitees could account for at most two further responses.
Do not include dimensions or substitute a snapshot for the reading.

The calculation divides responses by the positive invited population,
multiplies by 100 and rounds once at the observation scale, ties up.
ACME’s [January reading](../../examples/acme/metrics/observations/january-response.yaml)
records 7,895 at scale two for 30 of 38. It measures participation only.
It cannot establish independent responses or guarantee anonymity. Use
restricted files and review the floor before releasing any aggregate.

## One-off offer prices

A flat one-off offer quotes one purchase of an item or service. For example,
[Forge](../../examples/forge/commercial/plans/m42-contract.yaml) charges USD 68
per sleeve and releases at least 120 sleeves. Its 360-sleeve line totals
USD 24,480. A recurring flat subscription charges once per billing period.

For a fixed offer, `PricingPlan::one_off_offer_rate(minimum)` returns a
candidate unit price or `None` if no single rate applies. The minimum uses
whole or fractional purchase units. A usage bracket must start at one
and have no upper limit. A volume bracket must cover the whole offered
range. Either requires a zero base. A priced overage, graduated tariff
or custom negotiation cannot establish a uniform rate.
`list_price_for_units` is a list estimate and may return a base amount for
complex plans. Use validation against exact order and invoice quantities
for reconciliation.

[Relay](../../examples/flows/relay.md) charges a commission on each settled
hire. Its limit on rental days per booking concerns a separate dimension
from the monthly count of hires.
