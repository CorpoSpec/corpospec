# <img src=".github/corpospec-mark.svg" width="32" height="32" alt=""> CorpoSpec

CorpoSpec is an open standard for [**Company as Code**](https://corpospec.com/why/).
It gives people and their AI agents a shared, versioned model of how a company
operates. Teams keep facts, decisions and commitments in linked YAML and
Markdown files and review changes in Git.

[Quickstart](https://corpospec.com/guide/) ·
[Specification](https://corpospec.com/spec/) ·
[AI agent guide](https://corpospec.com/agents/) ·
[Published schemas](https://corpospec.com/schemas/)

This checkout targets **v0.21.1**. The patch keeps the v0.21.0 record
format and path rules. Keep the tools and schemas on the same release.
The [example audit](PILLARS.md#what-changed-since-v0200)
traces Berlin's incorporation, a parent's direct stake, a private survey
response rate and two months of creator receipts.

[Upgrading from v0.20.0](PILLARS.md#moving-to-the-v0210-format) covers the
new links, the survey calculation and compatibility with older field names.
[Compare expected and recorded rows](examples/flows/population/README.md)
to see how one payslip can match while 46 others remain unaccounted for.

## Why Company as Code?

A sales rep asks an AI agent, “Who should I call today?” The plan in SharePoint
says to find new customers. A Slack thread proposes a shift to renewals.
Yesterday’s meeting notes say leadership approved the change. It takes effect
next month. An agent that follows the newest message could send the rep to
the wrong customers today.

The team agrees to use its reviewed sales plan as the **single source of truth**.
An agent can gather evidence from those sources and propose an update. The
sales lead verifies the decision, records the effective date and links it to
the plan it replaces. Now the agent can recommend calling prospects today and
scheduling renewal calls for next month. Sales and support can use the same
decision without repeating its history in every prompt.

Giving dates, amounts and commitments a consistent structure lets software
check references and calculate the effects of a proposed change. An agent can
cite the inputs, explain assumptions and flag conflicting evidence for review.
An open format lets companies share tools while keeping their records private.

## Try it

Explore two decisions at ACME, a fictional company.

- **Can sales offer AI Templates today?** ACME’s [launch campaign](examples/acme/market/campaigns/product-launch-q2.yaml)
  mentions the feature while its [product record](examples/acme/product/features/templates.yaml)
  still says `in-progress`. [Compare the agent’s email drafts](https://corpospec.com/#sales)
  before and after a hypothetical launch. The rep still needs to check whether
  the customer’s plan includes the feature.
- **How would new hires affect cash runway?** [ACME’s March accounts](examples/acme/financials/actuals/2026-03.yaml)
  include USD 1.1 million in restricted cash. [Adjust the monthly cost of hiring](https://corpospec.com/why/#runway)
  to see how long the available cash would last if other cash flows stayed constant.
  [Reproduce all three estimates with the CLI](crates/corpospec-cli/ANALYTICS.md#available-cash-and-hiring-costs).

### Install the CLI

Choose a [binary release](https://github.com/CorpoSpec/corpospec/releases)
for Linux or macOS on Intel or ARM64. Set `TAG` to its exact version including
the leading v. With GitHub CLI installed, verify the installer before running it.

```sh
(
  set -eu
  export GH_REPO=CorpoSpec/corpospec
  dir=$(mktemp -d)
  trap 'rm -rf "$dir"' EXIT
  gh release download "${TAG:?Choose a release tag}" --pattern install.sh --dir "$dir"
  gh release verify-asset "$TAG" "$dir/install.sh"
  sh "$dir/install.sh" --version "${TAG#v}"
)
export PATH="$HOME/.local/bin:$PATH"
corpospec --version
```

The installer verifies the native archive and places the four commands under
`~/.local/bin`. Use `--prefix DIR` to choose another location. Run an earlier
release's installer to switch versions. Run `corpospec validate .` in a
company repository. PDF output also requires Typst 0.15.1
and the template packages. Validation works offline. The examples below use
the matching release examples archive or a checkout of the same tag.

### Build from source

This workspace contains the Rust reference implementation, [JSON Schemas](schemas/)
and eight [example companies](examples/).
With Rust installed, run these commands from a checkout of this repository.

```sh
cargo run --locked -p corpospec-validate -- validate . --corpospec-dir examples/acme
cargo run --locked -p corpospec-cli -- tree . --corpospec-dir examples/creator-acme
cargo install --locked --path crates/corpospec-validate
```

Run `corpospec-validate validate .` in a repository with a `.corpospec/manifest.yaml`.
Validation reads local files. Keep real company records, validation output and reports private.

For the examples below, install the unified CLI with `cargo install --locked --path crates/corpospec-cli`.

## Follow financing through a group close

Run a synthetic parent and subsidiary through the first quarter of 2026.
Compare funding and remittance plans to a translated ledger, then verify
each original cash movement against two signed statements.

```sh
d=examples/flows/close
corpospec finance "$d/financing.json"
corpospec expand "$d/expansion.json"
corpospec consolidate "$d/consolidation.json"
corpospec close --financing "$d/financing.json" --expansion "$d/expansion.json" \
  --consolidation "$d/consolidation.json" --policy "$d/trust.json" \
  --evidence "$d/observations.json" --as-of 2026-04-02 --html atlas.html
```

[Financing](crates/corpospec-ontology/FINANCING.md) covers debt service and share issues.
[Expansion](crates/corpospec-ontology/EXPANSION.md) compares local sales and treasury decisions.
[Consolidation](crates/corpospec-ontology/CONSOLIDATION.md) reconciles books and eliminations.
[Signed observations](crates/corpospec-ontology/EVIDENCE.md) also work independently
for operational events such as Creator ACME's campaign delivery and settlement.
The fixtures are synthetic and the commands are read-only apart from requested local output.

## Review interests, adjustments and live observations

Run three independent cases with the [unified CLI](crates/corpospec-cli/).
[Ridge](crates/corpospec-ontology/OWNERSHIP.md) controls 60% of East's votes
and receives 45% of its income. [Northstar](crates/corpospec-ontology/ADJUSTMENTS.md)
recognizes support revenue and expenses without moving cash. [Creator ACME](crates/corpospec-ontology/MONITOR.md)
receives a signed correction to a payment.

```sh
d=examples/flows/group-close
out=$(mktemp -d)
corpospec ownership "$d/ownership.json" --html "$out/ridge.html" --events "$out/ridge.json"
corpospec adjust "$d/adjustments.json" --html "$out/january.html"
corpospec monitor examples/flows/close/creator-events.json --policy "$d/trust.json" \
  --state "$out/checkpoint.json" --initialize --update "$d/initial.json" --as-of 2026-10-14
```

Follow the [feed walkthrough](crates/corpospec-ontology/MONITOR.md) to replay
a dispute, verify the correction and check freshness after a restart.

## Review the company lifecycle

```sh
corpospec lifecycle . --corpospec-dir examples/relay --html inventory.html
corpospec lifecycle . --corpospec-dir examples/relay --plan examples/flows/lifecycle/marketplace.json --as-of 2026-06-05 --require renew
corpospec flow compare examples/flows/subscription.json
```

Open `inventory.html` to explore evidence across 17 business activities.
The [lifecycle guide](crates/corpospec-report/LIFECYCLE.md) shows how to
write checks and detect regressions. The [subscription example](crates/corpospec-ontology/SUBSCRIPTION.md)
follows an account from signup to settlement, data return and shutdown.
See the [CLI](crates/corpospec-cli/README.md), [terminal browser](crates/corpospec-tui/README.md)
and [PDF profiles](crates/corpospec-report/README.md) for other views.

## Follow a sale through settlement

Compare [Relay’s two depots](examples/flows/relay.md) with a
[three-placement sponsorship](examples/flows/creator-q3/README.md). Run
the programs against the checked-out company records.

```sh
corpospec flow run examples/flows/relay.json --corpospec-dir examples/relay
corpospec flow compare examples/flows/creator-q3/flow.json --corpospec-dir examples/creator-acme
```

Relay received USD 1,710 after refunds. The creator earned USD 18,500 after
the September placement and collected the invoice in October. Both examples
distinguish the customer’s purchase from cash received by the operator.

## Check when an operator was ready

ACME's new operator restored a test database two days after the deadline.
Review the outstanding tasks on January 26 and repeat the check when the
release rehearsal was complete. The [workforce guide](crates/corpospec-report/WORKFORCE.md)
also follows a direct hire through a fixed-term assignment in Berlin.

```sh
corpospec report workforce . --corpospec-dir examples/acme --as-of 2026-01-26
corpospec report workforce . --corpospec-dir examples/acme --as-of 2026-02-13 --check
```

Swim recorded the training of four staff members before the spring term.
[Review coverage](crates/corpospec-report/TRAINING.md) on each day an
instructor taught, then check whether the same training is still current.

```sh
corpospec report training . --corpospec-dir examples/swim --as-of 2026-06-01 --check
corpospec report training . --corpospec-dir examples/swim --as-of 2026-09-13
```

## Review invoice cash

Studio invoiced USD 62,400. [Compare the two invoices with bank evidence](crates/corpospec-report/COLLECTIONS.md)
to see why USD 38,400 is one day overdue on April 24.

```sh
corpospec report collections . --corpospec-dir examples/studio --as-of 2026-04-24 --html studio.html
```

## Follow an incident or a customer request

[ACME’s April incident](examples/flows/continuity/README.md) connects the
runbook to an 11-minute notice, service restoration and a monthly credit
review. Read the availability commitments for each plan before applying
a credit. The records alone cannot establish that cash was refunded.

[Swim’s group register](crates/corpospec-report/SESSIONS.md) records 64
attendances across 66 delivered visits. Move the cutoff to May 9 to see
six junior visits still outstanding before a replacement session.

[Swim’s withdrawal receipt](examples/flows/retention/README.md) has its own
schedule after an image is removed. Review what was due on a particular
day, including time on hold and elapsed days after release.

```sh
corpospec lifecycle . --corpospec-dir examples/acme \
  --plan examples/flows/continuity/plan.json --require credits
corpospec report sessions . --corpospec-dir examples/swim --as-of 2026-05-18 --check
corpospec report retention . --corpospec-dir examples/swim --as-of 2026-06-01 --check
```

[ACME’s subscriptions](crates/corpospec-report/SUBSCRIPTIONS.md) trace
three customers through a trial, activation, renewal, pause and cancellation.
Review the March interval with the evidence recorded on April 1.

```sh
corpospec report subscriptions . --corpospec-dir examples/acme --from 2026-03-01 --as-of 2026-03-31 --known-on 2026-04-01 --check --html pilot.html
```

[Check the readings](examples/flows/confirmations/README.md) against
synthetic statements from two authorities. Swap two customers’ workflow
counts. The total stays at 86 and the confirmations identify both changes.

```sh
dir=examples/flows/confirmations/acme
corpospec report confirmations . --corpospec-dir examples/acme --subscriptions \
  --as-of 2026-04-01 --policy "$dir/policy.json" --evidence "$dir/evidence.json" --check
```

## Is the register complete?

A payroll batch lists 47 recipients. Its one sample payslip agrees with
the plan. Count distinct recipients against the batch to see the remaining
46. This [population check](examples/flows/population/) writes the review
and exits unsuccessfully, as expected.

```sh
corpospec report population . --corpospec-dir examples/acme \
  --plan examples/flows/population/payroll-sample.json --check --html payroll.html
```

Use `examples/flows/population/acme.json` for a passing comparison of the
listed sample, share register, customer events and other selected records.
Obtain expectations independently before using this check for real records.

## Did every row arrive?

ACME expects three customer usage readings. A successful request can
still miss one customer. Compare every attempt with the [import manifest](examples/flows/imports/)
and count each accepted source key once, including rows recovered on retry.

```sh
corpospec report imports . --corpospec-dir examples/acme \
  --manifest examples/flows/imports/acme.json --check --html imports.html
```

The check compares local records with an explicit expectation. Obtain the
source population separately and review changes to the mapping before
using this result to support billing.

## Review a field project

[Fieldwork’s disclosure](crates/corpospec-report/DISCLOSURE.md) links a
quarterly emissions estimate to three activities. The April 9 review
also compares four field shifts with 288 recorded volunteer hours.

```sh
corpospec report disclosure . --corpospec-dir examples/fieldwork --as-of 2026-04-09 \
  --sum-impact metrics/observations/volunteer-hours-march --check --html hours.html
```

## Find a disconnected record

Open the [field register](crates/corpospec-report/REGISTER.md) to see which
values are summarized and which are withheld. Run
`corpospec report register . --corpospec-dir examples/acme --schema incident --html incident.html`
to compare one incident with its two corrective actions.

Run `corpospec report links . --corpospec-dir examples/acme --require-connected --html connections.html`
to find documents that have no typed link to another record. Follow the
[partner extension decision](examples/acme/governance/decisions/0033-partner-extension-review.md)
to its six policy sources. The stricter check is optional for companies
that deliberately keep standalone records.

## Review the company model

[Review all fifteen pillars](PILLARS.md) and choose which records your company
needs. Follow the [Forge model](examples/forge/governance/model.yaml) from a
purchased blank through production, inspection, shipment and invoicing.
Change the minimum number of trade orders from two to three and repeat
the check to see the missing order.

```sh
corpospec report pillars . --corpospec-dir examples/forge --check --html review.html
corpospec report pillars . --corpospec-dir examples/acme --format json
```

## Trace a result to its evidence

Forge recorded a quality observation. Which production run does it cite?
Did the team link an incident? Inspect each field in a two-step route or
browse the files that refer to the run.

```sh
corpospec report links . --corpospec-dir examples/forge --from metrics/observations/ff-0507 --to operations/incidents/2026-05-07-reference-drift --check --html route.html
corpospec report links . --corpospec-dir examples/forge --from operations/executions/ff-0507 --direction incoming
```

[Record connections](crates/corpospec-report/README.md#trace-record-connections)
explain exactly which fields lead from one file to another. Treat these reports
as private. They contain filenames and field names, including custom keys.

## Reconstruct a closing balance

The [worked March close](PILLARS.md#reproduce-the-march-close) links five
journal entries to twelve accounts and a cash position. Open the private
HTML locally to review the amounts. Review ownership separately in the
[capitalization guide](crates/corpospec-bridge/CAPITALIZATION.md).

```sh
corpospec report trial-balance . --corpospec-dir examples/acme --check --html march.html
corpospec content-hash examples/acme/financials/trial-balances/2026-03.yaml
```

## Find a record's schema

Read [schema-paths.json](schema-paths.json) or run `corpospec schema paths --format json`.
The export uses the validator's published root registry. Match its `version` to the
manifest's `corpospec_version` with a leading `v`. The manifest's `schema_version`
tracks changes to the repository’s content shape independently. The export’s
`format_version` describes the path rule format.

Use the file path relative to `.corpospec/` with forward slashes.

1. For a `singleton`, remove one trailing `.yaml` or `.md` if present and compare
   the result to the rule's exact `path`.
2. For a `collection` or `prefix`, check whether the original file path starts
   with the rule's `path`.
3. Use the longest matching `path`. On ties, keep the first rule in the array.
   If nothing matches, the registry assigns no schema.

For example, `product/lifecycle.yaml` selects `product-lifecycle`, while
`product/lifecycle-planning.yaml` falls back to `product`. Use the winning
`slug` to read `schemas/<slug>.schema.json`. Check the record's declared ID
separately when resolving references.

## Explore the examples

Each folder below represents a fictional company's `.corpospec/` directory.
Start with its `manifest.yaml` or [browse the linked records online](https://corpospec.com/example/).

| Company | Case to follow |
| --- | --- |
| [ACME](examples/acme/) | [API latency incident](examples/acme/operations/incidents/2026-04-015-api-degradation.yaml), emergency database change and release review |
| [Creator ACME](examples/creator-acme/) | [Three sponsored videos](examples/creator-acme/creator/sponsorships/2026-q3-pipeline-deal.yaml), invoicing and receipt of payment |
| [Fallow Forge](examples/forge/) | [Machined parts](examples/forge/operations/processes/sleeve-lot.yaml), a gauge check and batch release |
| [Harbor Roast](examples/roastery/) | [Coffee inventory](examples/roastery/financials/reconciliations/2026-09-stock.yaml), roasting yield and retail sales |
| [Lantern Studio](examples/studio/) | [An architecture commission](examples/studio/product/roadmap/mill-house.yaml), milestone billing and utilization |
| [Relay Market](examples/relay/) | [Equipment rentals](examples/relay/market/services-pricing.yaml), refunds, commissions and host payouts |
| [Fieldwork Trust](examples/fieldwork/) | [Restoration grant](examples/fieldwork/legal/contracts/springwater-award.yaml), restricted funds and field results |
| [Tidepool Swim](examples/swim/) | [Class capacity](examples/swim/governance/decisions/0001-cohort-cap.md), lesson changes and guardian consent |

The records illustrate selected periods and events. Names, payment references and amounts
are sample data. The YAML header links to the exact schema for each registered path.
ACME also demonstrates company-specific records, such as monthly metric observations.
These have an explicit comment and no published schema. The separate [flows](examples/flows/)
directory contains executable scenarios for the CLI.

## Run a business process

Use [value flows](crates/corpospec-ontology/FLOW.md) to model how scarce inputs become deliveries and cash.
Use [process replay](crates/corpospec-bridge/PROCESS.md) to check a recorded sequence of tasks and decisions.

```sh
cargo run --locked -p corpospec-cli -- flow compare examples/flows/factory.json
cargo run --locked -p corpospec-ontology --example dispatch |
  cargo run --locked -p corpospec-cli -- flow run - --format json
```

The [Rust component](crates/corpospec-ontology/examples/dispatch.rs) generates the courier scenarios.
The CLI interprets only the versioned program. It never discovers or launches scripts in a company repository.

## Which outcomes can you verify?

Fieldwork records six acres planted and USD 48,000 of direct site work.
Check the invoice, the bank evidence, the survey and the USD 8,000 cost per
acre. Follow each comparison back to its source in the offline report.

```sh
corpospec report measures . --corpospec-dir examples/fieldwork --plan examples/flows/measures/fieldwork.json --check --html area.html
```

[Write a measure plan](crates/corpospec-report/MEASURES.md) or inspect the
[eight example companies](examples/flows/measures/README.md).

## Where did the stock go?

Harbor Roast received 900 kg and used 720 kg in four roasting runs. The team
packed the 612 kg released from those runs into 240 café bags and 1,240 retail
bags. At the end of September, 180 kg of green coffee and 40 retail bags were
still on hand. Compare the movement history with the shelf count.

```sh
corpospec report stock . --corpospec-dir examples/roastery --as-of 2026-09-30
corpospec report stock . --corpospec-dir examples/roastery --as-of 2026-09-30 --counts examples/flows/inventory/shelf.json --check --html shelf.html
```

[Review a discrepancy](crates/corpospec-report/STOCK.md) or inspect a single
observation. The report keeps lots and locations separate and never changes stock.

Forge shipped 360 sleeves and had 36 left. A [customer return](examples/forge/operations/returns/cedar-bend.yaml)
brings five back in June. Compare the count on arrival, when all five are
held, to the count after inspection, when four are usable and one is scrapped.

```sh
corpospec report stock . --corpospec-dir examples/forge --as-of 2026-06-10 --counts examples/flows/inventory/dispatch-hold.json --check
corpospec report stock . --corpospec-dir examples/forge --as-of 2026-06-12 --counts examples/flows/inventory/dispatch-inspected.json --check
```

## Verify a shipment

The [distribution model](crates/corpospec-ontology/GROUP.md) moves kits and cash between two entities.
Match the store's [observed payments](crates/corpospec-ontology/RECONCILE.md) and check the parallel packing and inspection history.

```sh
cargo build --locked -p corpospec-cli
target/debug/corpospec group run examples/flows/group-distribution.json
target/debug/corpospec group reconcile examples/flows/group-distribution.json examples/flows/group-store-ledger.json
target/debug/corpospec process examples/flows/parallel-release.yaml examples/flows/parallel-release.json --require-end released
```

These commands have no external effects. [Dispatch](crates/corpospec-ontology/DISPATCH.md) requires a separately approved action, the trusted process snapshot and a local adapter.

For a shipment that needs another inspection, replay the [bounded rework](crates/corpospec-bridge/PROCESS.md) and reconcile
the [portfolio](crates/corpospec-ontology/PORTFOLIO.md). The store collects dollars and pays its supplier in euro cents.

```sh
target/debug/corpospec process examples/flows/rework-release.yaml examples/flows/rework-release.json --require-end released
target/debug/corpospec group reconcile examples/flows/group-distribution.json examples/flows/portfolio-store.json
target/debug/corpospec reconcile examples/flows/factory.json examples/flows/portfolio-factory.json --format json
target/debug/corpospec reconcile --portfolio-schema
```

## Workspace

| Crate | Purpose |
| --- | --- |
| [corpospec-types](crates/corpospec-types/) | Rust data models, document registry and TypeScript exports |
| [corpospec-validate](crates/corpospec-validate/) | Validator and JSON Schema generator |
| [corpospec-ontology](crates/corpospec-ontology/) | Value flows, financial and consistency calculations |
| [corpospec-bridge](crates/corpospec-bridge/) | Process replay and conversion between documents and calculations |
| [corpospec-report](crates/corpospec-report/) | Typst reports and field coverage |
| [corpospec-cli](crates/corpospec-cli/) | The `corpospec` command |
| [corpospec-tui](crates/corpospec-tui/) | Terminal interface |

See [Contributing](CONTRIBUTING.md) to run checks, propose changes or prepare a schema release.

## Licenses and fixtures

The implementation and schema definitions use the [Apache License 2.0](LICENSE).
The ACME and Creator ACME fixtures come from the [public example collection](https://github.com/CorpoSpec/corpospec.com/tree/5c197b5ab662c6a400375ab7751c984ae01abb9d/content/examples)
under the [MIT license](examples/LICENSE). Bundled fonts have their own
[report](crates/corpospec-report/README.md#license) and example notices
([Inter](examples/Inter-LICENSE.txt), [JetBrains Mono](examples/JetBrainsMono-OFL.txt),
[Plus Jakarta Sans](examples/acme/brand/fonts/PlusJakartaSans/OFL.txt)).
