# Consolidated statements and cash reconciliation

`corpospec.consolidation/v1` closes a parent and its wholly owned direct
subsidiaries for one inclusive period. Try the [Atlas book](../../examples/flows/close/consolidation.json)
from the workspace root.

```sh
d=examples/flows/close
corpospec consolidate --schema
corpospec consolidate "$d/consolidation.json" --format json
```

[Consolidation::run](src/consolidation.rs) returns the same report to Rust
callers. Malformed input, unbalanced journals and out-of-range arithmetic fail
before reporting. A trial or elimination mismatch produces provisional statements
with `passed: false`, the affected accounts or links in `differences`, and a
nonzero CLI exit code.

## Double entry

Use signed integers in each book's native minor units. Debits are positive,
credits negative. For each account, supply the opening balance and a separately
observed closing trial balance before transferring current earnings to equity.
Opening balances must sum to zero. Revenue and expense accounts start at zero.

Each journal needs a unique ID within the book, a date inside the period and
a distinct local evidence PathRef. Order journals by date. A journal must sum
to zero, with at least two distinct accounts and one nonzero line per account.
Give every cash line a globally unique `posting` ID. Other lines omit it.
The report traces each ID to the journal and preserves the native signed amount.

The engine computes each closing balance from opening plus debits minus credits.
The reported trial is a check on that calculation. The external account kinds
are `cash`, `asset`, `liability`, `equity`, `revenue` and `expense`. Statements show
credit balances as positive liabilities, capital and revenue. Equity includes
current net income and the two translation reserves.

## Translation

The parent's reporting currency uses 1/1. Supply four evidenced rates for
each other currency. Numerator divided by denominator gives reporting minor
units per native minor unit. All subsidiaries in that currency share the rates.

| Basis | Quote date | Application |
| --- | --- | --- |
| `historical` | On or before start | Opening capital and other equity |
| `opening` | Start | Reciprocal opening debts |
| `average` | End | Period revenue and expenses |
| `closing` | End | Cash, other assets and liabilities |

Translation rounds once per account to the nearest minor unit, ties to even.
A nonzero balance cannot disappear. For each row, `translation_adjustment` is
the signed translated amount less its value at the closing rate. These
adjustments accumulate in equity. The separate `rounding_reserve` is the sum
of closing-rate rounding errors, each computed directly as rounded value
minus exact value. Both effects stay outside income. Assets must equal liabilities
plus equity before and after elimination.

## Eliminations

Declare one link per internal account. Both sides need the same link ID and
evidence, opposite counterparties and these complementary kinds.

| Debit | Credit | Scope |
| --- | --- | --- |
| `investment` | `capital` | One parent investment against each subsidiary's opening paid-in capital |
| `due_from` | `due_to` | Outstanding internal receivables and payables |
| `internal_expense` | `internal_revenue` | Internal charges for this period |

Both opening and closing values must offset exactly before rounding. Unmatched
amounts stay visible in the provisional statements. In Atlas, the subsidiary
repays EUR 5,940 of opening debt. A new EUR 1,000 unpaid service charge creates
a USD 1,100 closing reciprocal balance and matching internal income and expense.

The example closes with USD 1,904,192.22 cash, USD 225,000 liabilities,
USD 1,679,192.22 equity, a USD 406 translation reserve and a USD 1,807.78 net loss.
The reserve is already included in equity.

## Linked operating close

```sh
d=examples/flows/close
corpospec close --financing "$d/financing.json" --expansion "$d/expansion.json" \
  --consolidation "$d/consolidation.json" --policy "$d/trust.json" \
  --evidence "$d/observations.json" --as-of 2026-04-02 --html atlas.html
```

The optional HTML output needs a new path. With the `evidence` feature,
[close::evaluate](src/close.rs) checks one parent and one subsidiary with
one cash account each. The [financing](FINANCING.md) window and contiguous
[expansion](EXPANSION.md) periods must cover the book exactly. The expansion
review must be available by the verifier's reference date.

Every projected cash event must match one actual posting by ID, entity,
account, currency, date and signed amount. Extra or missing events fail.
The engine checks opening and closing cash independently. Parent closing cash
includes receipts from the selected expansion scenario. The trust policy
verifies signed observations against the actual journal cash movements.
Each standalone control must pass. Atlas has 17 movements and two confirming
sources. Provision a separate trusted policy for real use.

### Linked journal checks

A balanced entry can still misstate earnings. Crediting a loan draw to
revenue would leave the bank statement unchanged and hide the borrowing.
Once the two projected cash streams match the ledger exactly, `close`
checks the other side of each cash journal using the following conventions.
These rules apply to the linked profile only.

| Cash event | Required offset |
| --- | --- |
| Loan draw | Credit one dedicated external `liability` with zero opening balance |
| Principal repayment | Debit the same loan liability |
| Interest or loan fee | Debit `expense` |
| Priced share issue | Credit `equity` |
| Share issuance fee | Debit `equity`, reducing paid-in capital |
| Customer receipts | Credit `revenue` net of tax and credit the projected tax to one `liability` |
| Tax payment | Debit that same tax liability |
| Provider fees, operating costs and FX fees | Debit `expense` |
| Subsidiary remittance and parent receipt | Debit one `due_to` and credit its reciprocal `due_from` under the same elimination ID |

Equity proceeds, issuance fees, revenue and expenses may be allocated across
several accounts of the required kind on the same side of the journal.
The gross credits to each loan account must equal that loan's draw. Its
gross debits must equal principal paid plus principal converted. The remaining
balance must equal the outstanding loan. Parent external liabilities and
group liabilities must each cover outstanding principal. A conversion requires
one noncash parent journal on the conversion date with exactly two lines,
a debit to the loan liability and an equal credit to equity.

A classification mismatch blocks the linked close even if both signed
sources confirm the cash. The checks cover projected events and the linked
loan balances. They do not establish the business purpose of other noncash
journals or the terms of an underlying agreement.

## Limits

The ledger accepts 2–64 books and up to 20,000 accounts and journal lines
combined. Amounts, gross account movements and rate components are bounded by
2⁵³ − 1. Keep ownership and subsidiary equity fixed throughout the period.
This profile excludes partial ownership, goodwill, acquisition accounting,
unrealized inventory profit and automatic transaction remeasurement.
Source classification and completeness remain the preparer's responsibility.
Cash confirmation does not authenticate noncash entries, opening balances,
ownership or FX quotations.
