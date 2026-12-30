# Reconcile a value flow

The factory ships two kits each day from day two through day four.
The [ledger](../../examples/flows/reconcile-factory.json) lists four sales and five payments.
Two transfers of 1,200 and 2,000 US cents settle sale A.

Run from the toolchain root.

```sh
cargo run --locked -p corpospec-cli -- reconcile \
  examples/flows/factory.json examples/flows/reconcile-factory.json
cargo run --locked -p corpospec-cli -- reconcile --schema
```

Change the first payment to 700 and the third to 3,700 in a local copy.
Day two still brings in 6,400 cents. The report flags both sales.
Use `--format json` or `--format yaml` to see every evidence reference.
Either file can come from standard input with `-`. Use `--corpospec-dir` to resolve [flow inputs](FLOW.md).

## Ledger contract

`corpospec.reconcile/v1` covers one complete scenario window, one non-renewing stock and one account.
The ledger names the `flow`, `scenario` and `stock` by ID and uses the stock's exact `unit`.
Supply the owning `entity` and `account` as local PathRefs. The entity starts with `entity/`.
Every observed entry repeats this scope so an accidental mix of accounts, entities or units fails.

- `expected` contains one row per obligation with a unique `id`, a one-based `period` and a signed `amount`.
- `recorded` contains one row per independent posting with its own `id`, an `expected_id`, period, signed amount, entity, account, unit and unique `evidence` PathRef.
- A positive amount increases the stock. A negative amount decreases it. Use exact integers and omit zero entries.
  Each amount and each gross total per period must fit within ±(2⁵³ − 1).
- Each payment can settle one obligation. Multiple payments can share an `expected_id`.
  Preserve unmatched references so the report identifies extra payments.
- Transaction IDs follow the same syntax as flow identifiers. PathRefs are local to the selected company.
  The CLI accepts up to 1 MiB per file and the engine accepts up to 10,000 rows across both lists.

## What the report proves

1. The selected scenario passes its own checks. The interpreter resolves each distinct company input once.
2. Each period compares projected, expected and recorded receipts and payments separately.
   Inputs leave on dispatch. Outputs arrive after the rule delay. External events arrive at the start of the period.
   Opening balances and amounts due beyond the horizon do not count as movements.
3. Each obligation must have matching postings. Every part must arrive in the expected period and direction.
   Their signed sum must equal the obligation. Equal and opposite differences cannot cancel across references.

A difference emits a report with `passed: false` and a nonzero exit.
Invalid data, duplicated IDs or evidence, mixed scopes and failed scenario checks stop before the report.
The Rust API exposes `Ledger::reconcile` and `Ledger::reconcile_with` for hosts with an explicit fact resolver.

## Relating bank records to postings

Map a [bank transaction](../../schemas/bank-transaction.schema.json) to a posting at the import boundary.
Use its `id` as evidence and its `bank_account` as the account. Verify ownership from the account register.
Choose booking or value dates consistently and map them to the scenario calendar.
Map the signed amount and currency to the stock's exact unit using the original decimal source.
Reject values that require rounding. A floating-point bank amount alone cannot guarantee an exact conversion.
Keep descriptions, payment references and counterparty details out of the ledger.

The sample uses fictional evidence IDs. The engine checks reference syntax and uniqueness.
It does not fetch bank records, verify their authenticity, establish account ownership or approve transfers.
The caller supplies those controls, complete statements and the link from each posting to the appropriate obligation.
Keep inputs and reports private.
