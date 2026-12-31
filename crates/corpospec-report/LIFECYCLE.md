# From company records to operating decisions

Start with one decision. Which services could renew if the risk register expired?
Which customer accounts still need an owner? Could the team close a product
after the last invoice, export and retention window? Each question needs a
specific test and a way to challenge its inputs.

## Inspect a checkout

Install the unified CLI from the repository root with
`cargo install --locked --path crates/corpospec-cli`. Use a stable local
checkout while reviewing it. The examples below use synthetic data.

```sh
corpospec validate . --corpospec-dir examples/relay
corpospec lifecycle . --corpospec-dir examples/relay --html inventory.html
corpospec report fields . --corpospec-dir examples/relay --schema customer
corpospec schema show customer --format json
```

Open the new HTML file locally. Search by schema or field, then open a record
type to see the registered source paths and how many documents use each
field. In catalog mode, **observed** means the area has at least one
schema-valid document. The catalog partitions all 197 registered record types
into 17 areas. Optional areas can stay empty. Companies choose their own
dependencies, evidence requirements and review dates.

| Area | Question to investigate | Evidence to inspect or computation to run |
| --- | --- | --- |
| Explore | Does the next experiment test an identified customer need? | Compare target segment, experiment, scenario and objective. |
| Form | Who owns which rights? | Trace entity, beneficial owners and share register. Check issuance per class with `consistency`. |
| Finance | Can the business fund its next milestone? | Compare `runway` and `dilution` under explicit assumptions. Review debt and terms separately. |
| Govern | Who accepted an exception? | Link decisions and resolutions. Replay the review path using `process`. |
| Staff | Which new assignments are ready? | [Check mandatory tasks](WORKFORCE.md) as of a date. Simulate capacity, queues, onboarding and absence using `flow compare`. |
| Design | Which offering can be sold, where and at what price? | Inspect product, language, feature and pricing records together. |
| Acquire | What converts interest to a paying relationship? | Trace a creator channel, series and sponsorship or a lead, opportunity and campaign. |
| Contract | Can active customers reach an accountable owner? | Check account, plan, service commitments, contracts and permissions. |
| Deliver | Can this version be released and supported? | Require ownership, component inventory, recorded review and a runbook. Replay failures and rework. |
| Collect | Did delivered service turn into cash? | Compare invoices, fees, refunds and independent postings with `reconcile`. |
| Retain | Are renewals falling while headline revenue rises? | Inspect dated metrics and cohorts. Simulate churn and recovery. |
| Protect | What data crosses a trust boundary? | Trace processing, subprocessors, access reviews and incident evidence. |
| Recover | Who restores service when a provider fails? | Follow the incident, continuity plan, recovery objectives and retry path. |
| Close | Why does cash differ from the forecast? | Compare like periods with `divergence` and inspect journal, tax and bank evidence. |
| Assure | Which obligations lack current evidence? | Check review dates, filings, audit records, suppliers and disclosures. |
| Expand | Are transfers counted twice across subsidiaries? | Use `group` for entity boundaries, settlements and exchange rates. |
| Transition | What work survives a sale or shutdown? | Check successor ownership, product retirement, outstanding claims, data return and disposal. |

## Audit a collection of examples

Use explicit, distinct data directories relative to the given root. The
inventory counts documents across those directories. Each field contributes
once to the distinct path total wherever it appears. Filenames, IDs and
values stay separate. This operation cannot form a group balance, resolve
cross-company references or satisfy a lifecycle gate.

```sh
corpospec report fields examples --corpospec-dir acme --also creator-acme \
  --also fieldwork --also forge --also relay --also roastery --also studio \
  --also swim --html examples.html
```

The same options work with `corpospec-report fields`. Select **Unused fields**
to find gaps in the examples. The eight companies exercise all 197 types
and 3,656 of 4,811 field paths. Their 980 registered records exclude 38
local files. Use at most 64 directories per inventory. Avoid overlapping
directories and copies of the same records. The private `--sources` index
operates on one directory at a time.

For an independent check, run
`cargo test --locked -p corpospec-report --test schema_probe -- --nocapture`.
It generates synthetic documents, checks them against the checked-in schemas
and reads them through the inventory with the embedded schemas. The union
must reach every published path, including fields specific to a variant.
These documents test structure. Their sample values do not form a coherent
company or demonstrate every possible combination of field values.

## Require evidence for one decision

```sh
corpospec lifecycle . --corpospec-dir examples/relay \
  --plan examples/flows/lifecycle/marketplace.json --as-of 2026-06-05 \
  --require renew --html renewal.html
```

Renewal has evidence. Retirement lacks a checklist and retention evidence.
Transfer is blocked by retirement. The [handover exercise](TRANSITION.md)
adds five records in a temporary copy and tests all ten stages, then
withholds evidence to confirm the dependency.

Now hold the original records fixed and move the
review date one day past the 30-day freshness window.

```sh
corpospec lifecycle . --corpospec-dir examples/relay \
  --plan examples/flows/lifecycle/marketplace.json --baseline examples/relay \
  --baseline-as-of 2026-06-05 --as-of 2026-07-06 --deny-regression --format json
```

This command exits 1 after reporting the regressions in `operate`, `settle`,
`recover` and `renew`. To isolate edits, point `--baseline` at another data
directory with the same manifest company ID and omit `--baseline-as-of`.
Both snapshots then use the same review date. A regression is a previously
observed stage becoming missing or blocked. Require a specific outcome with
`--require` even if it has always been missing. Without either gate, a valid
assessment can report missing evidence and exit successfully.

Try [a creator review](../../examples/flows/lifecycle/creator.json) with
`examples/creator-acme` and `--require review`. The
[release plan](../../examples/flows/lifecycle/release.json) with `examples/acme`
and `--require expand` fails because a conditional review falls short of
the plan's acceptance criterion.

## Write a plan

Run `corpospec lifecycle --schema` for the JSON structure. Plans contain data
only. A small plan for a company with active customers can look like this.

```json
{
  "version": "corpospec.lifecycle/v1",
  "stages": [{
    "id": "support",
    "title": "Assign an owner to every active customer",
    "checks": [{
      "schema": "customer",
      "scope": "all",
      "select": [{"field": "status", "value": "active"}],
      "tests": [{"field": "account_owner", "test": "links_to", "target": "person"}]
    }]
  }]
}
```

- Stages have distinct IDs. An optional `after` list names earlier stages.
  Any unmet prerequisite blocks a stage. Otherwise every check must pass.
- Each selector must match. Use `any` for at least one matching record or
  `all` for every selected record. Both require a nonempty selection.
  All tests in a check must hold on the same record. Dotted paths traverse
  every member of each array. Missing members and empty arrays fail.
- `present` accepts false and zero. `equals` and selectors use a string,
  boolean or signed integer without converting strings to numbers.
  `at_least` and `at_most` are inclusive integer comparisons.
  `fresh` uses `days` and the explicit `--as-of` date, includes the last
  allowed day and rejects future dates. `links_to` requires the declared
  ID of a valid local record of the target schema.
- A schema-invalid record cannot supply evidence and fails checks on that
  schema even outside a selection. Unmapped records supply no evidence.
  Run all seven validation layers separately for cross-record checks.
- Plans are limited to 1 MiB, 64 stages, 32 checks per stage, 8 selectors
  and 16 tests per check, and two million record comparisons per evaluation.
  The scan accepts up to 50,000 source files, 4 MiB per record and 64 MiB in
  total. It rejects symlinks, duplicate IDs and ambiguous YAML.

The Rust API accepts the same inputs. `Plan::compare` adds a second snapshot.

```rust
use corpospec_report::{inventory::Snapshot, lifecycle::Plan};
use std::path::Path;

fn review() -> anyhow::Result<bool> {
    let source = Snapshot::load(Path::new("examples/relay"))?;
    let plan = Plan::decode(&std::fs::read("examples/flows/lifecycle/marketplace.json")?)?;
    let assessment = plan.evaluate(&source, Some("2026-06-05"))?;
    assessment.observed("renew")
}
```

## Interpret the results

`report coverage` compares the published schema vocabulary with the model.
`report fields` counts documents with a populated value for each canonical
path. One record with several matching line items counts once. A zero count
can describe an optional field. Add `--sources --format json` for a separate
private index of filenames, status and actual leaf keys, including local
extensions. Keys use JSON Pointer escaping and collapse array indices.
The scan covers YAML and decision Markdown front matter. Prose, external
systems and attachments remain outside the evidence model.

The offline explorer includes counts, field names, plan titles and findings.
It omits raw record values, filenames and dynamic keys. Keep reports private.
Use a new path for each HTML file. PDF profiles select information for an
audience and can include sensitive values.

A passing check establishes what the records say. Reconcile against
independent data, verify authority and review exceptions before acting.
See [subscription through shutdown](../corpospec-ontology/SUBSCRIPTION.md)
for time-dependent execution, [process replay](../corpospec-bridge/PROCESS.md)
for role and event order and [dispatch](../corpospec-ontology/DISPATCH.md)
for the separately controlled external action boundary.
