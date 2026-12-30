# Value flows v1

A value flow describes how a company transforms limited inputs into outcomes over time.
A **stock** counts something in one unit. A **rule** consumes and produces stock in whole batches.
A **scenario** supplies outside events and checks the resulting balances.
The executable profile uses the identifier `corpospec.flow/v1`.

## Start with a question

How many orders can a factory ship in four days?
The [assembly program](../../examples/flows/factory.json) starts with twelve orders, 36 parts and 120 minutes of work per day.
Each kit takes three parts and an hour to assemble. Inspection delays availability by one day.
Shipping handles three kits per day and collects 3,200 US cents per kit.

Run these commands from the workspace root.

```sh
cargo run --locked -p corpospec-cli -- flow compare examples/flows/factory.json
cargo run --locked -p corpospec-cli -- flow run examples/flows/sponsorship.json \
  --corpospec-dir examples/creator-acme --format json
cargo run --locked -p corpospec-cli -- flow schema
```

| Day four | Regular | One extra hour on days 1–3 | Difference |
| --- | ---: | ---: | ---: |
| Orders waiting for assembly | 4 | 1 | −3 |
| Kits in inspection | 2 | 2 | 0 |
| Kits shipped | 6 | 9 | +3 |
| Cash collected in US cents | 19,200 | 28,800 | +9,600 |

The extra hours improve throughput. To estimate profit, model wages and parts costs too.
Counting shipments alone cannot establish that overtime pays for itself.

## Follow one order through collection and reuse

In the [order-to-cash case](../../examples/flows/order-to-cash.json), a workshop buys one set of parts per order for USD 10.
Parts arrive the next morning. A team has four working hours per day. Each kit requires two hours and one day in inspection.
Dispatch needs a reusable crate. A sale returns USD 16 two days later. The empty crate returns three days after dispatch.
Receipts can fund the next purchase.

```sh
cargo run --locked -p corpospec-cli -- flow compare examples/flows/order-to-cash.json
```

| Day twelve | Opening cash | Crates | Kits delivered | Cash received after the horizon | Closing cash |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current | USD 30 | 2 | 7 | USD 16 | USD 6 |
| More crates | USD 30 | 4 | 11 | USD 64 | USD 22 |
| More cash | USD 60 | 2 | 8 | USD 32 | USD 36 |
| Both | USD 60 | 4 | 12 | USD 0 | USD 132 |

Extra crates alone allow four more deliveries. Extra cash alone allows one.
Only the combined scenario delivers all twelve by the deadline.
The closing balances include the opening funds. They exclude wages and the cost of obtaining extra crates.

The [conformance test](tests/order_to_cash.rs) reconciles every day of all four scenarios.
Every order must be waiting, in transit, in production, ready or delivered.
Every crate must be available or away. Cash plus unsettled invoices and purchase payments must equal opening funds plus billed revenue.

## Author a component in Rust

The [dispatch component](examples/dispatch.rs) builds a program from routes, a fleet and a reservation policy.
It reserves a third of the fleet for rural routes, then releases unused vans to the city queue.
Run the reviewed producer explicitly and pipe its output to the CLI.

```sh
set -o pipefail
cargo run --locked -p corpospec-ontology --example dispatch |
  cargo run --locked -p corpospec-cli -- flow compare - --format json
```

The regular fleet delivers 12 of 15 loads in two days. Three extra vans on day one clear all 15.
Use `Flow::run()` in a Rust application, or implement a local snapshot reader with `Flow::run_with`.
The engine returns every scenario on success. Inspect `Run::passed()` for target failures.
Any language can emit the same JSON program. Keep programs outside the company document tree.

## Normative input

Use a JSON object with `version`, `id`, `period_unit`, `stocks`, `rules` and `scenarios`.
The CLI accepts a regular file or standard input (`-`). The maximum program size is 1 MiB.
Use `flow schema` for the structural JSON Schema. The following semantic checks also apply.

- Use 1–64 ASCII letters, digits and internal hyphens for identifiers and units. Names are case-sensitive.
  Give each stock, rule and scenario a unique ID within its collection. References must resolve to declared stocks.
- Use one consistent period unit and one unit per stock. Use separate stocks for different currencies, locations, grades or legal owners.
  Represent smaller units explicitly, such as minutes or cents. The engine does no implicit unit conversion or dimensional analysis.
- Quantities and intermediate results must be integers between 0 and 9,007,199,254,740,991 inclusive.
  Use an explicit liability stock to represent obligations. Record unpaid amounts there when cash runs out.
- Each stock declares an `opening` amount and a `unit`. Set `renew` to true for capacity that resets each period.
  By default balances carry forward.
- A rule declares a batch `limit` and at least one port across `inputs` and `outputs`.
  Each port names a `stock` and a positive `amount` per batch.
  Each side may reference a stock once. A rule can consume and produce the same stock.
  A source with no inputs must have an explicit limit like every other rule.
- Optional `conditions` test a stock against an inclusive `min`, `max` or both. Each stock may occur once per rule's conditions.
  A rule with outputs can specify a `delay` of 0–3,660 periods. The default is zero.
- A scenario declares `periods` (1–3,660). Optional `events` add a quantity (`add`) to a `stock` in a one-based `period`.
  Optional `checks` assert inclusive bounds on a closing stock in a specified period.
  Both require periods inside the scenario. Equal minimum and maximum values enforce equality.
- Omitted lists default to empty where the schema permits omission.
  Reject unknown or duplicate keys, unsupported versions, unresolved references, inverted ranges and invalid arithmetic.

### Bindings and code

An amount is an integer, a fact or a calculation. The [sponsorship program](../../examples/flows/sponsorship.json)
reads the deal value from Creator ACME. It splits the amount at signature and models collection after delivery and review.

```json
{"calc": [
  {"fact": {"document": "creator/sponsorships/2026-q2-techbrand", "pointer": "/deal_value/amount"}},
  {"literal": 2},
  "exact_div"
]}
```

A direct fact uses the inner object with `document` and `pointer`. Resolve each distinct pair once across the entire run.
The reference CLI reads `<document>.yaml` relative to `--corpospec-dir` (default `.corpospec`).
Use local PathRefs up to 256 bytes. Use JSON Pointers starting with `/`, up to 512 bytes, without control characters.
Use `~0` for a tilde and `~1` for a slash inside a key.
The source ID must match. Missing data, decimal numbers and strings fail, including a quoted integer.
Run the document validator separately to check currency, entity, status and other context before relying on a calculation.

A calculation uses 1–64 instructions in postfix order. Push a literal or a fact.
A rule limit can also push a current stock value with `{"balance":"inventory"}`.
Each operator pops the right operand, then the left, and pushes one result. Finish with exactly one value.

| Operator | Result |
| --- | --- |
| `add`, `sub`, `mul` | Sum, difference or product within the integer range |
| `min`, `max` | Smaller or larger operand |
| `floor_div`, `ceil_div` | Quotient rounded down or up |
| `exact_div` | Quotient only if the remainder is zero |

Division by zero, negative results, overflow and incorrect operand counts fail the run.
Only rule limits can read changing balances. The compiler checks their operands and references even if a condition blocks dispatch.

## Execution and audit

Start each scenario from the same opening balances and an empty delivery queue.
For each period in ascending order, perform these steps.

1. Reset renewable stocks to their opening values. Add external events and deliveries due this period.
2. Visit rules once in array order. This order determines priority when rules compete for inventory, cash or labour.
3. Check all conditions against the balances before the rule. If any fail, record the unmet stocks and an effective limit of zero.
   Otherwise evaluate the limit and take the minimum of that limit and each available input divided by its batch cost, rounded down.
4. Subtract every batch input before adding any output. Make zero-delay outputs available to later rules immediately.
   Queue delayed outputs for the current period plus the delay. A rule never re-enters within the same period.
5. Record closing balances, evaluate that period's checks in declaration order and continue even when a check fails.

The machine report includes the observed facts, units, closing balances, rule limits, batch counts, unmet conditions, shortages and check results.
A shortage names an input that prevented another batch below the effective limit.
Deliveries beyond the horizon remain in `pending`. They contribute nothing to closing balances.
`compare` adds signed closing differences against the first scenario. It requires equal horizons and at least two scenarios.

An invalid program produces no report. A valid program with failed checks emits a report and exits unsuccessfully.
A successful run with zero checks establishes execution only. Add explicit checks for completion, backlog and unpaid obligations.
Keep the program, source revision, engine revision and report together when reproducing a decision.

### Resource and trust boundaries

Allow 1–512 stocks, 1–512 rules, 1–64 scenarios and up to 1,024 distinct facts.
For each period count all stocks, rules, ports, conditions and rule-limit calculation instructions.
Add every event and check once. Reject programs exceeding 200,000 total work units across scenarios.

The CLI permits up to 256 source files, 256 KiB each and 4 MiB combined.
It limits expanded YAML and rejects symbolic links within the selected directory.
Use a stable checkout. File checks cannot defend against a concurrent writer replacing a path.
Review programs before granting them access to company data. Reports expose selected numbers and their provenance.

The Rust producer runs with the operator's privileges. Only run reviewed producers.
The interpreter accepts data and bounded arithmetic. It cannot load extensions, call a provider or modify business records.
[Process replay](../corpospec-bridge/PROCESS.md) checks recorded handoffs and branch choices.
Evidence and approval require separate verification by the responsible people.

## Applying the model

Use the smallest time interval that preserves the decision and the smallest unit that preserves the relevant precision.

| Operating question | Model | Check |
| --- | --- | --- |
| Can a workshop meet a deadline? | Orders, parts, machine time, inspection delay | Delivered quantity and work still in inspection |
| How does a distributor handle a disruption? | Per-site inventories, shared vehicles, shipment delays | Backlog by site after rerouting |
| Can a service team accept another engagement? | Qualified staff, weekly slots, signed demand | Work waiting and unused capacity |
| What happens when payment is late? | Receivables, collection delay, cash and obligations | Overdue obligations before the next receipt |
| Can a publisher collect on delivery? | Signed contract, review, deliverable and instalments | Cash collected and outstanding amounts |
| Does rework exhaust a support team? | Capacity shared between new tickets and returned cases | Queue size after each shift |
| Can a grant fund a programme? | Restricted funds, eligible units, reporting milestones | Units delivered and restricted balance |
| Does a service meet an energy budget? | Energy input, volume, waste and recovered output | Output target and resource ceiling together |

The [group model](GROUP.md) composes deterministic flows across entities. [Reconciliation](RECONCILE.md) matches observed transactions.
Process replay supports single paths and parallel branches. [Dispatch](DISPATCH.md) is a separate operator command.
These cases do not model probability distributions, prove regulatory compliance or optimize schedules.
For closed-loop validation, compare period checks against independently observed outcomes. Preserve the differences when revising assumptions.
