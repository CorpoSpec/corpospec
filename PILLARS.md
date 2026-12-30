# What would it take to reproduce this company’s work?

Start with one commitment. At [Forge](examples/forge/governance/model.yaml)
a customer ordered 360 sleeves and 120 rings. The company bought 400 blanks.
Four failed inspection, ten more needed a second pass and 396 were accepted.
Shipping 360 leaves 36 sleeves. Only 386 passed the first time, so the first-pass
yield was 96.5%. The [order](examples/forge/market/orders/cedar-bend.yaml),
[release](examples/forge/operations/executions/ff-0507.yaml),
[movements](examples/forge/operations/stock-movements),
[measurement](examples/forge/metrics/observations/ff-0507.yaml) and
[invoice](examples/forge/financials/subledger/invoices-issued/ff-0521.yaml)
let a reviewer reproduce the result.

Other businesses have different commitments. A digital publisher needs rights
on the actual release date, a delivery count and a traceable import. A nonprofit
needs an award condition, authority to spend, a matching payment and evidence of
the outcome. A group may need the same controls separately for each entity.

## Three questions to ask before trusting the model

1. **Can the format represent this fact?** `corpospec report coverage .`
   compares checked-in schema fields to the Rust model. The schema probe
   exercises all 4,614 field paths, including alternatives, with synthetic values.
2. **Does this company record the fact?** `report fields` counts populated
   fields. `report pillars` shows declarations, records, local extensions,
   unassessed work and the company's requirements. An empty local extension
   or a field on a different document cannot satisfy a requirement.
3. **Is the result credible?** Run `validate` on the links and calculations.
   Use `consistency`, `lifecycle` and the [operating programs](README.md)
   to check time-dependent findings, dependencies, outcomes and reconciliations.
   Check source completeness and use independent evidence for real-world claims.

## Audit of the fifteen pillars

The table compares v0.18.2 with v0.19.0. “Types” counts registered document
types in each version. “Used” counts distinct types and field paths populated
across the eight public companies in v0.19.0. Each last column identifies a
boundary for further work. Companies choose applicable records individually.

| Pillar | Types before → now | Used types · fields | What can now be checked | What still requires separate work |
| --- | ---: | ---: | --- | --- |
| Entity | 17 → 18 | 4 · 77/614 | Direct economic and voting rights by date, holder and entity | Completeness of the register, trusts and indirect control. Run the [ownership program](crates/corpospec-ontology/OWNERSHIP.md) with explicit group inputs. |
| People | 19 → 22 | 12 · 166/455 | Effective assignments, concurrent capacity, leave policy and payroll totals | Local payroll rules, scheduling constraints and independent payment confirmation |
| Governance | 7 → 10 | 8 · 103/161 | Operating scope, delegation terms, separation of duties and spending decisions | Identity of actual signers, collective consent and informal authority |
| Financials | 27 → 29 | 12 · 189/690 | Effective cash accounts, signed amounts, bank links, unique settlements and budgets | Allocation across several obligations, foreign exchange, external balances and ledger policy |
| Legal | 21 → 22 | 18 · 316/480 | Obligations, responsible parties, due dates, one-time ceilings and closure evidence | Interpretation of terms and amendments, enforceability and filing acceptance |
| Product | 11 → 12 | 6 · 84/194 | Dated revisions, units, component dependencies and material consumption | Substitutions, coproducts, licensing and return rules |
| Market | 12 → 14 | 12 · 335/580 | Offers, purchase and sale commitments, prices, totals and fulfilment | Complex promotions, partial invoices, refunds and channel attribution |
| Operations | 15 → 18 | 18 · 363/415 | Work performed, locations, lots, rework, transfers, shipments and negative stock | Physical counts, costing, scheduling and independent inspection |
| Metrics | 3 → 5 | 5 · 59/77 | Exact observations, dimensions, production rates, monthly records, zero and missing readings | Arbitrary formulas, sampling bias, completeness of source populations |
| Integrations | 2 → 4 | 3 · 59/127 | Source and destination bindings, run keys, accepted and rejected rows and measurement provenance | Credentials, connectors, delivery guarantees and detection of upstream omissions |
| Brand | 10 → 11 | 10 · 248/281 | Permission to use an asset revision for a medium, territory and time | Actual creative content, implied permissions and continuing display rights |
| Creator | 7 → 9 | 9 · 156/191 | Publishing outlets, placements and audience measurements independent of platform | Platform-specific attribution, duplicate viewers and collection from sponsors |
| Knowledge | 3 → 4 | 3 · 59/89 | Owned definitions, aliases, effective dates and links to operational records | Tacit expertise, conflicting interpretations and quality of the underlying guidance |
| Privacy | 7 → 8 | 4 · 57/164 | Retention triggers, holds, expiry and evidence of completed actions | Discovery of every copy, execution of erasure and verification at each processor |
| Sustainability | 3 → 4 | 4 · 71/85 | Quantified outcomes, baseline and target comparability and inventory totals | Method selection, counterfactual impact, measurement uncertainty and external assurance |

The registry contains 191 types including the manifest. The examples use 129
types and 2,347 paths across 727 registered documents. The manifest contributes
one type and 5 of 11 fields. Inventory totals include the eight scope records.
The per-company pillar view excludes both metadata types from its record counts.

**Gaps in the examples.** Entity and financials have the most unexercised
types. For example the companies do not populate every financing instrument,
tax schedule or consolidation document. Several of these scenarios have
[executable fixtures](examples/flows) in a separate format. Those do not
count as company records. Another 39 files in ACME remain local examples
including historic pricing, IP, investor communications, playbooks and payroll.
Some overlap a registered concept but use different keys or paths. Inspect the
local index and map meanings before migration. Moving files alone can lose data.

## Define and test the scope

The manifest lists maintained pillars. An optional `governance/model.yaml`
specifies who is responsible and what evidence is required. Here is an excerpt
that also works as a small model in Forge.

```yaml
id: governance/model
as_of: "2026-06-01"
pillars:
  - pillar: market
    mode: maintained
    owner: people/roles/materials-planner
    rationale: Retain purchase and sale commitments with quantities and prices.
    requirements:
      - schema: trade-order
        entity: entity/company
        minimum: 2
        fields: [party, lines.quantity.unit, lines.net.currency, invoice]
  - pillar: brand
    mode: planned
    rationale: Asset permissions await review.
```

| Decision | Who is responsible | Effect |
| --- | --- | --- |
| `maintained` | One local person or role | Declare in the manifest and set at least one requirement. |
| `outsourced` | Internal owner and a linked provider or agreement | Specify retained evidence locally. Declare the pillar when requiring documents. |
| `planned` | Optional owner | Explain the gap. No requirements apply yet. |
| `not_applicable` | Explain why | Conflicts with a manifest declaration or existing records. |
| Omitted | Undecided | Report as unassessed, even if records exist. |

Each pillar occurs at most once. The review date `as_of` records when the
scope was chosen and cannot predate repository creation. The check reads the
whole checkout. To reproduce a historical state, use a stable checkout of that
revision. Use lifecycle plans for deadlines and freshness.

For each requirement, all listed paths must be populated in the **same**
document and every traversed array entry. Zero and false count. Empty lists,
null readings and blank strings fail. Each schema belongs to its own pillar.
The optional `entity` filter requires an exact declared ID in a typed
`entity` field or the entity document’s own `id`. Omit it for repository-wide
counts. You can require the same schema separately for different entities.
Use the listed order of checks to trace scoped counts back to the plan.

```sh
corpospec report pillars . --corpospec-dir examples/forge --check --html forge.html
corpospec-report pillars . --corpospec-dir examples/forge --json
corpospec report fields . --corpospec-dir examples/forge --schema trade-order
corpospec validate . --corpospec-dir examples/forge
```

Without `--check`, inspection works before a company has chosen its scope.
With `--check`, a missing or invalid scope, zero requirements, invalid records,
validation errors, scope conflicts and unmet minima all return a failure.
Planned, unassessed and unused areas remain visible. Passing the check says
only that the selected requirements passed. Text, JSON and offline HTML omit
source values. The counts can still reveal business activity. Keep reports
private, particularly the data-room PDF, which includes the underlying records.

## Apply the same format to different companies

| Company model | Follow this chain |
| --- | --- |
| [ACME](examples/acme/governance/model.yaml) | Subsidiary rights, parent staffing, delegated payroll and cash |
| [Creator](examples/creator-acme/governance/model.yaml) | Newsletter permissions, release, sponsor invoicing and audience import |
| [Fieldwork](examples/fieldwork/governance/model.yaml) | Restricted funding, survey payment and habitat outcome |
| [Forge](examples/forge/governance/model.yaml) | Procurement, inspection, material reconciliation and shipping |
| [Relay](examples/relay/governance/model.yaml) | Marketplace custody, depot accounts, duplicate returns and payouts |
| [Roastery](examples/roastery/governance/model.yaml) | Café delivery outsourced to a carrier, with internal oversight |
| [Studio](examples/studio/governance/model.yaml) | Project scope, contractor costs, client invoices and renewal review |
| [Swim](examples/swim/governance/model.yaml) | Service delivery, consent withdrawal and retention |

See [organization and payments](crates/corpospec-types/ORGANIZATION.md),
[orders and measurements](crates/corpospec-types/COMMERCE.md) and
[publication, retention and impact](crates/corpospec-types/STEWARDSHIP.md)
for the wire formats, worked examples and calculation boundaries.

## Adopt v0.19.0

Inventory a copy with the previous release first. Review paths newly claimed
by [the registry](schema-paths.json), especially `metrics/snapshots/`.
Keep company-specific scalar annotations under `custom`. Update the manifest
version and editor schema links together. Supply the path without `.yaml` as
the new records’ ID. Use local, registered targets for typed references and
reserve opaque artefacts for evidence. Keep secrets outside the model.

Preserve decimal scale explicitly on new monetary and quantity records.
Use integer notation for whole-number fields. The validator now checks the
declared date, date-time, URI and email formats as well as whether the typed
reader accepts each new operating record. Review previously tolerated values
before upgrading. Event timelines accept a day or a timestamp with an offset.
Existing decision revision dates can be retained in `last_updated`.

Rebuild generated clients, then validate, run the pillar review and compare
the new inventory with the prior one. Add a model incrementally. The public
examples include all 15 decisions and 170 record requirements across the eight
companies. `scripts/check_companies.py` checks each profile with both report
interfaces. Run `scripts/check.sh` for the full workspace checks.
