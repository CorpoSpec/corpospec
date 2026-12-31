# Did the operator have current training on the day of service?

Check the employer's mandatory modules against two groups. The first is
the workforce serving at the end of the selected day. The second covers
each operator on each UTC day of a delivered [service session](SESSIONS.md).
A later completion can resolve a current gap while leaving an earlier class
uncovered.

```sh
corpospec report training . --corpospec-dir examples/swim --as-of 2026-06-01 --check
corpospec-report training . --corpospec-dir examples/fieldwork --as-of 2026-04-30 --entity entity/fieldwork --json --check
```

| Example | Current requirements | Delivery checks |
| --- | --- | --- |
| [Swim](../../examples/swim/people/training/admission-rehearsal.yaml) | Four people completed the admission rehearsal | Twelve operator session-days across seven dates. Only one class ran on April 18 and one replacement ran on May 16. |
| [Fieldwork](../../examples/fieldwork/people/training/plot-leaders.yaml) | Two plot leaders completed orientation. Two other roles fall outside this module. | No service series. The register cannot establish who led the volunteer shifts. |

Try the following dates with Swim. The records for the
[junior instructor](../../examples/swim/people/training-completions/admission-rehearsal-junior.yaml)
and [adult instructor](../../examples/swim/people/training-completions/admission-rehearsal-adult.yaml)
expire after September 12. The second command prints a review and exits 1.
The twelve spring session-days are still covered.

```sh
corpospec report training . --corpospec-dir examples/swim --as-of 2026-09-12 --check
corpospec report training . --corpospec-dir examples/swim --as-of 2026-09-13 --check
```

The example receipts, scores and dates are synthetic. Swim's March
training is separate from the [April 24 corrective rehearsal](../../examples/swim/operations/incidents/2026-04-18-roster.yaml).
Fieldwork's [shift procedure](../../examples/fieldwork/operations/sops/close-field-shift.yaml)
excludes orientation from the [volunteer hours](../../examples/fieldwork/metrics/observations/volunteer-hours-march.yaml).
ACME's
[awareness policy](../../examples/acme/people/training/gdpr.yaml) has
no corresponding completion register. An onboarding checklist, pay record,
policy or booking alone cannot establish that somebody was trained.

## Keep the evidence

1. Place each [module](../../schemas/training-module.schema.json) in
   `people/training/`. Use the owning entity and inclusive effective dates.
   A mandatory module with an empty `mandatory_for_roles` applies to everyone
   with that employer. Otherwise list each relevant role once. Keep prior
   versions with their effective dates when changing the policy.
2. Keep one [assignment](../../schemas/training-completion.schema.json)
   per person, module and assignment day in `people/training-completions/`.
   Match the ID to the extensionless record path. Resolve the person and
   module locally. Use an appropriate personal data classification. The
   assignment and completion require service with the module's employer
   under an effective policy.
3. For `assigned` or `started`, give `assigned_on` and `due_date` and omit
   outcome fields. For `completed`, add `completed_on` and a private
   `certificate_ref`. The optional score ranges from 0 to 100. No passing
   threshold is inferred. A renewal has a new assignment, completion day
   and receipt. Preserve earlier records.
4. Use a distinct opaque `evidence/…` reference for each outcome. A shared
   roster can use a separate line reference per person. Exact references
   already used for salary statements, signed contracts, funding, session
   delivery or cancellation cannot double as training receipts. An
   onboarding task may cite the same outcome for the same trainee and
   employer on or after the recorded training day. The tool
   never opens these references or authenticates their contents.
5. The last valid day is the earlier of `expires_on` and the module's
   refresher anniversary. Add calendar months to the completion date and
   clamp to month end if needed. With neither limit, the completion lasts
   while the module applies. An `expired` record requires an explicit last
   day and retains its earlier validity. A `waived` record requires a
   receipt and a last day, runs from `assigned_on` and has no score or
   completion. Waivers cannot satisfy a training requirement.

## Read the result

- `current.subjects` counts people by employer. `delivered.subjects`
  counts session-days. Each subject can have multiple required modules.
  Each module counts once per subject, even across overlapping roles.
  The review uses the directory role and all dated work assignments and
  non-draft contract roles in force. It respects contract end dates,
  recorded terminations and successor contracts. When a non-draft contract
  exists for a person and employer, coverage requires one in force on
  the day. Staff on leave stay in the roster. Service dates alone cannot
  establish availability.
- If the employer is absent from the directory, a single employer with a
  dated position in force provides the context for the directory role.
  A secondary assignment cannot erase the primary role. With concurrent
  employers, a module that might apply only because of an unplaced role
  needs review. A dated role that directly requires the module still counts.
- A planned hire with a future start enters the review on that start day.
  A planned status still on file then, or a missing start day, leaves service
  unassessed. A stated last day is inclusive. A position still in force
  outside the stated service dates also needs review. A last day before
  the first day is an invalid record.
- `delivered_sessions` uses recorded deliveries through the cutoff.
  The `days` breakdown follows the actual UTC interval, excluding the end
  instant. A class ending at midnight belongs to the preceding day. A
  cancellation or future delivery supplies no workday. A replacement with
  recorded delivery has its own check. Use `report sessions --check`
  separately to test whether all booked visits were delivered.
- A valid completion takes precedence over an open renewal. Otherwise
  each requirement contributes to one gap count, in priority order.
  An active waiver is `waived`, a past completion is `expired`, and an
  open assignment is `pending` through the due day and `overdue` after it.
  With no applicable assignment, the requirement is `missing`. A late
  completion counts only from its actual day. Dates cannot establish
  whether training preceded a session on the same day.
- A current role outside an active policy appears under `outside_scope`.
  Unclear service dates, unresolved employer scope, no active mandatory
  policy, or missing roles needed for selection leave a subject
  `unassessed`. A delivered operator with no applicable requirement is
  always unassessed. An employee with unknown employer scope cannot be
  excluded by selecting another entity.
- Use `--entity` with an entity ID or extensionless record path. Full
  validation precedes filtering. Broken evidence produces no report.
  `--check` requires at least one mandatory check, complete coverage of all
  current and delivered requirements, and no unassessed subjects. Without
  this flag, a valid review can show gaps and exit successfully.

Treat the aggregates as private. Even dates and small counts may identify
people. The output omits names, identifiers, scores and receipt locations.
The private field register withholds all individual completion fields.
Machine output labels the basis `recorded_training_coverage` and sets
`receipts_verified` to false.

This review uses the present checkout. It cannot date a directory role
change, reconstruct what was known at the time, detect an omitted policy,
prove competence or determine whether the recorded requirements suffice.
Keep a dated checkout to reproduce a decision.

For Rust, use `corpospec_report::training::Report::review` on a stable
directory or `corpospec_validate::layers::training::review` on all registered
records from a validated snapshot. The latter accepts up to 50,000 records,
100,000 distinct work dates and a bounded expansion of two million record,
role, session-day and assignment checks. Oversized reviews fail explicitly.
