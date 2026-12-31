# Which invoices have cash evidence?

Studio issued USD 62,400 for two stages of the same job. The
[survey invoice](../../examples/studio/financials/subledger/invoices-issued/mill-survey.yaml)
and its [receipt](../../examples/studio/financials/subledger/bank-transactions/mill-survey.yaml)
agree on USD 24,000. The [design invoice](../../examples/studio/financials/subledger/invoices-issued/mill-design.yaml)
has no recorded receipt. Its remaining USD 38,400 falls due on April 23 and
becomes one day overdue on April 24. A USD 7,200 supplier payment settles a
separate obligation.

```sh
corpospec report collections . --corpospec-dir examples/studio \
  --as-of 2026-04-24 --entity entity/studio --html studio.html
```

The report shows how much each entity owes and is owed in each native
currency. Use `--entity` with a local entity ID or extensionless record
path to narrow the results. Validation covers the full checkout.

## Compare the dates

```sh
corpospec report collections . --corpospec-dir examples/acme \
  --as-of 2026-02-27 --format json
corpospec-report collections . --corpospec-dir examples/acme \
  --as-of 2026-03-02 --check --json
```

ACME's three invoices total EUR 3,000. All remain open on February 27.
Each [receipt](../../examples/acme/financials/subledger/bank-transactions/havel-druck-march.yaml)
has a February 27 value date and a March 2 booking date. March 2 is the
first day both dates are visible. All EUR 3,000 was booked after the due
date and none was valued after it. These measures can overlap and do
not determine a contractual late fee.

The cutoff includes issued invoices from their issue date, supplier
invoices from receipt, and bank rows through the later of booking and
value date. A partial payment reduces the open amount when supported.
Status, links and plan details reflect the current checkout. To see the
information available to an earlier reviewer, use that revision.

## Read the evidence

- **Payable** is ordinary invoice gross less recorded withholding. See
  the [invoice controls](../corpospec-types/COMMERCE.md) for line checks.
  The report counts drafts separately and excludes credits and write-offs
  from ordinary balances. Review the latter two separately before netting.
  Local draft payment links and draft-linked journals still require review.
  A supplier number must be visible and unique for one vendor and legal
  owner within a receipt year. Outer spaces do not distinguish numbers.
  Nonzero VAT needs a positive rate and the same sign as the line net.
  Withholding above the stated percentage of gross needs a separate review
  of the tax basis or rounding. No tax treatment is inferred.
- **Applied** adds explicit invoice payments in invoice currency when
  their local statement is visible. An invoice marked paid supplies no
  amount by itself. External payment links are counted separately.
- **Supported** requires a reconciled statement on a keyed account, the
  same owner and currency, and the correct direction. A customer payment
  is an inflow and a supplier payment is an outflow. The invoice links
  on the statement must match the invoices claiming it. Every share of a
  split must be explicit and together they must exhaust the bank amount.
  An incomplete split supports none of its invoices. Foreign currencies
  and non-unit FX rates require separate reconciliation.
- **Statement review** identifies missing HBCI or EBICS statement IDs,
  conflicting exact invoice references and possible duplicate transactions.
  A statement ID can cover multiple transactions. Review the source before
  attributing ambiguous amounts. A matching reference alone proves no receipt.
- **Open** is payable less supported. This includes amounts that may
  have been paid without sufficient links. The report separates upcoming,
  due today and overdue amounts.
- **Counterparty review** preserves a supported numeric allocation but
  flags a missing or different payer or payee. A processor or third party
  can pay a bill. Attribution still requires review. A customer plan flag
  compares owner, currency and effective dates at issue where available.
  It cannot establish the agreed invoice price or payment.
- **Outside invoices** counts reconciled rows with no structured invoice
  connection or customer or vendor signal, including eligible journal-only
  links. Fieldwork's [USD 120,000 grant](../../examples/fieldwork/financials/subledger/bank-transactions/springwater-award.yaml)
  and [USD 9,000 payroll](../../examples/fieldwork/financials/subledger/bank-transactions/coordination.yaml)
  fall here. Neither contributes to its USD 54,000 of supported supplier
  payments. The program does not interpret descriptions or verify these
  classifications. A customer or vendor row with no allocation, an
  invoice-related journal without an explicit split, or an unreconciled
  row needs review.

## Use the gate

`--check` requires positive supported invoice cash, no open amounts even
before their due dates, and no unresolved statement allocations, uncertain
counterparties, external payment links, credits or write-offs. A valid
report prints and saves before the gate exits unsuccessfully. Invalid
records stop the review. Use `corpospec validate` locally for detailed
diagnostics. The gate cannot establish that all receipts were imported,
authenticate the bank source or certify the entire bank reconciliation.

Use `--format json` or `--format yaml` on the unified CLI and `--json` on
the standalone CLI. Amounts are decimal strings with up to nine fractional
digits. Statement amounts are signed. Direction totals use magnitudes.
Numbers link rows within one review and can change with the selection
or revision. Keep the results private even though they omit names,
account references and descriptions. The offline HTML requires a new path.
