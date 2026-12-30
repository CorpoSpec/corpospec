# Financing a company

Run the synthetic Atlas plan from the repository root.

```sh
corpospec finance examples/flows/close/financing.json
cargo test --locked -p corpospec-ontology financing
```

The Rust entry point is `corpospec_ontology::financing::Financing::run`.
It produces a cap table, issuance valuations, loan balances, monthly debt
service and signed cash postings for one entity, account and currency.
The program models proposed events. Execution never issues shares, transfers
money or confirms a lender's approval.

## Read the Atlas results

[Atlas](../../examples/flows/close/financing.json) opens with $200,000 and
8 million shares outstanding against 12 million authorized. A $300,000 loan
costs $3,000 up front. The February investor buys 2 million shares at $0.75
each, implying $6 million pre-money and $7.5 million post-money. The $30,000
issuance fee reduces the cash raised. Founders keep their 7.2 million shares
and go from 90% to 72% ownership. Employees move from 10% to 8%. The investor
owns 20%.

| 2026 close | Interest paid | Principal paid | Outstanding | Financing-only cash | Runway at $120,000/month |
|---|---:|---:|---:|---:|---:|
| Jan 31 | $2,420.55 | $25,000 | $275,000 | $469,579.45 | 3 months |
| Feb 28 | $2,004.11 | $25,000 | $250,000 | $1,912,575.34 | 15 months |
| Mar 31 | $2,017.12 | $25,000 | $225,000 | $1,885,558.22 | 15 months |

The ten cash movements map to `finance-…` postings in the
[consolidation journal](../../examples/flows/close/consolidation.json).
The journal also includes a separate receipt from the European subsidiary.
It charges the origination fee to expense and the issuance fee to paid-in
capital. Those classifications are assumptions of this example.

## Execution rules

Use version `corpospec.financing/v1`. Amounts and prices are integer minor
units, so 75 represents $0.75 in USD. Use whole shares and annual interest in
basis points. All monetary balances, share counts, valuations and individual
amounts must fit 0 through 9,007,199,254,740,991. Arithmetic uses wider
intermediates. The engine rejects unsupported precision or overflow.

Declare 1–120 complete calendar months, inclusive ISO dates, at most 256
opening holders and 256 events. IDs use lowercase letters and digits with
single internal hyphens or underscores. Use `entity/<id>`, a three-letter
uppercase currency and a distinct ID for each event. Event IDs have 103
bytes available, other IDs have 128. The output permits up to 10,000 cash
postings. The opening cap table may be empty. Every named holding must be
positive and unique.

1. Process dated events in order, preserving input order for ties. Reject
   events outside the window. An `issue` adds shares to the named investor.
   Each issuance must fit the remaining authorization. Multiplying the share
   price by the outstanding counts before and after the event gives the two
   implied valuations. Ownership basis points round to nearest, ties to even.
   `change_bps` subtracts the displayed opening percentage from the closing
   percentage. Exact share counts govern ownership and may yield rounded
   percentages that sum slightly above or below 100%.
2. A `draw` creates a loan with 1–600 monthly instalments and a fixed rate of
   0–10,000 basis points. Both funding events post gross cash first and then
   a separate fee strictly smaller than proceeds. Zero movements are omitted.
3. At month end, after all dated events, service loans in draw order. For each
   loan, pay interest before principal, using available cash. Interest accrues
   on outstanding principal from draw day or month start through month end,
   inclusive. Apply Actual/365 fixed even in leap years. Round
   `principal × annual_bps × days / 3,650,000` once per loan per month to the
   nearest minor unit, ties to even.
4. The draw month counts as instalment one, even for a short first month.
   Cumulative principal due is
   `floor(original × min(elapsed, term) / term)`. Subtract payments already
   made to find the current due amount. This clears rounding residues at
   maturity. Unpaid amounts carry forward. Unpaid principal continues to
   accrue simple interest after maturity. Interest arrears never compound.
5. Check month-end minimum cash and whole months of runway
   (`floor(closing_cash / monthly_burn)`) and the highest principal during
   the month against the maximum. Equal thresholds pass. The positive burn
   assumption only estimates runway. It produces no cash postings and does
   not forecast future debt service, revenue or operating outflows.

Malformed plans return an error. A valid plan with a shortfall or covenant
breach returns its history with `passed: false`, even after later recovery.
A loan with future instalments can remain outstanding at a successful close.

## Exercise a conversion

In a copy of the Atlas plan, add `"conversion_price": 50` to the draw and
append this event to `events`.

```json
{"kind":"convert","id":"exchange","date":"2026-03-01","loan":"term"}
```

The lender receives 500,000 shares for $250,000 remaining principal. March
cash stays at the February close. There is no March loan payment or new cash
receipt. The conversion requires a contractual price, a performing loan,
the first day of a later month and enough authorized shares to exchange the
entire remaining principal into whole shares. A changed plan requires a
corresponding journal before reconciling its postings.

The model starts without prior loans and uses one class of shares. Variable
rates, collateral, warrants, tax, refinancing and liquidation preferences
require additional models. Runway here measures only this account under
these financing events. Review other cash movements before drawing any
company-wide conclusion.
