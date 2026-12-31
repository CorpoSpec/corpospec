# Reconciling capitalization records

`cap_tables` builds one table per issuer. `cap_table_for` selects a table by
declared entity ID. `cap_table` retains the single-issuer default. The
[CLI](../corpospec-cli/ANALYTICS.md#dilution) and terminal use these same tables.

## What contributes to outstanding shares

| Record | Treatment |
| --- | --- |
| Stock class | `entity` names the issuer. A legacy `custom.entity` path or the issuing entity on related records can supply the scope. A class without evidence of its issuer is ambiguous when multiple issuers are present. |
| Stakeholder | Record one `person`, one local `organization` reference, or an `organization_name` for an outside institution. An outside institution's identity is its stakeholder ID. Different institutions may have the same display name. |
| Direct shareholder | `entity` issues the units, `party` holds them. Count escrowed or restricted units while they remain issued. Exited holders must carry zero units. |
| Treasury stock | Use `kind: treasury` when the direct holder is the issuer. The issuer's own shares consume authorization in that class and are excluded from outstanding units. A parent holding a subsidiary's shares is a separate party. |
| Matching positions | Sum lots within each holder record. A direct shareholder and stakeholder for the same party and class must agree on units and founder status. Count the position once. |
| Share register | Check the issuer, holder, class, effective date, quantity and available certificates against the cited posted acquisition. The latest register supplies the basis only when no current holdings are supplied. A subsequent posted change requires fresher evidence. |
| Unissued reserves | `reserved_shares` reduces available authorization within its own class. Exclude these units, options and potential conversions from issued ownership. |

Use declared IDs consistently in all related records. Keep one position per
holder and class in a register. This comparison supports whole-unit positions
with a matching acquisition and separately dated later additions. A register
entry that aggregates several transactions, a partial transfer or a changed
balance may require a new register or a separate ledger review. Fractional
units cannot enter the integer dilution calculation. The check does not replay
every transaction, verify signatures or certify beneficial ownership.

## Reading treasury positions

For each class, `issued` includes the `treasury` quantity. The table totals
them as `issued_shares` and `treasury_shares`. The round uses the difference,
`scenario.total_outstanding`, and assumes no treasury stock is reissued.
With 115 issued units including 15 in treasury, a pre-money valuation of 100
implies 1 per outstanding unit. An investment of 10 adds 10 new units.
The 110 outstanding units after the round exclude the 15 in treasury.
If the class authorized just 100, the existing shortfall is 15. Planning
the new issue separately requires another 10 authorizations.

The same issuer test applies to a stakeholder identified through
`organization` or to a register entry that refers to that stakeholder.
Keep explicit issuer IDs when the same company holds stock in more than one
entity. An outside institution's display name alone cannot identify treasury.

## What the checks establish

The CLI and terminal read nested equity collections and compare transaction
`content_hash` with the original decoded payload before resolving path aliases.
The SDK receives typed values and cannot verify the original file spelling.
When local entity, team or investment-vehicle records are present, an issuer
or holder reference must match the right collection. A standalone extract
can omit an entire party collection. Run `corpospec validate` against the
complete company for missing documents, schema constraints,
all cross-references and the rest of the company checks.

Posted acquisitions less outgoing transfers, cancellations and repurchases
give a lower bound for each party and class. Compare it to the latest
register at its date and separately to current holdings, where supplied.
For example, 100 posted units with 99 cancelled still require at least one
unit in that position. The test allows earlier holdings whose opening
transactions are absent. A split, conversion or reclassification changes
the unit basis for a class. Only movements after that date enter the lower
bound. This check cannot prove the number of unrecorded transactions.

The PDF presents holdings by class and shows each issuer's latest register
separately. A dash means no holding was supplied. The tables can describe
the same position. Use the CLI or terminal comparison before relying on
them as evidence of ownership. On the terminal dilution screen press `i`
to select an issuer and again to switch. Verify the input currency each time.

## Correct an equity transaction

Mark the original `reversed` and post exactly one transaction with
`reversal_of` set to the original ID. A draft cannot cancel an event.
A correction cannot itself be reversed. Both dates on the correction
must be on or after the corresponding dates on the original. Match the
issuer, class, holder, instrument, option plan and quantity. Use the same
declared plan and instrument IDs throughout an extract. The CLI does not
index their files when loading equity.

Use the same event type or one of these offsets. A transfer correction
must exchange the source and destination parties.

| Original | Allowed alternative offset |
| --- | --- |
| Stock issuance | Stock cancellation |
| Stock cancellation or repurchase | Stock issuance |
| Option grant, warrant issuance or convertible issuance | Cancellation of the same kind |
| Plan pool increase or decrease | Opposite change to the pool |

An issue effective January 3 and reversed effective February 1 can
support a January 31 register. From February 1 onward neither transaction
supports a register entry. Supply a newer register if the latest one still
cites that issue. A register uses the effective date alone. A historical
cap-table snapshot also limits evidence to transactions signed by
`generated_at`. Current holdings include all posted corrections in the
extract. Both legs drop out of the posting comparison, even when the
correction itself looks like another issuance or cancellation.

The bridge checks each historical register entry against its acquisition.
It compares the posting lower bound only with the latest register and with
current positions. A reversal does not edit a supplied holding. Review the
remaining lots independently, especially when opening history is incomplete.

## Validate a historical snapshot

A snapshot describes its own date. The validator uses historical
authorization from that snapshot. Later changes to the current class do
not revise history. Basic units assigned to holders must exhaust each
class. The diluted positions may leave room for unallocated units and
projected conversions. Percentage fields use the corresponding basic or
diluted total, with a rounding allowance of 0.005 percentage points.
Quantities and price times quantity are checked at up to nine fractional
places. A transaction that triggers a snapshot must be posted for the same
issuer and effective by the snapshot date. Checks of this arithmetic and
the payload digest do not establish completeness of the transaction log.

## Reading the ACME evidence

The [formation snapshot](../../examples/acme/entity/equity/cap-tables/2025-06-15.yaml)
and [September register](../../examples/acme/entity/equity/share-registers/2025-09-18.yaml)
record 10 million founder shares. The current [stakeholder files](../../examples/acme/entity/equity/stakeholders)
include a later 250,000-share director position and 3 million preferred shares.
The January [employee reserve](../../examples/acme/entity/equity/stock-classes/common-esop.yaml)
is unissued. The issued basis is 13,250,000 shares. Common A exceeds its
authorization by 250,000. The bridge leaves this finding open.

Several separate sources disagree. Their differences matter when evaluating
whether the financing can be reconciled.

* The [incorporation resolution](../../examples/acme/governance/resolutions/001-incorporation.yaml)
  states USD 0.0001 common par. The [class](../../examples/acme/entity/equity/stock-classes/common-a.yaml)
  states USD 0.00001.
* The [investor relations closing record](../../examples/acme/ir/cap-table-events/2026-01-15-series-a-close.yaml)
  reports 3,214,286 preferred shares across three investors. Its post-money
  percentages total 111.1%. The [registered preferred class](../../examples/acme/entity/equity/stock-classes/series-a-preferred.yaml)
  and current positions show 3 million shares across two investors.
* The [investor relations register](../../examples/acme/ir/shareholder-register/register.yaml)
  reports 14,250,000 outstanding shares and a different option pool.
  Both investor relations files are company-specific extensions. Importing
  their counts as additional positions would double-count the same financing.
* The [January accounts](../../examples/acme/financials/actuals/2026-01.yaml)
  distinguish USD 9 million gross, USD 500,000 of note conversion and
  USD 500,000 of assumed costs, leaving USD 8 million net financing.
  Matching the net amount to a class description cannot resolve the
  conflicting share quantities or prove the conversion.

For an actual close, obtain the signed allotment schedule, effective class
authorization and conversion documents. Compare the bank receipts and fees
with the posted journal before approving a replacement register.
