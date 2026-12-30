# Reconcile accounts in several currencies

A `corpospec.portfolio/v1` document connects one [flow](FLOW.md) or
[group](GROUP.md) stock to a set of independently recorded account statements.
It compares each posting with its obligation in the original denomination.
It then compares total receipts and payments with the projected stock movements in the base denomination.

## Follow domestic and export receipts

From the workspace root, run the [factory model](../../examples/flows/factory.json)
with its [two accounts](../../examples/flows/portfolio-factory.json).

```sh
cargo run --locked -p corpospec-cli -- reconcile \
  examples/flows/factory.json examples/flows/portfolio-factory.json --format json
cargo run --locked -p corpospec-cli -- reconcile --portfolio-schema
```

On day two the domestic account receives 3,200 US cents.
The export account receives 1,202 and 1,358 euro cents against the same invoice.
The period quote is 5 US cents for 4 euro cents. The two receipts add up to
2,560 euro cents, worth 3,200 US cents. Both accounts together match the expected 6,400 US cents.

Try two changes separately in a copy of the statement.

- Subtract 5 from the domestic posting and add 4 to the first export posting.
  The converted sum still matches. Both accounts fail because the individual invoices differ.
- Change the day-two quote numerator from 5 to 6. Individual invoices still match.
  The converted total rises to 7,040 US cents and the portfolio fails.

## Match a store's supplier payments

The [store](../../examples/flows/portfolio-store.json) receives USD and pays a supplier in euro cents.
Use the [original group program](../../examples/flows/group-distribution.json)
so the interpreter can verify that `entity/store` owns `store--cash`.

```sh
cargo run --locked -p corpospec-cli -- group reconcile \
  examples/flows/group-distribution.json examples/flows/portfolio-store.json --format json
```

On day two the group expects the store to receive USD 8 and pay USD 6.
At 1 USD per 80 euro cents the payment is 480 euro cents. A posting of −479
instead of −480 still rounds to USD 6. The native obligation fails by one cent.
The portfolio fails even when both base totals agree.
Payments between group members appear on each owner's statement and cancel in the group balance.

## Input contract

- Name the `flow`, `scenario`, `entity`, `stock` and exact stock `unit`. Use a persistent stock.
  The run must pass its scenario checks. The statement covers all periods, including quiet ones.
- Supply 1–64 `accounts`. Each uses a distinct local account PathRef, a native `unit` and
  [ledger](RECONCILE.md) arrays `expected` and `recorded`. Each posting repeats the entity,
  account and native unit. Keep planned obligations independent of observed postings.
- Use signed, nonzero integers in each account's smallest represented unit.
  Positive amounts are receipts and negative amounts are payments.
  Reference IDs are scoped to one account. Each expected ID and each recorded ID must be unique within its own list.
  A split payment must match the obligation's period, direction and total amount.
- Supply `quotes` as an array, empty for an all-base portfolio.
  A quote has a unique `id`, native `unit`, one-based `period`, positive integer `numerator` and `denominator`,
  and a local `evidence` PathRef. Every posting and quote requires distinct evidence across the portfolio.
- Declare one quote per non-base unit and period with expected or recorded activity.
  The same quote applies to all accounts using that unit. An unused quote must still refer to
  a declared foreign denomination and a period inside the window.
  The base unit always converts one for one and cannot have a quote.
- Use exact unit identifiers, such as `USD-cent`, `USD` or `JPY`.
  Include the denomination scale in the ratio.
  For example, `USD-cent` to `USD` requires 1/100.
  The interpreter performs no currency lookup and infers no aliases or decimal places.
- At most 10,000 expected and recorded entries combined and 10,000 quotes are allowed.
  Each native amount, gross total, converted total and quote component has a magnitude limit of 2⁵³ − 1.
  The CLI accepts at most 1 MiB per file. One input may use standard input via `-`.

## Exact arithmetic and rounding

For each account and period, sum the native magnitudes separately for receipts
and payments. Repeat independently for the plan and the statement.
Multiply each gross sum by the quote numerator with a wide integer and divide by its denominator.
Round once to the nearest base unit. At an exact half, choose the even integer.
Only then sum the converted amounts across accounts.

The factory example demonstrates two rounding decisions.

| Day | Gross euro cents | Ratio | Exact US cents | Reported US cents |
| --- | ---: | ---: | ---: | ---: |
| 3 | 4,267 | 3/2 | 6,400.5 | 6,400 |
| 4 | 3,657 | 7/4 | 6,399.75 | 6,400 |

Each account period includes its quote ID, native totals, base totals and `rounding`.
Each rounding entry identifies the plan or statement, direction, remainder, denominator and whether the magnitude rounded up.
The remainder divided by the denominator gives the fractional part before rounding.
A nonzero gross sum rounded to zero produces a failed report.
Choose a finer base unit if the model needs to distinguish smaller amounts.
Rounding can conceal changes to a quote or plan that preserve a converted total.
The caller must validate quote provenance, ownership, statement completeness and the plan independently.

## Validating JSON in a host

Validate the object shape against the exported schema and decode the original bytes into the Rust type.
Do both before using the result. A typed decoder alone can accept positional arrays.
An intermediate JSON value can discard duplicate keys. The CLI checks both representations.

## Results and Rust API

An invalid statement or failed scenario stops before the report.
A valid statement with differences emits the report and returns a nonzero CLI exit status.
The top-level `periods` show projected, expected and recorded gross amounts in the base unit.
The `accounts` retain native line differences, evidence and conversion details.
An account can pass while the portfolio fails the combined projection.

Use `Portfolio::reconcile` for a standalone flow, `Portfolio::reconcile_with` for a fact resolver,
and `Portfolio::reconcile_group` for owner enforcement.
A compiled flow alone does not carry the original group ownership contract.
Inspect `Report::passed()` before relying on a result.
The report concerns movements during the selected period window.
It does not establish opening bank balances, verify market rates, revalue holdings or execute a payment.

```sh
cargo test --locked -p corpospec-ontology --features schema --test portfolio
```
