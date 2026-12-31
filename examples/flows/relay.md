# Reconcile Relay’s May 2026 commissions

Run from the repository root with a debug CLI build.

```sh
cargo build --locked -p corpospec-cli
target/debug/corpospec flow run examples/flows/relay.json --corpospec-dir examples/relay
python3 scripts/check_relay.py
```

[The flow](relay.json) covers one settlement cycle. The [pilot policy](../relay/governance/decisions/0001-return-window.md)
uses a USD 100 hire price, a USD 15 commission on each settled hire and a
48-hour review window. A full reversal cancels the entire fee. The batch
includes returns through May 29. Relay issued invoices on May 31, received
the provider’s deposits on June 2 and recorded the [close](../relay/knowledge/meetings/2026-06-03-settlement.yaml)
on June 3.

| Depot | Captures | Full refunds | Settled hires | Host share (USD) | Relay fee (USD) |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Copper Yard](../relay/financials/subledger/invoices-issued/may-copper-yard.yaml) | 80 | 4 | 76 | 6,460 | 1,140 |
| [Reed Quay](../relay/financials/subledger/invoices-issued/may-reed-quay.yaml) | 40 | 2 | 38 | 3,230 | 570 |
| Total | 120 | 6 | 114 | 9,690 | 1,710 |

The provider captured USD 12,000 and refunded USD 600. The remaining
USD 11,400 equals host payouts plus Relay’s commission. Only USD 1,710
entered Relay’s commission account. The flow shows several independent
calculations of the same fee. Adding those balances would count it repeatedly.

[The check](../../scripts/check_relay.py) verifies the 29 source values,
scope and dates, recomputes 15 assertions, and reconciles each deposit to
its invoice. It changes copies of the input records and programs to check
that discrepancies surface. For example, exchanging the deposits preserves
USD 1,710 while leaving two invoices incorrectly paid.

Reassigning both a capture and its full refund to another depot preserves
every net quantity, total and refund percentage across the batch. All 15
arithmetic checks can still pass. The separate check compares each depot’s
gross counts with the reviewed fixture and rejects the reassignment.

Use `--examples-root PATH` to check a matching example export containing
`relay/`. The mutation tests expect the published YAML field spelling.
The exercise uses monthly observations and invoices. It cannot verify
individual return times, prove the provider paid each host or establish
profit after processing costs.
