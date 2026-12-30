# Period adjustments

Northstar collected an advance for three months of support, has internal stock
left on hand, and owes for January utilities. Its [January worksheet](../../examples/flows/group-close/adjustments.json)
recognizes the period's income and costs while preserving all three cash postings.

From the repository root, choose unused output paths.

```sh
plan=examples/flows/group-close/adjustments.json
corpospec adjust --schema
corpospec adjust "$plan" --events movements.json --html review.html
corpospec adjust "$plan" --format json > review.json
```

The result uses USD cents. Each amount in the middle column changes net income.

| January calculation | Effect | How to check |
| --- | ---: | --- |
| Support earned | +31,000 | 31 of 90 days on a 90,000 advance |
| Depreciation | −27,900 | 31 days at 900 after deducting residual value |
| Impairment | −4,200 | Reduce the lathe from 64,200 to 60,000 after depreciation |
| Amortization | −17,000 | 17 of 60 days on a 60,000 license |
| Invoice remeasurement | +500 | 10,000 EUR cents at 11/10 versus a 10,500 carrying value |
| Prior accrual reversed | +2,000 | Clear the December liability on January 1 |
| Current accrual | −3,000 | Record utilities payable and propose a February 1 reversal |
| Prior internal margin released | +4,000 | Four units sold with 1,000 deferred per unit |
| New internal margin deferred | −6,000 | Four units remain at a margin of 1,500 each |

Net income moves from 35,000 to 14,400. Cash stays at 660,000.
Adjusted assets of 861,000 equal liabilities of 62,000 plus equity of 799,000.

## Two trials and an audit trail

`corpospec.adjustments/v1` contains a `book` using the existing
[consolidation contract](CONSOLIDATION.md), 1–512 `rules`, and `trials`
with one independently observed adjusted amount per account in every entity.
Include unchanged and zero balances. Use signed native minor units, with debits
positive and credits negative. Both trials precede the transfer of earnings to equity.

[Adjustments::run](src/adjustments.rs) returns `before`, `schedules`, `adjusted`
and `after`. Each schedule records its rule, calculation, controlled balance
before and after the adjustment, and a balanced two-line journal for nonzero
changes. The first line changes `balance`. The offset goes to `income`.
Only reversals post before the original journals on the first day. All other
adjustments post after them on the last day. No rule can post to cash.

Save the `adjusted` object as JSON and run `corpospec consolidate` on it to
reproduce `after`. A pass requires both consolidations to pass. Trial mismatches
stay visible under `differences` in the affected report and cause a nonzero exit.
Invalid schedules or missing controls stop evaluation. The optional `--events`
file contains expected cash movements only on a pass. It provides no independent
confirmation of the accounting assumptions.

Use distinct rule IDs and local evidence references for every rule, prior
schedule, quote and adjusted trial. Keep them separate from the original
evidence. Supply records from a reviewed snapshot. The engine checks references
and amounts without opening evidence files or posting to an accounting system.

## Treatment rules

- **Deferred revenue, depreciation and amortization.** Specify inclusive dates
  overlapping the period. Use a dedicated liability and revenue for a service
  advance, or an asset and expense for a cost. Depreciation deducts a nonnegative
  residual smaller than cost. Round the cumulative allocation through each
  boundary to nearest with ties to even, then take the difference. This preserves
  the last minor unit. Opening carrying value must match the schedule. For a new
  item, the full amount may instead be funded by its start date.
- **Impairment.** Write an asset down to its nonnegative recoverable amount if
  lower. This test may follow depreciation or amortization on the same account
  once, in rule order. Otherwise use one treatment per controlled balance.
  For future periods supply a revised prospective schedule after a write-down.
- **Accrual and reversal.** Charge expense against an unused liability.
  The next day's proposed reversal has no current-period effect. Use a separate
  `reversal` rule in the next book, citing the previous day's accrual and the
  entire untouched opening liability. Use separate liability accounts for
  overlapping accruals.
- **Remeasurement.** Enter positive outstanding foreign minor units for an
  external receivable or payable. The dated quote gives native minor units per
  foreign minor unit at close. Equivalent reporting-currency cross rates must
  agree exactly, including with consolidation rates. Round once to nearest with
  ties to even. The offset goes to an FX expense account, with gains as credits.
  Consolidation translation reserves remain separate.
- **Internal inventory.** Use a group worksheet in reporting currency for both
  entities. Dedicate one lot per internal revenue and expense elimination link.
  The seller must relieve inventory directly against production cost. Match
  gross receipts, invoices and cost relief by day and whole quantity. Capitalize
  remaining stock on or after the last purchase date. The buyer carries
  unsold stock at transfer price by debiting inventory and crediting
  a separate cost account. The engine derives whole unit prices from the matched
  transfer and seller cost. It credits a dedicated contra-asset for unsold
  margin and debits the buyer's cost account. For a prior lot, supply the
  opening quantity, unit cost, transfer price, remaining count and prior evidence.
  The opening gross stock and allowance must agree. Credit cost as units leave
  stock. Gross stock changes require dedicated two-line stock and cost journals.

Amounts and counts are bounded by ±(2⁵³ − 1). Both runs use the consolidation
size limits. This profile assumes uniform lots with positive margins and
straight-line recognition. It does not infer performance obligations,
recoverability, stock counts, taxation or the completeness of the supplied rules.
Keep group-only inventory entries separate from statutory entity ledgers.
