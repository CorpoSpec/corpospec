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
let a reviewer reproduce the result. A [June return](examples/forge/operations/returns/cedar-bend.yaml)
then adds five sleeves on hold. Inspection releases four and scraps one,
leaving 40 usable sleeves. The May count remains 36.

Other businesses have different commitments. A digital publisher needs rights
on the actual release date, a delivery count and a traceable import. A nonprofit
needs an award condition, authority to spend, a matching payment and evidence of
the outcome. A group may need the same controls separately for each entity.

## Four questions to ask before trusting the model

1. **Can the format represent this fact?** `corpospec report coverage .`
   compares checked-in schema fields to the Rust model. The schema probe
   exercises all 4,826 field paths, including alternatives, with synthetic values.
2. **Does this company record the fact?** `report fields` counts populated
   fields. `report pillars` shows declarations, records, local extensions,
   unassessed work and the company's requirements. An empty local extension
   or a field on a different document cannot satisfy a requirement.
3. **Is the result credible?** Run `validate` on the links and calculations.
   Use `consistency`, `lifecycle` and the [operating programs](README.md)
   to check time-dependent findings, dependencies, outcomes and reconciliations.
   Compare a separate [list of expected records and line items](examples/flows/population/)
   with `report population`. Verify the source independently for real-world claims.
4. **What can this review safely show?** The [private field register](crates/corpospec-report/REGISTER.md)
   separates 1,064 summary rules, 2,709 presence-only paths and 1,053 withheld
   paths. The original source is unchanged. Record totals can still reveal
   sensitive activity. Each operational report has its own scope.

## Audit of the fifteen pillars

The table compares v0.19.0 with the v0.21.0 development format. “Types” counts registered document
types in each version. “Used” counts distinct types and field paths populated
across the eight public companies in the development format. Each last column identifies a
boundary for further work. Companies choose applicable records individually.

| Pillar | Types before → now | Used types · fields | What can now be checked | What still requires separate work |
| --- | ---: | ---: | --- | --- |
| Entity | 18 → 18 | 18 · 377/621 | German register filing, issuer, person or institution, dated share register, posted acquisitions and reserved units | Completeness of the register, trusts and indirect control. Run the [ownership program](crates/corpospec-ontology/OWNERSHIP.md) with explicit group inputs. |
| People | 22 → 25 | 25 · 374/497 | Funded appointments, onboarding, training on the day of service, assignment capacity, leave, review cycles, payslips and payroll totals | Local payroll rules, scheduling constraints and independent payment confirmation |
| Governance | 10 → 10 | 10 · 149/161 | Operating scope, delegation, spending authority and decision succession | Identity of actual signers, collective consent and informal authority |
| Financials | 29 → 29 | 29 · 493/709 | Direct ownership on inclusion in a group, monthly revenue by stream, journals by account, opening entries, cash allocation, FX, accruals and settlement identity | Missing journals, completeness of bank feeds, accrual policy and documentary assurance |
| Legal | 22 → 22 | 22 · 402/484 | Obligations, action prerequisites, entity assignments, filings and closure evidence | Interpretation of terms and amendments, enforceability and filing acceptance |
| Product | 12 → 12 | 12 · 140/201 | Per-product lifecycle, revisions, trade identifiers, dependencies and material consumption | Substitutions, coproducts, licensing and return policies |
| Market | 14 → 15 | 15 · 398/609 | Dated market segments, competitor comparisons, recurring access, usage, billing and fulfilment | Complex promotions, partial invoices, refunds and channel attribution |
| Operations | 18 → 20 | 20 · 433/477 | Replayed work, lots, rework, shipments, return holds, bin counts, service schedules, cancellations and attendance | Independent inspection, costing, variable enrolment and independent confirmation of staff qualifications |
| Metrics | 5 → 5 | 5 · 72/79 | Scoped observations, evidence dates, production and survey response rates, cohort retention and missing readings | Arbitrary formulas, sampling bias, completeness of source populations |
| Integrations | 4 → 5 | 5 · 104/158 | Server and tool agreement, source and destination bindings, run keys, row counts and provenance | Credentials, connectors, delivery guarantees and detection of upstream omissions |
| Brand | 11 → 11 | 11 · 266/287 | Palette, typography, logo, icons, voice and asset permission by territory, medium and time | Actual creative content, implied permissions and continuing display rights |
| Creator | 9 → 9 | 9 · 161/191 | Publishing outlets, placements and audience measurements independent of platform | Platform-specific attribution, duplicate viewers and collection from sponsors |
| Knowledge | 4 → 4 | 4 · 83/89 | Owned definitions, aliases, effective dates and links to operational records | Tacit expertise, conflicting interpretations and quality of the underlying guidance |
| Privacy | 8 → 8 | 8 · 140/166 | Processor delegation, response dates, retention triggers, holds and completion evidence | Discovery of every copy, execution of erasure and verification at each processor |
| Sustainability | 4 → 4 | 4 · 72/85 | Quantified outcomes, baseline and target comparability and inventory totals | Method selection, counterfactual impact, measurement uncertainty and external assurance |

The eight companies together use **198 of 198 types** and 3,670 of 4,826
field paths across 993 registered documents. The manifest contributes one type
and 6 of 12 fields. The per-company pillar view excludes the manifest and
operating scope from its record counts. In v0.19.0 the same companies used 129
of 191 types and 2,347 of 4,614 paths across 727 registered documents.

**Gaps in the examples.** The companies leave 1,156 paths unused. Many are
alternative states such as an unsuccessful close or a superseded agreement.
An unused field deserves review before adding it as a requirement. ACME still
has 38 local records, including investor communications, playbooks and pricing.
Some overlap a registered concept but use different keys or disagree on facts.
Read the [capitalization reconciliation](crates/corpospec-bridge/CAPITALIZATION.md)
before moving the investor records. The separate [program inputs](examples/flows)
do not count as company evidence.

## Which scenarios are missing?

Run `python3 scripts/check_field_usage.py --check` after building the CLI.
It compares every field count with an independent read of the example files.
Append `--sites` to see the object alternatives selected in the data.

| Key in the schema | No applicable parent or variant | Omitted on an applicable object | Present but empty | Unused |
| --- | ---: | ---: | ---: | ---: |
| Always required | 0 | 0 | 2 | 2 |
| Required in context | 229 | 0 | 0 | 229 |
| Optional | 343 | 542 | 40 | 925 |
| Total | 572 | 542 | 42 | 1,156 |

For example, the investor update includes `key_hires` and `key_departures`
as empty lists. Both keys are required. No company must invent a departure
to fill a field. Of 319 typed extension paths, 286 are unused.

The examples select 26 of 87 object variants across 15 sites, including
both forms of a metric snapshot. A remote job posting exercises one of two
location choices. An on-site opening needs a different example. The same
market unit choices recur on three size estimates. Across 565 fields with
enumerated values, 952 of 3,652 field-specific choices appear. The figures
overlap because variant selectors can also be enumerated values.

For a new scenario, start with a missing business outcome. For example,
what should a reviewer see if a source import stops halfway through and
a retry sends some rows twice? Record which inputs arrived and verify
the combined result before changing coverage expectations.

## Resolve company-specific records before migrating them

The [local record review](LOCAL-RECORDS.tsv) lists all 38 ACME files
outside the development registry. Each row gives the source path, its
subject area, the first pillar to review, related record types, an action,
existing records a reviewer can compare and the reason for the action. A citation in this table does not add a link to the business graph.

| Action | Files | Example |
| --- | ---: | --- |
| Reconcile | 15 | The Starter plan gives a per-workspace price. Monetization gives a per-seat price. Check which offer, currency, customer group and dates each describes. |
| Verify | 14 | The January and February payroll runs have line totals. Identify the corresponding approval before marking a batch paid. |
| Split | 4 | A single leave policy is used by three ledgers. Sick and parental leave would lose their meaning under a vacation-only mapping. |
| Reuse | 3 | March payroll already has a batch. Recording both representations as paid would double the expense. |
| Retain | 2 | Preserve the board pack as context for proposals. Keep the restricted asset register private without inventing formal filing dates. |

Run `corpospec report fields . --corpospec-dir examples/acme --sources`
to distinguish unregistered documents from unused fields on a registered
record. The company matrix checks every local path and the types of its
75 registered citations. The three advisor files have no confirmed
registered counterparts. A name match or monthly price cannot authorize
a payment, equity grant or assignment.

Run `python3 scripts/check_local_claims.py` for 20 comparisons of the
example's payroll, investor updates, pricing, equity and course records.
Ten agree. Four have discrepancies, including a 35,714-share shortfall
within the local register. Six need additional context, such as whether
the 20 minutes beyond the listed lessons are scheduled practice time.
The check fails when a comparison changes, including when someone corrects
a discrepancy. Review the affected facts and update the baseline together.
A pass confirms that the results are reproducible.

For other companies, start with the same inventory and record the reason
for each mapping decision. Keep sensitive source materials outside shared
reports. Recheck IDs, dated counts and existing ledger entries before making
a second representation authoritative.

## Can a reviewer follow the relationships?

Run `corpospec report links . --corpospec-dir examples/forge --html forge.html`.
The dispatch count cites both a transfer of 396 sleeves and a shipment of 360.
It records 36 on the rack. A separate yield observation points to the production
run. These two observations serve different purposes. A linked movement helps
explain the count, but cannot independently confirm a physical inspection.

Across the eight companies, 2,980 fields connect 2,686 ordered pairs of files.
The report groups repeated references to one file and preserves each field
and array index. Three fields lead to company-specific files and 96 identify
artifacts. The examples demonstrate 579 of 817 declared pairs of record types.
A pair can be possible in the format without applying to these companies.

All **198 types** appear in at least one typed connection. All 993 registered
documents have a typed incoming or outgoing link. Use
`corpospec report links . --corpospec-dir examples/acme --require-connected`
to apply the stronger test to one company. It verifies that every record
has a neighbour. It does not imply a single connected graph or establish
whether two sources were independently collected.

Historical decisions can cite a former filename under `related`. Validation
warns about the missing background citation. The stock, measures and
retention reports follow that policy. Run `corpospec report links --check`
to block on it. Supersession links, wrong types and ambiguous identities
remain errors. No report infers an identity from a decision number.

## Which connections survive a change in scope?

A contract and an invoice can both name the company without identifying
one another. The pillar review counts direct references between registered
business records. It leaves out the manifest and the operating model. The
offline view lets you select a source pillar and inspect the types of records
that reach a destination pillar. The three views remove records and their
links only for this analysis. No files change.

```sh
corpospec report pillars . --corpospec-dir examples/forge \
  --require-link customer-return=trade-order --html supply.html
corpospec-report pillars . --corpospec-dir examples/swim \
  --require-link training-completion=training-module --json
```

Each `--require-link SOURCE=TARGET` uses registered schema names. It implies
`--check`, so the operating model and validation must pass too. At least one
source must exist. By default, **every** record of that source type must name another
local record of the target type in a declared reference field. A self-reference,
an untyped file, an evidence pointer or a path through an intermediary cannot
satisfy this rule. Several fields pointing to the same target count as one
ordered record pair. Two targets named by one source still qualify one source.
Repeat this option for up to 128 distinct requirements. The search spans
the whole company. Multiple sources can share one target and references
can cross entities. For example, five journals may use one chart of
accounts. Apply the operating model's exact entity ID check separately
when records must belong to a particular issuer. When link rules are
in force, even a broken historical citation elsewhere blocks the review.

To require an offer on **each** order line, use
`--require-link trade-order.lines.offer=offer`. Use the canonical field
from `report fields` without a list index. Both orders and all three lines
must qualify at Forge. An empty list, an absent optional field or a
different field that happens to refer to the same target fails the rule.
The review matches the actual indexed field on each link. A list of
mixed roles and people cannot satisfy a rule that requires only roles.
A value that looks like a path in an ordinary string field cannot qualify.
The review stops after two million traversal steps and cannot pass on a
partial result.

Try reversing the first rule to `trade-order=customer-return`. Forge's order
does not directly name the return. The existing 21 record requirements pass
and the additional directional test fails. The report prints before returning
status 1. This is a deliberate test. A company should only require a relation
when it applies to every selected source. A customer payment rule applied
to a mixed account of purchases and sales would be too broad.

### Require a link for one kind of record

Harbor Roast buys coffee and sells roasted beans. Its two sales need a customer,
while the purchase refers to a supplier. Select the sale side of the order
before checking its party. Quote the full rule to protect brackets from the shell.

```sh
corpospec report pillars . --corpospec-dir examples/roastery \
  --require-link 'trade-order[side=sell].party=customer' --html sales.html
corpospec-report pillars . --corpospec-dir examples/acme \
  --require-link 'metric-observation[calculation=survey_response_rate].evidence=engagement-survey' --json
```

* Both sales qualify. Try `trade-order[side=sell].invoice=invoice-issued`
  to see a hold. Only one sale names an invoice. This stricter requirement
  is appropriate only if both sales should already have invoices.
* One ACME reading selects the calculation. All of its evidence must point
  to surveys. Three other observations omit the calculation. The JSON
  requirement reports `records: 1`, `qualifying: 1`, `selection.total: 4`
  and `selection.unspecified: 3`.
* Use one top-level field with a declared string enum or boolean. Match
  exactly, including case. Field names and choices accept ASCII letters,
  digits, underscores and hyphens. A missing or null value never matches,
  even when the choice is `false`. A choice with no records fails.
  An invalid choice, free text, an ID or a nested condition is an input
  error. The link field itself may cross objects and lists.
* Omitting the link field accepts a direct link from any declared reference
  on a selected source. Multiple rules must all pass. Each selects its own
  population, so two conditions do not form a joint filter.

The report shows the chosen schema labels and counts. Keep it private.
A corrected or removed status can move a record out of scope. Use a
[separate record list](examples/flows/population/) to reconcile the expected
members and statuses. The check cannot discover an omitted sale on its own.

A link requirement also needs a complete reference audit. Use canonical
paths for registered records. For example, an extra order in
`market/orders/extra.yml` or `Market/orders/extra.yaml` blocks a link review.
Use `market/orders/extra.yaml` for a registered order. Unrelated local
extensions stay outside the count. Broken links
anywhere in the checkout, including a historical citation, keep the gate
open. With no link requirements, the previous scope test is unchanged. An
unavailable graph is reported separately. Run `report links` privately to
identify individual files or diagnose a conflict.

| Company | Business records | All groups | Groups without entities | Groups without entities, people or roles | Isolated in the last view |
| --- | ---: | ---: | ---: | ---: | ---: |
| ACME | 454 | 3 | 29 | 69 | 38 |
| Creator ACME | 75 | 1 | 1 | 5 | 3 |
| Fieldwork | 59 | 1 | 2 | 8 | 6 |
| Forge | 78 | 1 | 3 | 6 | 3 |
| Relay | 62 | 1 | 1 | 5 | 4 |
| Roastery | 137 | 1 | 3 | 6 | 3 |
| Studio | 47 | 1 | 2 | 8 | 5 |
| Swim | 65 | 2 | 2 | 7 | 4 |

A group is a connected component when walking links in either direction.
An isolated record forms a group of one. Across the eight checkouts the
977 business records have 2,638 ordered pairs and 2,878 indexed references.
After excluding entity, person and role records, 66 remaining records have
no neighbours. This can be legitimate. For instance, an appointment may
depend on an individual. Review the intended relationship before adding a
reference. A connection alone cannot establish performance or payment.

Run `python3 scripts/check_companies.py` and inspect
`connections.isolated_without_directory`. The audit checks the allowed
target types in both directions and checks the population of each company
separately. It distinguishes three reasons for review.

| Records | What the format permits | Next question |
| ---: | --- | --- |
| 0 | No remaining typed relationship is available in the schema | Would a new reference change what can be verified? |
| 22 | A relation exists, but this company has no other record of a compatible type | Should the company supply that record, or is it outside scope? |
| 44 | At least one other file has a compatible type in this company | Do the parties, dates and facts actually support a relationship? |

A matching type alone cannot establish that the specific variant permits
the link or that the records describe the same work. Never add a link just to
improve these counts. For example, an unrelated filing cannot establish
that an open legal action was completed.

The pillar review returns only aggregate counts, registered type names
and the approved model's canonical field names. Counts can still identify
people in a small group. Keep the output private.

## What changed since v0.20.0?

The v0.20.0 example set included 991 registered documents with 3,668 of
4,822 paths populated. Removing directory records left 71 isolated documents.
The development version keeps the same 198 document types. Five of those 71
now have direct business evidence, and two new records describe the survey
measurement. The 38 local records remain separate.

* **Registration.** ACME’s [German profile](examples/acme/entity/jurisdiction/de.yaml)
  cites the [approved incorporation filing](examples/acme/legal/regulatory-filings/berlin-registration.yaml).
  The registry entry took effect on September 18, 2025. Using the August 21
  application date as the first registration would fail. Validation checks
  the declared entity, registry, number, kind, status and effective date.
  The receipt itself still needs independent verification.
* **Consolidation.** The [reporting group](examples/acme/financials/consolidations/acme.yaml)
  cites the [parent’s direct interest](examples/acme/entity/ownership/eu-subsidiary.yaml)
  on the inclusion date. Its 10,000 economic basis points leave zero minority
  interest. This connects two previously isolated records. The March trial
  balance comes from the parent. It cannot prove the subsidiary’s opening
  balances or both sides of any elimination.
* **Participation.** The [January observation](examples/acme/metrics/observations/january-response.yaml)
  uses a [percentage definition](examples/acme/metrics/definitions/survey-response.yaml)
  and a closed [survey](examples/acme/people/engagement/january-handoffs.yaml).
  Thirty responses from 38 invitations give 78.95%. This calculation says
  nothing about respondent sentiment or sample bias. Use a private checkout.
* **Receipts.** Creator ACME’s [April statement](examples/creator-acme/financials/model.yaml)
  uses the existing stream breakdown to account for all USD 58,270 in cash
  receipts. The [October statement](examples/creator-acme/financials/actuals/2026-10.yaml)
  uses the same structure. Moving one cent from sponsorships to ads in April
  leaves the total unchanged and fails the stream comparison.

Run these checks with a local development build.

```sh
corpospec report pillars . --corpospec-dir examples/acme \
  --require-link jurisdiction-de.handelsregister.incorporation_filing=regulatory-filing \
  --require-link consolidation.members.direct_ownership=ownership-link
corpospec report pillars . --corpospec-dir examples/creator-acme \
  --require-link financial-model.revenue_breakdown.stream=revenue-stream
corpospec validate . --corpospec-dir examples/acme
```

The [conditional survey rule](#require-a-link-for-one-kind-of-record)
checks the response rate separately from ACME’s three imported customer
activity readings.

## What connects the pillars?

[Recurring service](crates/corpospec-report/SUBSCRIPTIONS.md) connects
each pilot agreement to dated access decisions, an imported customer
reading and an issued invoice line. The three customers share a monthly
recognition schedule. Their March evidence is on file on April 1.
The April decisions reduce the closing commitment from EUR 3,000 to
EUR 1,000. Cash and recognized revenue have separate evidence.

- [Training coverage](crates/corpospec-report/TRAINING.md) connects a role,
  an employer, the applicable module, a completion and the day of service.
  Run `report training` on Swim as of September 12 and again on September 13.
  Two renewals fall due. All twelve spring sessions remain covered.
  A certificate reference alone cannot authenticate a receipt or establish
  who attended a class.
- Each manifest names the local scope review with `operating_model`.
  [ACME](examples/acme/governance/model.yaml) separates its own employment
  and financial records from those of the subsidiary. The
  [contribution schedules](examples/acme/financials/tax/profile.yaml) group
  reference rates by employer, country, currency and year. Within a schedule,
  two rates for one kind require different subdivisions. A listed rule
  alone does not determine an individual's payroll deduction.
- A [registration action](examples/acme/legal/action-items/de-gmbh-anmeldung.yaml)
  links the responsible entity, person and accepted filing. Later actions
  depend on the registration. Closing an action with an unfinished prerequisite
  fails, as does a dependency cycle. An accession number or receipt reference
  documents the claim. It cannot authenticate the filing.
- [Market sizing](examples/acme/market/tam-sam-som.yaml) cites the segments.
  The [go-to-market plan](examples/acme/market/gtm-strategy.yaml) identifies the
  analysis and competing products used at decision time. Check comparable
  amounts in descending order. An incomparable currency or unit leaves the
  comparison open. A [retention cohort](examples/acme/metrics/cohorts/early-adopters.yaml)
  ties counted returns to one product and discloses its rounding precision.
- A [partner listing review](examples/acme/governance/decisions/0033-partner-extension-review.md)
  brings together the SDK licence, product differentiation, mobile experience,
  processor review, partnership terms and documentation. Frontmatter links
  distinguish related decisions from a replacement of an earlier policy.
  A missing background citation in `related` warns in layer 5 so an
  append-only history can retain the original text. Run `report links --check`
  to reject missing citations. An unknown predecessor in `supersedes` fails
  validation. A matching decision number alone never establishes identity.
  The [pool decision](examples/acme/entity/equity/option-plans/2025-incentives.yaml)
  supplies a policy target. A grant needs separate authorization.
- A [brand foundation](examples/acme/brand/foundation.yaml) selects actual
  design and voice records. The API offering retains its own writing rules.
  [Creator ACME's October statement](examples/creator-acme/financials/actuals/2026-10.yaml)
  reconciles five streams to USD 92,600. It proves the selected amounts add up
  and checks explicit product and sponsorship links. Completeness of the source
  feeds and ownership of otherwise unassigned sales require separate evidence.

## What did a customer actually receive?

[Swim’s service register](crates/corpospec-report/SESSIONS.md) links the three
invoices to 11 booked places. The school postponed one junior session and
replaced it on May 16. The register shows 64 attendances across 66 delivered
visits. Replay May 9 instead to see the six visits still owed.

## When does delivery become revenue?

[Relay](examples/flows/relay.md) records 120 captures and six refunds across two
depots. The provider handles the entire USD 11,400 settled hire value. Only
USD 1,710 enters Relay's bank accounts. The per-depot counts and remittances
matter because equal changes in captures and refunds can leave every net
amount unchanged. Direct payments to hosts still need independent confirmation.

[Creator ACME](examples/flows/creator-q3/README.md) delivers a fixed sponsorship
over three months. The third placement triggers billing. October's deposit
settles the invoice. The 106,049 reported views cover three videos and can
include repeat viewers. Views, placements and cash have different units,
dates and sources.

[Studio's project invoices](crates/corpospec-types/COMMERCE.md#check-standalone-invoices-and-shared-deposits)
can be reconciled without a trade order. Check that shared deposits fit the
open invoices together, including signed refunds. A missing application or
an ambiguous split requires a separate statement review.

For coverage, a dated observation only counts once it is recorded. A reading
cannot cite a later bank booking, meeting or other source event. Multiple
scopes may supply readings on one date. The consistency check tests whether a
definition has a reading, leaving aggregation across scopes to an explicit
model. A legacy snapshot and a typed observation can describe the same
reporting day. Duplicate legacy snapshot rows remain errors.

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

## Migrating from v0.18.2 to v0.19.0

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
the new inventory with the prior one. Add a model incrementally. The v0.19.0 examples included all 15 scope decisions per company
and 170 requirements in total. The current examples have 207 requirements. `scripts/check_companies.py` checks each profile with both report
interfaces. Run `scripts/check.sh` for the full workspace checks.

## Reproduce the March close

ACME records the [Berlin subscription release](examples/acme/financials/journal/2026-03/03-berlin.yaml)
at EUR 3,000 × 1.10 = USD 3,300. It reduces deferred revenue (account 2100)
and increases subscription revenue (4000). The customer paid earlier. No cash
changes hands on this entry.

Run these commands on a development checkout with matching binaries.

```sh
corpospec validate . --corpospec-dir examples/acme
corpospec report trial-balance . --corpospec-dir examples/acme --entity entity/acme-corp --as-of 2026-03-31 --check --html march.html
corpospec-report trial-balance . --corpospec-dir examples/acme --json
corpospec content-hash examples/acme/financials/journal/2026-03/03-berlin.yaml
```

The [trial balance](examples/acme/financials/trial-balances/2026-03.yaml)
covers five posted journals including opening entries. Debits and credits
each total USD 9,765,300 across twelve accounts. Net balances use positive
debits and negative credits. The [cash position](examples/acme/financials/cash-positions/2026-03-31.yaml)
assigns five bank balances to those cash classifications. USD 7,300,000
includes a USD 1,100,000 tax reserve. USD 6,200,000 remains available.

| Result | What to do next |
| --- | --- |
| `reconciled` | Compare the journals and opening balances to independent source records. |
| `activity_only` | Opening balances are missing or fully offset. Verify the starting position. |
| `incomplete` | Identify the accounts and supply the posted journal range. |
| `invalid` | Resolve validation errors, including errors elsewhere in the company. |
| No matching trial | Check the entity and the exact snapshot date. |

`--check` requires at least one match and all selected balances reconciled.
Open an account in the HTML report to see each contributing journal,
effective date, posting date and gross movement. The HTML and structured
exports contain amounts and account and journal identifiers.
Protect them as financial records. A reconciled set of books can omit a
transaction entirely. Verify statement coverage, reporting policy and source
authenticity separately. Consolidation, change of control and translation
scenarios have their own [executable examples](examples/flows).

To test the check, work in a disposable copy. Change both USD legs of the
Berlin entry to 3,301. Validation should flag the stale digest. Review the
change, recompute the digest in that copy, and validate again. The entry
still balances but the conversion and the account totals no longer agree.

## Moving to the v0.21.0 development format

Review changes on a separate checkout with matching schemas and binaries.
Keep the prior release available while migrating. Rebuild generated clients
and inspect [path rules](schema-paths.json) before changing any IDs.

Two optional text fields now use names that work across companies.

* On an entity, `custom.relationship_to_operating_entity` can describe a
  service provider, holding company or another group member. It conveys no
  ownership rights. Use ownership records for a direct interest.
* On a role, `custom.ip_boundaries.employer_work` describes what the employer
  receives. Compare it with the work retained by the holder’s company and
  the linked contract. It cannot establish an assignment by itself.

The old properties remain readable and carry `deprecated: true` in the
schemas. The matching Rust accessors read either spelling. Saving a legacy
value preserves the original key. A second non-null value for the same fact
is an error, even if the texts agree. To migrate, upgrade every writer first,
move the value to the new key and validate the result. An older client can
silently drop an unfamiliar extension when saving. Keep the legacy spelling
while older writers are in use. The field register withholds both fields.
Custom PDF templates no longer receive this prose under either spelling.
Read the original records separately when reviewing the assignment.

For v0.20.0 records the two new references are optional. Supply them only
when the evidence supports the [registration and direct ownership checks](crates/corpospec-types/ORGANIZATION.md#registration-and-group-scope).
The new [survey calculation](crates/corpospec-types/COMMERCE.md#survey-participation)
adds a choice on definitions and observations. Update exhaustive matches in
generated clients and initialize new optional fields in Rust struct literals.
Leave the fields absent when writing to older readers. If adopting earlier
v0.20.0 changes at the same time, review the following areas.

* **Accounts.** Pair each chart reference with an `account_code`. Pair a bank
  registry reference with a stable `account_key` drawn from its accounts.
  Use an opaque business key, never a bank credential. Set `cash_classification`
  on cash accounts in the chart and link the cash position to a trial balance
  for comparison. Missing keys on older records can limit reconstruction.
  Ledger checks use up to nine fractional places, at most 15 significant
  digits for decimal inputs and a maximum magnitude of 9,007,199,254,740,991.
  Validation rejects a decimal token if decoding would change its value.
* **Payloads.** The CLI hashes compact UTF-8 JSON with sorted object keys,
  original array order and the top-level `content_hash` removed. Use the
  decoded document, including nested fields. The validator compares the
  SHA-256 digest on cap tables, equity transactions, entity lifecycle events,
  journals, trial balances, cash positions and cash forecasts. It accepts
  lowercase hex with or without the `sha256:` prefix. Review the source before
  updating any digest. Anyone able to change the record can recompute it.
* **Holders.** Supply exactly one of `person`, `organization` and
  `organization_name`. Identify the issuer on each class and separate
  unissued reserves from current holdings. Review the register and the
  dated transaction history before accepting a dilution estimate.
* **Workforce.** Link a [funded appointment](examples/acme/people/hiring/entries/platform-operations.yaml)
  to the signed contract, assignment and plan. Use the [dated review](crates/corpospec-report/WORKFORCE.md)
  to check mandatory tasks independently of pay.
  Point a performance review at a [review cycle](examples/acme/people/review-cycles/q1-2026.yaml)
  and a payslip at a payroll batch. Check service periods and distinguish
  partial payroll evidence from a complete roster. An internal approval
  cannot establish that a payment reached the recipient.
* **Portfolios.** Keep singleton paths for a single offering or use separate
  [lifecycle records](examples/forge/product/lifecycle) for distinct products.
  Check the product link on identifiers, storefronts, localizations and flags.
  Each [brand](examples/acme/brand/portfolio) can link to its own foundation
  and voice. Only link assets for which the company can establish permission.
* **Delegated work.** Connect [processor agreements](examples/swim/privacy/dpas)
  and subprocessors. Record actual notification and response dates separately
  from due dates. A calendar date alone can leave an hour-based deadline
  undecided. The [assessment](examples/swim/privacy/dpia/private-progress.yaml)
  remains under revision. A reference to an external receipt is a pointer.
* **Tooling.** Inventory the [MCP server](examples/acme/mcp/servers/acme-api.yaml)
  and [tools](examples/acme/mcp/tools) together. The check compares both ends
  of the registration and declared side effects. Keep credentials outside
  the checkout. Point a live tool at a registered server or identify its
  external evidence with an extensionless path such as `evidence/mcp/supplier`.
  When adopting a formerly local record under `mcp/servers/`, replace the
  old kind marker with schema metadata. Supply a responsible owner and
  entity, use `scopes_rpm` for custom rates and check each listed tool.
  The inventory never connects to a server or executes a tool.
