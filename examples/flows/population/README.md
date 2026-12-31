# Which records belong in the company?

A company's model can require at least three customer readings. The wrong
three customers could still pass. Compare a separate, reviewed list of keys
and expected values with every document or every line of a registered type.

The public plans are synthetic examples frozen against the sample companies.
In a real review, build the plan from an independently obtained roster,
counterparty statement or source export. Keep the plan under separate
review, record its date, protect it like the source data and pin its approved
revision in CI. A stale or incomplete plan can match a stale or incomplete
company. This command makes no network requests.

## Try a passing and a failing comparison

Run from the checkout root with new private output paths.

```sh
dir=examples/flows/population
corpospec report population . --corpospec-dir examples/fieldwork \
  --plan "$dir/fieldwork.json" --check --require-schema training-completion \
  --html fieldwork.html
corpospec-report population . --corpospec-dir examples/acme \
  --plan "$dir/payroll-sample.json" --check --json --html payroll.html
```

The first command compares the two training completions, project milestones,
field observations and grant settlement. The second exits unsuccessfully.
One pay statement matches, but the batch lists 47 recipients. The difference
of 46 means this sample cannot support a full payroll review. It says
nothing about who actually received payment.

Use the unified command with `--format json` or the standalone command with
`--json`. Both report the same results. Without `--check`, a completed
comparison can return a hold with exit status zero. Malformed plans and
invalid checkouts are errors either way. The report lists schema names,
counts and up to 16 discrepancy locations per comparison. Numbers are
one-based. Document positions follow relative filename order within a type.
Expected row positions follow plan order. Line positions follow array order.
The first differing column follows all key columns, then all value columns.
A duplicate is an extra occurrence of an already counted key. A missing
or empty collection is one incomplete document.

## Choose a starting point

| Pillar | Example | Comparison |
| --- | --- | --- |
| Entity | [ACME](acme.json) | Dated ownership rights and shares by holder, class and acquisition date |
| People | [Fieldwork](fieldwork.json) | Assigned volunteers, qualifying completions and certificate references |
| Governance | [ACME](acme.json) | Decision identifiers, dates and status in Markdown front matter |
| Financials | [Studio](studio.json) | Invoices by entity and number, customer, due date, currency and amounts |
| Legal | [Studio](studio.json) | Agreements, dates, status and contractual amounts |
| Product | [Forge](forge.json) | Revisions and trade identifiers by issuer and start date |
| Market | [Relay](relay.json) | Marketplace fees, hire quantities and amounts on each order line |
| Operations | [Roastery](roastery.json) | Inventory movements by entity, day and sequence, including lot and unit |
| Metrics | [ACME](acme.json) | Each customer’s workflow count and evidence, even when the total stays at 86 |
| Integrations | [ACME](acme.json) | Completed imports and accepted record IDs per run, checked against row counts |
| Brand | [Creator](creator-acme.json) | Asset revision, medium, approver and permitted time interval |
| Creator | [Creator](creator-acme.json) | Releases, outlets, measurement intervals and sponsorship amounts |
| Knowledge | [ACME](acme.json) | Terms, owners, review dates and exact source references |
| Privacy | [Swim](swim.json) | Processor chain, response dates and retention batches |
| Sustainability | [Fieldwork](fieldwork.json) | Boundary, measurement, unit, period, owner and evidence by observation |

The ACME list checks the one example payslip as a sample. Only the separate
[payroll plan](payroll-sample.json) also requires the full recipient count.
For the three successful ACME imports every row was accepted. Use
[import replay](../imports/) to handle attempts with rejections and retries.

## Plan format

Print the structural schema with `corpospec report population --schema`.
The SDK also checks company identity, vocabulary, selector syntax, key
uniqueness, exact tuple widths and limits. For example, the following
excerpt of Fieldwork’s plan is enough for a standalone training review.

```json
{
  "version": 1,
  "company_id": "fieldwork",
  "populations": [{
    "schema": "training-completion",
    "keys": ["$/person", "$/module", "$/assigned_on"],
    "values": ["$/status", "$/completed_on"],
    "expected": [
      ["people/team/finn", "people/training/plot-leaders", "2026-02-02", "completed", "2026-02-24"],
      ["people/team/iris", "people/training/plot-leaders", "2026-02-02", "completed", "2026-02-24"]
    ]
  }]
}
```

- Each comparison covers the entire type in a stable checkout. There is no
  date or status filter. Include every expected key once. A plan must have
  at least one comparison and each comparison needs a positive expectation.
  Use separate checks for an expected absence.
- `$/id` reads a document field. `$file` reads the exact relative filename.
  Use `"rows": "/entries"` to require a nonempty collection on every document,
  then read `@/holder` for each entry or `@` for a scalar entry. Use JSON
  Pointer escaping for slashes and tildes. Avoid positional array indices
  in place of a line comparison. Only selected fields participate.
- A top-level collection can have an explicit `empty_for` list of document
  IDs. Each listed document must exist with that field absent or equal to
  `[]`. Null and populated arrays fail. Every other document still requires
  a nonempty collection. Keep at least one positive row expectation.
  In [ACME](acme.json), the January survey uses the whole invited
  population. Its dimension list must be empty. It still needs its own
  evidence link. March workflow readings require customer dimensions.
- Each tuple starts with the composite key, followed by values in listed order.
  Booleans, visible text without control or invisible formatting characters
  and integers from −9,007,199,254,740,991 through
  9,007,199,254,740,991 are exact. Strings and numbers never coerce.
  Missing, null, fractional and floating point cells cannot match. Select
  integer minor units with currency and scale for exact money. Use
  [measures](../measures/) for decimal calculations. References must match
  literally. The comparison never follows an external pointer.
- To compare distinct rows against a parent register, add
  `"control": {"schema":"payroll-batch","keys":["$/id"],"count":"$/recipient_count"}`
  to the payslip comparison with keys `["$/run","$/person"]`. Parent keys
  match a proper prefix of each child key. Each parent must have a unique
  group and an integer count from 0 to 100,000. The report separates
  shortfalls, excesses, unmatched groups and invalid parent documents.
  Expanding one group cannot compensate for a shortfall elsewhere.
- Pin required document types with repeated `--require-schema`. Use
  `--require-all` to require a document comparison for every registered
  type present, including the manifest. A line comparison alone cannot
  satisfy a required document type. Use both flags if an entire type
  could disappear. Add `--require-mapped` to hold on unregistered YAML.
  All three flags require `--check`.
- Plans are limited to 8 MiB, 512 comparisons, 50,000 expected rows per
  comparison, 16 key columns and 32 value columns. Selectors are bounded
  to 512 bytes, text cells to 4,096 bytes and expanded comparisons to
  100,000 observed rows and a 64 MiB processing budget.

## Evidence boundary

This check uses the registered YAML and decision metadata seen by the field
inventory, with structural validation and reference checks. It excludes
decision prose, artifact bytes, unregistered content and other columns.
Use lowercase `.yaml` at registered paths and `.md` under
`governance/decisions/`. A `.yml` in a registered collection blocks
comparison. Unrelated Markdown, top-level `schemas/` and `.git/` are
outside the inventory. The counts themselves can be sensitive. Store review files privately.
Use [signed confirmations](../confirmations/) to check the provenance of
supported measurements. Keep the approved source population separate from
the company being tested.

Run `python3 scripts/check_population.py` after building both binaries.
The test exercises the fixed plans, substitutes keys in every comparison
and swaps amounts between holders and readings between customers. A
separate traversal tests every registered example file. Its filenames are
derived from the example checkout and provide no independent assurance.
