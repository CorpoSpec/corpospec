# Cross-border expansion

An `Expansion` compares demand and treasury scenarios for one local operator
and its parent. The operator sells one homogeneous offer per period. The input
format is `corpospec.expansion/v1`. Run the
[Atlas case](../../examples/flows/close/expansion.json) from the repository root.

```sh
corpospec expand examples/flows/close/expansion.json
```

Atlas sells software through a German subsidiary. The example uses invented
thresholds and rates. A country code selects no legal or tax rules. Supply a
reviewed policy, its evidence reference and the approvals your business needs.
The program verifies declared dates, references and arithmetic. It cannot
establish the authenticity of evidence or determine which requirements apply.

## Read the decision

Amounts in the table are minor units. Contribution and closing cash are in
EUR cents. Parent receipts are in USD cents.

| Scenario | Orders | Contribution | Closing cash | Parent receipts | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| launch | 100 | 700,000 | 1,100,000 | 653,400 | Pass |
| retain | 100 | 700,000 | 1,700,000 | 0 | Pass |
| slow | 30 | 158,100 | 1,100,000 | 63,271 | Hold |

The local account starts with 1,000,000. For `launch`, customer receipts of
1,100,000 include 100,000 of tax. Processing costs 25,000. Delivery and fixed
costs total 275,000. Of the 600,000 available above the reserve, 6,000 pays
the FX fee. The parent receives 594,000 × 11/10 in its account. The separate
[consolidation journal](../../examples/flows/close/consolidation.json)
classifies this remittance as settlement of an intercompany balance.

Change `selected` to `slow` to see both minimums fail. Alternatively, change
the second `service-readiness` window to start on March 2. March 1 becomes
the first uncovered day, blocking even the high-volume scenario.

## Evaluate a plan

- Declare different entities and countries, a native account and an explicit
  currency per entity. Use `entity/<id>` for entities and lower-case simple IDs
  for accounts, periods, gates and scenarios. Each scenario supplies one order
  count per period in the same order. Periods must be contiguous and inclusive.
  All dates use `YYYY-MM-DD`.
- Declare at least one gate for each phase. `operate` requires continuous
  coverage of every period. `registered` applies to the whole period from the
  threshold crossing onward. `remit` requires coverage on the settlement date
  only when local cash is released. The readiness table shows the first gap
  for each gate, including inactive gates. Only applicable gaps block a scenario.
- Each gate has an owner PathRef. Sort its windows by start. An approval can
  cover days from the later of `from` and `approved_on` through `through`.
  Approvals dated after `reviewed_on` do not count. Overlapping and adjacent
  windows can provide continuous coverage. An empty list supplies no coverage.
  Give the policy, each approval window and each quote distinct evidence PathRefs.
- Add `price × quantity` and the order count to the respective opening
  counters. Reaching either configured threshold, including equality, applies
  `after` to every order in that period. Otherwise `before` applies. Provide
  at least one threshold. Use zero for a trigger active from the first period.
  To represent a within-period rule change, split the period. Start a new
  program for a new accumulation window.
- `no_collection` requires a zero rate. `exclusive` adds tax to the quoted
  price. `inclusive` extracts tax as `price × rate_bps / (10000 + rate_bps)`.
  Processing applies to each customer's gross payment plus a fixed fee per
  order. Contribution subtracts tax, processing, delivery and fixed costs.
  A period with zero orders still incurs fixed costs.
- The operator must meet `reserve` at each close. The requested release is
  `remit_bps` of the excess, rounded down, including any surplus opening cash.
  Subtract the FX fee from the release before applying the quote. Quotes are
  **parent minor units per local minor unit**, issued by both the review and
  settlement dates and valid through settlement. Matching currencies require
  no quote and a zero conversion fee.
- Check `minimum_contribution` in local units and `minimum_receipts` in
  parent units across the horizon. Contributions can be negative. A held
  scenario remains visible as a hypothetical projection. Only a passing
  selected scenario emits postings. A later hold suppresses the entire batch.

## Cash trace and limits

`Expansion::run` returns an owned `Report` with `passed`, scenario results,
policy, quotes, readiness and `postings`. It performs no transfers. Each
posting uses the period end, the account's currency and a signed amount.
IDs are `<program>-<period>-<leg>`. The local legs are `sales`, `tax`,
`processor`, `cost`, `fx-fee` and `remit`. The parent leg is `receipt`.
Zero legs are omitted. Match these against independently recorded movements.
A closing balance alone cannot establish that the components agree.

This model assumes same-period collection and payment. It has no intraperiod
liquidity test, receivables aging, refunds, tax filing calendar or automatic
classification of remittances. For those cases, model timing and ownership in
additional flows or journals.

The program accepts 1–120 periods, 1–32 scenarios, 1–64 gates and up to
64 windows per gate. Monetary amounts, counts, FX ratio components and
results must stay within ±(2^53 − 1). Rates use integer basis points up
to 10,000. Tax and processing round per order. FX fees and conversions
round once per period. Except for the downward release limit, fractions
round to nearest with ties to even. Inspect `rounding` for the remainder,
denominator and direction. An invalid, stale or reversed quote, a missing
required quote, or a positive release converting to zero invalidates the plan,
even in an alternative scenario.
