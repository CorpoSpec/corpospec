# Reproduce ACME’s April recovery and credit review

The API slowed down on April 15. The team restored the affected route with
an index and later reported a 10% Enterprise service credit. Did the notice
meet both deadlines? Was the credit based on slow requests or on the monthly
availability measure?

Run these commands from the repository root with the CLI on your path.

```sh
corpospec validate . --corpospec-dir examples/acme
corpospec lifecycle . --corpospec-dir examples/acme \
  --plan examples/flows/continuity/plan.json --require credits
corpospec report links . --corpospec-dir examples/acme \
  --from operations/services/api --to operations/runbooks/customer-comms --check
```

The [plan](plan.json) checks the selected records and their relationships.
The database exercise stands alone. The credit review follows the incident
and the April 29 meeting. To replay all five stages, compare decimal
measurements and challenge the results in temporary copies, run the script
with Python 3.10+ and the repository’s Typst 0.15.1 toolchain.

```sh
cargo build --locked -p corpospec-cli
python3 scripts/check_continuity.py
```

## Follow the evidence

| Date in 2026 | Question | Recorded evidence |
| --- | --- | --- |
| April 1 | Could the database recover within its objectives? | The [recovery test](../../acme/operations/dr/postgres-prod.yaml) reports 1.2 hours against a four-hour recovery time objective and seven minutes against a 15-minute recovery point objective. The [failover runbook](../../acme/operations/runbooks/postgres-failover.yaml) also records a 52-second promotion and a 4.5-minute repair measurement. They describe different parts of the drill. |
| April 8–9 | Who contacts customers if internal messaging fails? | Erin Foster led the [tabletop](../../acme/operations/bcp/2026-04-08-tabletop.md). The [process model](../../acme/operations/processes/incident-response-drill.yaml) followed on April 9. The [draft runbook](../../acme/operations/runbooks/customer-comms.yaml) includes later review guidance and a proposed drill on the January 2027 review date. |
| April 15 | How soon were customers notified? | The [incident timeline](../../acme/operations/incidents/2026-04-015-api-degradation.yaml) records declaration at 09:20 UTC and both notices at 09:31. Eleven minutes meets the [plan’s](../../acme/operations/bcp/customer-comms-outage.yaml) 15-minute status page and 30-minute enterprise contact limits. |
| April 15 | How did the team restore service? | The [index change](../../acme/operations/changes/cr-2026-04-001-postgres-index.yaml) completed at 09:45 UTC. Verification at 09:55 covered two five-minute windows. Reported run creation p99 fell from 8.2 seconds to 320 ms. The database stayed online. |
| April 29 | Which threshold applies to releases? | [Decision 0032](../../acme/governance/decisions/0032-run-latency-check.md) adopted a [350 ms p99 check](../../acme/metrics/kpis/run-creation-p99.yaml) for each window. The [May 5 upgrade](../../acme/operations/changes/cr-2026-04-002-rds-upgrade.yaml) remains approved, with execution and verification unrecorded. |
| May 4 | Who reviewed the monthly results? | [Meeting action A3](../../acme/knowledge/meetings/2026-04-29-run-creation.yaml) and the incident’s second corrective action record Erin’s review after the April 30 close. |

## Calculate the credit

| Plan | April availability | Availability target | Separate p99 objective | Credit owed |
| --- | ---: | ---: | ---: | ---: |
| [Enterprise](../../acme/operations/slas/enterprise-2026.yaml) | 99.92% | 99.95% | 500 ms | 10% |
| [Pro](../../acme/operations/slas/pro-2026.yaml) | 99.93% | 99.90% | 800 ms | 0% |

Only the monthly availability objective backs a credit in these agreements.
Select every band whose threshold is at least the measured availability.
Take the largest qualifying credit and apply the contractual cap. Enterprise
qualifies only for the 10% band. Pro qualifies for none. The 12 affected
customers tell us neither the eligible fee base nor the amount paid.

The validator applies the calculation to periods covered by the current
terms when exactly one backed objective identifies availability and the
agreement supplies a ladder. The period rows have no objective identifier.
With multiple backed objectives the validator checks the percentages, dates
and cap but leaves attribution to a separate review.

## Challenge the result

The script tests an overrun of each recovery objective, a wrong runbook,
a late notice, a higher recovery latency, mismatched credit rates, a switch
to latency as the contractual trigger and a review before the month closed.
It checks the reported figures against each other. Independent request logs,
monitoring samples, delivery receipts, customer balances and proof of
settlement are outside this example. The local exercise summary is a
reconstruction. The dashboard identifier and the [audit evidence
record](../../acme/legal/security/audit-evidence/2026-index-approval.yaml)
point beyond the supplied files.
