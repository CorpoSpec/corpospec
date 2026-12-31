# Entity transition review

Was a subsidiary registered on a particular date? Would a closure leave
unresolved work? The transition report evaluates lifecycle events in one
validated checkout. It writes no company records and takes no action.

## Reproduce a correction

Copy the synthetic [Studio overlay](../../examples/flows/transition/studio)
into a temporary copy of the Studio example. Run these commands from the
workspace root. Use a fresh output filename for each private HTML report.

```sh
d=$(mktemp -d)
cp -R examples/studio "$d/company"
cp -R examples/flows/transition/studio/. "$d/company/"
corpospec report transition "$d" --corpospec-dir company --as-of 2026-03-31 --html "$d/march.html"
corpospec report transition "$d" --corpospec-dir company --as-of 2026-03-31 --known-on 2026-04-04 --check
corpospec-report transition "$d" --corpospec-dir company --as-of 2026-03-31 --known-on 2026-04-05 --json
```

| Known through | Studio at March 31 | Workshop at March 31 | Handoff |
|---|---|---|---|
| March 31 | Dissolved on March 26 | Active | Four items to review |
| April 4 | Active after correcting a mistaken deregistration to a seat change | Active | No terminal entity |
| April 5 | Active | Inactive following a March 30 dormancy declaration | No terminal entity |

The original review lists the Mill House appointment, the outstanding tender
set, the March 24 design invoice and one contract whose local owner needs
confirmation. The correction removes the reason for an exit review.
The work itself may still be open.

## Interpret the history

- Both date cutoffs include the named day. `--as-of` selects effective events.
  `--known-on` selects recording dates and defaults to `--as-of`. An earlier
  knowledge date can project changes scheduled in advance. A later one
  incorporates late filings and corrections. Future effective events already
  recorded appear as `scheduled`.
- Each correction is a complete replacement event, with a new ID and
  `corrects` pointing to the prior event of the same entity. Its recording
  date must be strictly later. To correct it again, link the next record to
  the last correction. A known replacement supersedes the earlier event
  even when the new effective date moves into the future. There is no
  cancellation-only event.
- Formation establishes pre-incorporation. Registry entry establishes
  activity. Dormancy and liquidation produce an inactive status. Lifting
  dormancy can restore activity. Absorption into another entity, completed
  liquidation and deregistration end the entity. A subsequent registry
  deletion can follow liquidation or absorption. Other changes, including
  ownership and name changes, preserve the current phase.
- Within one day, formation precedes registration. Administrative changes
  precede dormancy, then liquidation resolution, start, completion or merger,
  then registry deletion. Record IDs break ties for display. Conflicting
  same-day dormancy actions, inconsistent transitions and later events after
  deletion require an explicit correction.
- `anchored` means an effective formation or registry entry was observed.
  A `partial` history can still identify a terminal event. `unobserved` means
  no visible events. `unsupported` means that the requested reconstruction
  lacks recording dates or the historical sequence cannot be interpreted.
  The undated entity status and Git metadata never supply missing evidence.
  The full checkout including future records must validate first.

Use `--entity` with an ID or a local path without its extension to select
one entity. With `--check`, the report exits unsuccessfully after printing
unless at least one entity was selected, each selected history is anchored
and no handoff items remain. Use `--format json` or `--format yaml` on
the unified CLI. The standalone command supports `--json`.

## Limits of the handoff review

Only entities with an effective terminal event trigger this review. Dates
on work records must be through the earlier cutoff. Work uses the supplied
checkout. Contract and invoice statuses lack recording dates. Their
historical availability cannot be reconstructed.

- Agreement obligations carry an entity and dates. The review flags those
  effective by the cutoff without a closure on or before that day.
  A recorded closure needs at least one dated source by that cutoff.
  Draft invoices, unaccepted decisions and rejected evidence do not qualify.
  Availability of a source alone cannot establish substantive performance.
  Review future commitments separately.
- A resolution needs a named decision maker and at least one approved agenda
  item for the obligation's contract. The item can name that agreement by
  ID or local path. An item without a contract link counts only when the
  resolution's `related_contracts` identifies that agreement alone. A rejected,
  deferred or withdrawn item for the same agreement leaves the resolution
  inconclusive. An approval for another contract cannot clear this one.
- Active or disputed contracts may be linked through such an obligation or
  the explicit counterparty. Contracts have no owner field. Unassigned
  candidates appear once, even in a filtered review. Check renewals past a
  stated expiry and confirm responsibility before any handoff.
  A current expired or terminated label does not close an earlier review.
  With no dated end or an end on or after the cutoff, timing remains open.
- The list includes issued and received invoices marked open and unsettled
  timing questions. A paid flag alone cannot establish when payment
  occurred. The current record needs distinct, reciprocal, reconciled
  same-currency bank applications covering positive gross value exactly,
  with both booking and value dates through the cutoff. Each application
  must be positive for both receivables and payables. A supplier payment can
  have a negative bank movement. Each bank row must identify just that
  invoice, match the signed amount and agree on any named counterparty.
  Grouped deposits still need allocation review. A signed credit and its refund stay in
  review even when the invoice is marked paid. FX, credit notes, write-offs
  and incomplete evidence also remain for review.

Keep all output private. It includes IDs and dates. Review employment,
assets, tax, licenses, data retention and other responsibilities separately.
An empty queue cannot establish discharge, legal authority, counterparty
acceptance, completeness of the record set or execution of a transfer.

The Rust API exposes `entity_lifecycle::replay` for one entity’s canonical
IDs. `latest` evaluates all supplied events including scheduled ones.
`corpospec_validate::layers::transition::Register` verifies content hashes
before resolving aliases. A digest only detects change relative to a
trusted copy. The compatibility scalar `derive_status` cannot distinguish
unsupported or absent history. Use the checked API for decisions.
