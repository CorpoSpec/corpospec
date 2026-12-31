# Ownership, work and spending authority

The records in [organization.rs](src/organization.rs) describe dated rights,
capacity, pay and observed payments. Run the validator from the workspace root.

```sh
corpospec validate . --corpospec-dir examples/acme
corpospec validate . --corpospec-dir examples/fieldwork
```

Each YAML file uses its path without the extension as its `id`. References
use those IDs. Dates are inclusive, except that a revocation takes effect at
the start of `revoked_on`. Omit `effective_through` on an open-ended assignment,
leave policy or holding. One hundred basis points represent 1%.

| Document | Collection | What validation checks |
| --- | --- | --- |
| Ownership link | `entity/ownership/` | Direct voting and economic rights separately, over time |
| Work assignment | `people/assignments/` | Concurrent workload, employer dates and self-management |
| [Workforce entry](../corpospec-report/WORKFORCE.md) | `people/hiring/entries/` | Seat authorization, contract, initial assignment, onboarding plan and completion evidence |
| Leave policy | `people/leave/policies/` | Type, dates, employing entity and positive duration of linked leave entries |
| Payroll batch | `people/payroll/batches/` | Gross, deductions, employer contributions, pay dates and approval |
| Delegation | `governance/delegations/` | Who can approve, action, per-decision limit, term and optional spending restrictions |
| Approval decision | `governance/approvals/` | Independent requester and approver, matching subject and authority on the decision date |
| Cash account | `financials/cash-accounts/` | Stable identity, lifetime and optional match to one bank registry entry |
| Settlement | `financials/settlements/` | Account, statement reference, unit, direction, value date, outflow approval and any bank transaction link |
| Agreement obligation | `legal/agreements/obligations/` | Agreement, owner, due date, spending ceiling, closure date and evidence |

## Registration and group scope

A German profile can name one local `regulatory-filing` in
`handelsregister.incorporation_filing`. Select an approved incorporation in
`de_handelsregister` with a filed artifact reference. The entity and filing
must both identify Germany. The filing must resolve to the same entity as
the profile. Match its accession number to the register number, including
any registration number on the entity. Use the filing’s effective date
for `first_registration`. Leave this reference absent if accession and
register identifiers serve different purposes.

Set `consolidation.members[].direct_ownership` only when one local
`ownership-link` describes the parent’s entire direct stake in this member
at inclusion. The holder must be the reporting parent and the owned
entity must be the member. The interest interval includes both endpoints.
Membership begins on `inclusion_date` and ends before `exclusion_date`.
Overlapping memberships of this entity cannot claim the same period,
including by alternate filenames. Later changes of interest may require
separate records.

Where supplied, the minority percentage and the parent’s economic
interest must add to 100% in exact basis points. Voting rights may differ.
Leave the reference absent for indirect holdings or multiple ownership
paths. Neither the consolidation method nor the existence of control
follows from this comparison. Use [separate group books](../corpospec-ontology/CONSOLIDATION.md)
to check currencies and eliminations.

## Two examples

**ACME** records [the parent's direct interest](../../examples/acme/entity/ownership/eu-subsidiary.yaml)
in the European subsidiary. Aggregate each holder's instruments into one link per
interval. Rights can differ from votes. Concurrent links cannot form a cycle,
overlap for the same holder and subject, or exceed 100% in either dimension.
Partial registers are allowed. For indirect ownership and accounting attribution,
prepare a separate [ownership plan](../corpospec-ontology/OWNERSHIP.md).

The [finance assignment](../../examples/acme/people/assignments/finance-lead.yaml)
allocates the CFO's full capacity. The validator sums assignments by person and
entity. A [flexible vacation policy](../../examples/acme/people/leave/policies/us-vacation.yaml)
omits annual minutes. Paid percentage and approval requirements describe the
policy. Accrued balances and actual approvals for individual leave requests
remain outside this check.

ACME's [March payroll batch](../../examples/acme/people/payroll/batches/2026-03.yaml)
covers 47 people. USD 773,500 gross less 216,580 in deductions gives 556,920
net. Employer contributions of 81,500 bring cost to 855,000. The
[decision](../../examples/acme/governance/approvals/march-payroll.yaml)
authorizes that full cost. A draft can record a rejected request. Approved or
paid batches must point back to their approved decision. Payroll summaries do
not require publishing individual payslips or prove that wages reached workers.

**Fieldwork** uses a [survey mandate](../../examples/fieldwork/governance/delegations/survey-payments.yaml)
to reserve a treasurer's disbursement authority for one cash account and one
[award condition](../../examples/fieldwork/legal/agreements/obligations/springwater-monitoring.yaml).
The [USD 6,000 payment](../../examples/fieldwork/financials/settlements/baseline-survey.yaml)
fits the USD 7,500 per-payment authorization and leaves USD 14,000 of the
USD 20,000 survey allowance. The settlement links the
[bank transaction](../../examples/fieldwork/financials/subledger/bank-transactions/baseline-survey.yaml)
whose signed amount is USD −6,000. A second payment needs its own approval. Every
outflow charged to the allowance counts toward its cumulative limit.
An inflow cannot restore spending authority. Spending limits stay within the
contract term. A final report may be due after the contract expires. Both
satisfied and waived duties require a closure date and supporting records.
A Markdown decision can be cited by its path under `governance/decisions/`
without the file extension. Layer 3 checks the file and Layer 5 checks the
decision’s structure.

For a one-time agreement with a known value, each individual spending ceiling
must fit within that value in the same currency. The comparison uses up to
nine decimal places and rejects finer precision. A recurring fee, an absent
value or a monetary amendment calls for a separate review of the lifetime
total. Multiple obligations can describe overlapping restrictions, so the
validator does not sum their stated ceilings.

## Precision and limits

Use `{ minor: 600000, currency: USD, scale: 2 }` for USD 6,000.00. Coefficients
are integers. Comparisons require identical currency and scale. Settlements use
positive amounts with `inflow` or `outflow`. Statement references must be unique
within an account. Use opaque identifiers without routing details. A settlement
can charge one obligation. To reconcile a settlement to a subledger row, set
`bank_transaction` and link the cash account’s `registry`. Each linked row must
be used once at most and agree on registry, reference, value date, currency
and signed amount. If a registry contains several accounts, the legacy row
alone cannot identify a specific account. Review that selection independently.
No match is inferred for unlinked bank imports, and there is no currency
conversion or automatic allocation from descriptions.

These checks cover the declared records. The operator remains responsible for
completeness, actual signing authority and the authenticity of bank evidence.
A decision record cannot initiate a transfer. No agreement value, bank transaction
or payroll summary is automatically converted into a second posting.
