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

## Exercise an early exit

The other [overlays](../../examples/flows/transition) add hypothetical
registry entries and exits to the corresponding companies. The original
operations continue. Compare dates on a disposable copy to see which
records still need attention. For example, at Forge a physical return
closes while the requested customer credit still needs confirmation.

```sh
d=$(mktemp -d)
cp -R examples/forge "$d/company"
cp -R examples/flows/transition/forge/. "$d/company/"
corpospec report transition "$d" --corpospec-dir company --as-of 2026-06-11
corpospec-report transition "$d" --corpospec-dir company --as-of 2026-06-12 --json --html "$d/forge.html"
```

| Overlay | What changes during 2026 |
|---|---|
| [Forge](../../examples/flows/transition/forge) | Five pieces await receipt on June 8. Five await disposition on June 10, one on June 11. June 12 leaves only a manual credit review. |
| [Swim](../../examples/flows/transition/swim) | Six visits lack recorded delivery on May 9. The replacement clears the queue on May 16. Two personal absences do not reinstate visits. |
| [ACME](../../examples/flows/transition/acme) | Three subscriptions carry access on March 31. On April 1 one continues, one pauses and one ends. The Berlin appointment appears on signature, March 24, and remains through September 30. Select `--entity entity/company-eu-gmbh` for Berlin. |
| [Fieldwork](../../examples/flows/transition/fieldwork) | A disbursement delegation is in term at exit. The March 31 board list becomes available for manual review that day. |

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
and both `work` and `manual_review` are empty. Use `--format json` or `--format yaml` on
the unified CLI. The standalone command supports `--json`.

## Read the two queues

`work_through` is the earlier of the two cutoffs. The review shows
outstanding items on that day, including those issued since an exit. It
does not catalogue every action that occurred after termination. A later
review can clear work when a dated end or completion becomes visible.
Only the selected terminal entities trigger a queue.

- `work` lists dated commitments, open records and gaps in their evidence.
  Quantities appear as exact decimal strings with their own units. Each
  row carries a source date, such as a booking or signature. Multiple
  quantities can belong to one case. Do not total across rows or units.
- `manual_review` lists requests and potential responsibilities that need
  separate confirmation. Its rows carry no quantities. They block an
  all-clear without asserting a financial liability or a person's authority.

The review uses the existing operational ledgers on the full checkout.

| Record | Inclusion and end of review |
|---|---|
| [Subscription](SUBSCRIPTIONS.md) | Trial and active rights appear from their effective and recording dates. A pause moves the record to manual review. Expiry, cancellation or termination ends the access check. The underlying agreement may still need review. The handoff uses both dates through `work_through`, even for later recordings. |
| [Service series](SESSIONS.md) | The booking date identifies the group. Count visits still lacking recorded delivery, including cancelled slots awaiting replacement. Actual attendance and payment are separate. |
| [Customer return](../../examples/forge/operations/returns/cedar-bend.yaml) | While open, show the authorized balance awaiting receipt separately from received units awaiting disposition. A fully handled case without a dated close stays open. A credit, refund, repair or replacement request goes to manual review from its request date. This format has no outcome record for that request. Even after physical closure, the review cannot clear it automatically. Confirm the outcome externally. |
| [Workforce](WORKFORCE.md) | A signed appointment appears even before work starts. Contract and assignment endpoints and termination days are inclusive. A successor takes over on its start day. If only a successor ends the old contract and the new signature is not yet visible, the old contract stays in manual review. An entry covers its initial assignment and current contract once. Standalone signed contracts and current assignments remain visible. A role on a directory page alone establishes no appointment. |
| Delegation | Both term endpoints are inclusive. The revocation date is the first day without the delegation. |
| Board | A dated list appears no earlier than its snapshot. A term with a recorded appointment and no earlier end triggers one manual row per board. Undated lists use the latest qualifying appointment day. Free text cannot establish departure. Indefinite appointments need external confirmation until a structured end is available. |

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
- Active or disputed contracts may be linked through such an obligation,
  a visible subscription's billing entity or the explicit counterparty.
  Contracts have no owner field. Unassigned
  candidates appear once, even in a filtered review. Check renewals past a
  stated expiry and confirm responsibility before any handoff.
  A current expired or terminated label does not close an earlier review.
  With no dated end or an end on or after the cutoff, timing remains open.
- The list includes issued and received invoices marked open and unsettled
  timing questions. A paid flag alone cannot establish when payment
  occurred. For a claimed payment, the review runs [collections](COLLECTIONS.md)
  on the full company through `work_through`. Invoices opened later and
  transactions with either booking or value dates later than that day cannot
  establish payment or create a reference conflict. Invalid collections inputs,
  such as duplicate visible supplier numbers for the same owner, vendor and
  receipt year, stop the check.
- Each invoice clears individually. It needs distinct, reciprocal, reconciled
  bank applications on keyed accounts covering positive gross value exactly.
  Each must match one invoice, owner, currency, direction and named customer
  or supplier. A supplier payment has a negative bank movement and a
  positive application. Missing HBCI or EBICS statement IDs, conflicting
  invoice references and possible duplicate transactions leave the affected
  invoice open for review. Review third-party payments, grouped deposits and
  withholding separately even when collections supports the amount.
  Signed credits, refunds, FX, credit notes, write-offs and incomplete
  evidence remain for review.

Keep all output private. Use neutral IDs and stock unit labels. Review pay,
severance, assets, tax, licenses, data retention and other responsibilities separately.
An empty queue cannot establish discharge, legal authority, counterparty
acceptance, completeness of the record set or execution of a transfer.

The Rust API exposes `entity_lifecycle::replay` for one entity’s canonical
IDs. `latest` evaluates all supplied events including scheduled ones.
`corpospec_validate::layers::transition::Register` verifies content hashes
before resolving aliases. On a full validated snapshot, `Register::dated_payments`
returns the qualifying private invoice IDs for a cutoff in one pass. The
single-invoice `dated_payment` helper returns false on invalid evidence.
A digest only detects change relative to a
trusted copy. The compatibility scalar `derive_status` cannot distinguish
unsupported or absent history. Use the checked API for decisions.
