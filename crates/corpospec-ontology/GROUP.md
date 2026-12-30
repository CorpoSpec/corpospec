# Group flows v1

A group connects separate [value flows](FLOW.md) through explicit transfers.
Each entity owns its stock balances. A transfer exchanges whole batches between two owners.
Every leg settles together or the batch waits.

## Follow one kit from the factory to a customer

The [distribution example](../../examples/flows/group-distribution.json) models two companies over three days.
A factory assembles up to two kits each day. A store has four orders and pays the factory USD 3 per kit.
The store can sell up to two kits each morning for USD 8 each. The factory supplies the store after retail closes.

Run from the workspace root.

```sh
cargo run --locked -p corpospec-cli -- group run examples/flows/group-distribution.json
cargo run --locked -p corpospec-cli -- group schema
```

| Day | Sold that morning | Kits transferred at close | Factory cash | Store cash | Group cash |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 0 | 1 | USD 3 | USD 2 | USD 5 |
| 2 | 1 | 2 | USD 9 | USD 4 | USD 13 |
| 3 | 2 | 1 | USD 12 | USD 17 | USD 29 |

Day two brings in USD 8 from one customer. The internal payment of USD 6 changes the owner of the cash.
Adding store and factory receipts would overstate collections from customers.

The second scenario adds USD 1 to store cash on day one. The store can then buy both kits that evening.
After three days the group has made four sales and holds USD 38. The increase includes the extra dollar of opening funds.

## Reconcile the store

The [store ledger](../../examples/flows/group-store-ledger.json) supplies five expected movements and six separate observations.
Two USD 8 receipts settle the final day's sales. All amounts use whole USD in this example.

```sh
cargo run --locked -p corpospec-cli -- group reconcile examples/flows/group-distribution.json \
  examples/flows/group-store-ledger.json --format json
```

The [ledger contract](RECONCILE.md) checks the selected scenario, unit, individual postings and gross movements by period.
Group reconciliation also requires the stock owner to match the ledger entity.
For example, `store--cash` belongs to `entity/store`. The owner ledger includes both directions of internal transfers that affect its stock.
Try recording USD 9 of sales and USD 7 of payments on day two. The net change still equals USD 2, but both movements fail reconciliation.

The observations are fictional. The operator must establish ownership of actual accounts and verify the evidence behind every posting.

## Group program

- Supply a JSON object with `version` set to `corpospec.group/v1`, an `id`, an `entities` array and a `transfers` array.
  Each CLI input must be a regular file or standard input (`-`) of up to 1 MiB. Only one input may use standard input.
- Include 2–64 self-contained flow programs. The flow ID identifies its owner. Use a distinct lowercase entity slug for each owner.
  Use the same period unit, scenario IDs, scenario order and corresponding horizons across owners.
- Keep stock names, conditions, calculations, events and checks local to one owner.
  Resolve company facts before composing programs. The group interpreter has no shared document namespace.
- Supply 1–256 transfers. Each names a unique `id`, distinct declared owners `from` and `to`, and a nonnegative integer batch `limit` per period.
  Supply at least one outgoing leg in `send`. Use `receive` for any reciprocal legs. Omit it for a one-way transfer.
- Each leg has a `stock` and a positive integer `amount` per batch. List each stock at most once across both directions.
  Both owners must declare that stock as persistent with the same unit. The engine cannot convert units or exchange currencies implicitly.
- Reserve `--` as the separator between owner and local ID. Owner and transfer IDs cannot contain it.
  The compiled stock and rule IDs, including the owner prefix, must fit the 64-byte flow limit.
  Both the individual and combined programs must fit the [flow execution limits](FLOW.md).

## Execution order and outputs

Each scenario starts independently. The engine applies opening events and scheduled deliveries, then runs each owner's local rules in order.
Next it processes the transfers in declaration order. The batch count cannot exceed the limit or any available input on either side.
A later transfer can use the proceeds of an earlier one. Local rules can use those proceeds from the next period.
Checks inspect balances after all transfers.

The report labels owner balances with a dot, for example `store.cash`.
Each period lists local steps, transfers by counterparty, quantities settled and any limiting stocks.
The `consolidated` object sums each closing stock by exact stock ID and unit.
Internal transfers cancel because each debit has an equal credit in the same period and unit.
Pending deliveries remain separate. Consolidation covers quantities only. It does not value inventory, recognise profit or perform statutory accounting.

A valid run with failed owner checks emits a report and exits unsuccessfully. An invalid input produces no report.
The Rust API exposes `Group::run`, `Report::passed`, `Group::reconcile` and `Group::compile`.

## Inspect or reuse the compiled program

```sh
set -o pipefail
cargo run --locked -p corpospec-cli -- group compile examples/flows/group-distribution.json |
  cargo run --locked -p corpospec-cli -- flow compare - --format json
cargo test --locked -p corpospec-ontology -p corpospec-cli --test group
```

Compilation converts local IDs to `owner--name` and each transfer to one balanced rule.
The CLI checks executable arithmetic before emitting the joint flow. Use `group run` to evaluate targets and inspect consolidated totals.
Keep the original group program for owner checks. A standalone compiled flow carries qualified names without the group ownership contract.
