# A hosted notebook subscription from signup to shutdown

A small team offers a hosted notebook for USD 15 per workspace per month.
How much service can the team deliver if support takes half its onboarding
time for four months? If the team retires the product instead, when can it
close the service?

The [subscription program](../../examples/flows/subscription.json) runs three
ten-month scenarios using [Value flows v1](FLOW.md). All records are synthetic.
Run it from the workspace root.

```sh
cargo run --locked -p corpospec-cli -- flow run examples/flows/subscription.json \
  --format json > subscription-run.json
cargo run --locked -p corpospec-cli -- flow compare examples/flows/subscription.json \
  --format json > subscription-comparison.json
cargo test --locked -p corpospec-ontology -p corpospec-cli --test subscription
```

The first report contains the period balances, individual rule steps, pending
deliveries and 49 checks. The comparison adds signed differences from
`normal`. The table converts the program's integer US cents to dollars.

| Outcome | Normal | Constrained | Sunset |
| --- | ---: | ---: | ---: |
| Waiting at the end of month 4 | 4 | 8 | 4 |
| Active at the end of month 10 | 14 | 14 | 0 |
| Subscriber-months delivered | 90 | 64 | 16 |
| Billed | $1,350 | $960 | $240 |
| Collected | $1,125 | $735 | $225 |
| Written off | $15 | $15 | $15 |
| Outstanding | $210 | $210 | $0 |
| Completed erasures | 1 | 1 | 8 |
| Service closed | No | No | Month 9 |

The two continuing services end with the same account count. The constrained
team collects USD 390 less because it delivered 26 fewer subscriber-months.
Each service has 14 invoices due to settle in month 11. The report lists
these in `pending`, outside the cash balance.

## How a month works

1. **Settle earlier work.** Record cash from prior authorizations. Apply
   write-off decisions to previously failed invoices before retrying the
   remainder. Complete any customer erasures due this month.
2. **Apply account changes.** A pause moves an active account to
   `paused`, where it receives no service and incurs no new charge.
   A resume consumes a paused account. A cancellation removes an active
   account permanently and opens an export and erasure obligation.
3. **Allocate the team.** Up to three of 15 prospects sign up each month.
   Activation takes four of the eight available hours. In `constrained`,
   one priority support case consumes four hours each month from 1 through 4.
   Waiting accounts carry over. Unused hours and unfulfilled monthly event
   instructions expire.
4. **Serve and bill.** The `serve` rule consumes and returns one active
   account per batch and records one subscriber-month. Each rule runs once
   per period, so the returned account can receive service again next month.
   Billing consumes the unbilled delivery and opens a USD 15 invoice.
5. **Collect.** The processor declines one new charge in month 2 and two
   in month 4. Each authorization takes one month to settle. The first
   rejection succeeds on retry in month 3 and pays in month 4. In month 5
   one rejected invoice is written off and the other retries successfully.
   That last receipt arrives in month 6, even if service has stopped.

One account pauses in month 2 and resumes in month 3. Another active account
cancels in month 3. An account pauses in month 4 and resumes in month 6
only in the continuing scenarios. The tests also exercise a single account
so another subscriber cannot absorb a stale resume request.

## A shutdown has work left to do

In `sunset`, the team stops acquisition, activation and service before
month 5 delivery. Three prospects remain uncontacted. Four waiting signups
are turned away. Six active workspaces and one paused workspace enter
offboarding. The earlier cancellation already completed erasure in month 4.

| Month end | Waiting for export | Exported, awaiting erasure | Unpaid invoices | Closed |
| --- | ---: | ---: | ---: | --- |
| 5 | 5 | 2 | 1 | No |
| 6 | 3 | 2 | 0 | No |
| 7 | 1 | 2 | 0 | No |
| 8 | 0 | 1 | 0 | No |
| 9 | 0 | 0 | 0 | Yes |

A separate export team handles two workspaces per month. Each export
schedules erasure one month later. The `exiting` stock stays open throughout
that delay. Month 8 shows why checking an empty export queue alone would close
the service too early. The `terminate` rule consumes the single `operating`
token only after all signups, subscriptions, exits and invoices have cleared.
The closed balances remain stable in month 10.

## Verify the model

The [Rust tests](tests/subscription.rs) derive expected values directly from
the schedule and price. They check these identities at every monthly close.

```text
15 = prospects + waiting + declined-signups + active + paused + exiting + erased
churned + retired = exiting + erased
billed = 1500 × delivered = cash + written-off + 1500 × outstanding
```

Two counterexamples independently extend the export delay to three months
or the settlement delay to six. Each leaves a single obligation due in
month 11. The checks fail and the service stays open. The [CLI comparison test](../corpospec-cli/tests/subscription.rs)
checks every reported run against the Rust SDK and verifies signed differences.

This example counts interchangeable accounts, with a single price and full
months of service. It assumes every remaining retry succeeds. It omits
individual identities, payment disputes, tax, proration, costs and profit.
The export delay is a scenario assumption. Simulated exports, erasures and
receipts provide no evidence that a provider carried them out.
