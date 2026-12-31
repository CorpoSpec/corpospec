# Who can use this procedure today?

A current postmortem can point to an overdue recovery procedure. Start
with ACME’s [published April review](../../examples/acme/knowledge/artefacts/run-creation-review.yaml)
and follow its reference to the database failover runbook.

```sh
corpospec report readiness . --corpospec-dir examples/acme \
  --as-of 2026-07-15 --from knowledge/artefacts/run-creation-review
```

The article is due for review on July 30. The
[runbook](../../examples/acme/operations/runbooks/postgres-failover.yaml)
was last drilled on April 1 and due for another drill on July 1. Its
successful execution records a separate fact. Check the service to see
what else relies on this procedure.

```sh
corpospec-report readiness . --corpospec-dir examples/acme \
  --as-of 2026-07-15 --from operations/services/api --html api.html --json
```

The [service](../../examples/acme/operations/services/api.yaml) points to
the database recovery plan and a customer communication plan. The
[April tabletop](../../examples/acme/operations/bcp/2026-04-08-tabletop.md)
met its stated objectives. The linked communications runbook is still a
draft. Recovering a database and contacting customers need separate
evidence. The [incident replay](../../examples/flows/continuity/README.md)
can still reproduce how the team handled its April incident.

The offline view puts findings first. A record can have no local finding
while a supporting procedure needs review. The overall result covers all
selected records. Select **Overdue**, expand a record and follow a reference
to jump to the linked record. A jump clears the filters. Printing includes
the whole selected scope, including collapsed records. Keep the report
private. Paths and dates can identify sensitive work even without personnel
records.

## Use the review in a check

Both CLIs require a calendar day. The unified CLI accepts `--format json`
or `--format yaml`. The standalone CLI accepts `--json`. Without `--check`
a valid report can contain outstanding issues. With `--check` both commands
present the report and then fail on any finding or an empty document scope.
An input error stops the review before output. Use `corpospec validate` and
`corpospec report links` to investigate invalid records or ambiguous aliases.

```sh
corpospec report readiness . --corpospec-dir examples/forge \
  --as-of 2026-05-13 --from operations/bcp/inspection-outage --check
```

This checks one plan, the sleeve process and three SOPs. The process cites
each SOP twice through different fields. Each record appears once and both
references remain visible. Try these other cases without editing the examples.

| Company | Review day | Evidence |
| --- | --- | --- |
| Roastery | 2026-08-17 and 2026-08-18 | The carrier plan’s first recorded test counts from August 18. |
| Relay | 2026-06-05 | The duplicate receipt procedure records an April drill and a May incident execution. |
| Swim | 2026-12-18 | The register procedure missed its December 17 drill deadline despite an earlier successful execution. |
| Studio and Fieldwork | 2026-06-30 and 2026-07-01 | The approved SOPs move from due today to overdue. |
| Creator ACME | 2026-06-30 | Knowledge is planned. The empty procedure scope cannot pass the gate. |

## Interpret the scope

Use `--from` with an exact local ID, filename or extensionless path. A
selected service needs a directly linked plan or a current assigned
runbook. Without `--from`, the report starts from current operating
documents and services with those links. Services without procedures
are outside that default review. Select one directly to check it.

| Starting record | Links checked |
| --- | --- |
| Service in general availability or maintenance | Business continuity and disaster recovery plans, plus current runbooks pointing to this service through `system`. A plan’s direct runbook must cover this service or a named direct service dependency. |
| Business continuity plan | Business process and optional runbook. |
| Disaster recovery plan | Parent continuity plan and optional failover runbook. |
| Process map | SOP references and task procedures. Check workflow execution separately with `process`. |
| Runbook | Parent SOP and active local system. Starting here avoids expanding all the system’s sibling procedures. |
| SOP | Owner and the responsible or accountable assignments for each step. |
| Published knowledge artefact | Explicit SOP and runbook citations. Decision and product citations remain available through `report links`. |

The check uses the current checkout’s statuses. Drafts, archived and retired
documents stay out of the default starting set. Selecting one directly or
following a procedure link to it requires review. Stale, broken or in-revision
procedures remain visible. A new published article that explicitly supersedes
a still-published predecessor prompts review of that predecessor. Scope does
not extend to meeting prose, company-specific files, arbitrary dependencies
or opaque documents. Confirm shared procedures across entities separately.

- A deadline remains current through the stated day. The report checks
  explicit dates, without inferring an interval from cadence text. It
  excludes future evidence and reports a missing usable review or drill.
- Each plan needs an eligible test from its effective date through the
  chosen day. The latest day wins. A failure on that day takes precedence
  over a pass. A pass with observations remains distinguishable. A runbook
  execution never resets a drill date.
- Each document needs an owner recorded in service for the entity. When a
  role names an employer, that employer must match the reviewed entity.
  A role record or planned headcount alone cannot staff a step.
- Each process node must identify one declared lane. Each lane needs a
  distinct visible identifier and a staffed role. Each SOP step needs a
  responsible or accountable assignment and at most one accountable role.
  The report checks staffing for each of those assignments.
- SOPs and runbooks need strictly increasing integer step numbers, visible
  instructions and a visible check for each step. A knowledge artefact
  needs a body reference without empty or dot path segments. The report
  checks the reference without reading the body.
- Dated service uses contracts, termination dates and work assignments.
  A contract needs both a start date and a signature on or before the review
  day. The prior contract stops covering a role when its successor starts,
  even if a later signature leaves a gap. Stated last days are inclusive.
  Assignment history takes priority over contract role labels. Where neither
  exists, the review uses a dated team entry and its role. A missing employer
  can resolve only in a single-entity checkout. Leave and planned status do
  not establish coverage. A departed worker needs a known end date.
- `later_start` flags a current owner whose documented service starts
  after the last review, drill or eligible test. This is a prompt to confirm
  handover and by itself does not fail the check. The report cannot infer
  ownership changes from biographies or backup arrangements.

A pass means the selected records satisfy these checks. It provides no
assurance of actual staffing, capability, access, recovery or a drill of
the exact version in use. Reconstruct prior undated statuses by reviewing
the corresponding historical checkout. The report never executes a
runbook or fetches opaque references. It omits commands, personnel
references, incident notes and contact fields from the output.

## Rust SDK

```rust
use corpospec_report::readiness::Report;
use std::path::Path;

fn review() -> anyhow::Result<()> {
    let report = Report::review(
        Path::new("."), "examples/forge", "2026-05-13",
        Some("operations/bcp/inspection-outage"),
    )?;
    println!("{}", report.text());
    report.write_html(Path::new("inspection.html"))?;
    report.enforce()
}
```

Use a stable checkout. Validation covers the company before narrowing
the procedure scope. The report supports up to 4,096 selected records
and 16,384 links. Each result path is a printable local stem up to
512 bytes. HTML output requires a new file and uses no external services.
