# Review recurring service

Three customers in [ACME’s pilot](../../examples/acme/commercial/subscriptions/)
prepay one workspace each. Each costs EUR 1,000 per month. Havel tests the
service in February. All three have paid access in March. Havel renews,
Mur pauses and Sihl cancels on April 1. April's invoice and usage are
unknown. Use the register to ask what customers were entitled to receive,
which intervals have evidence and which commitments remained at close.

```sh
corpospec report subscriptions . --corpospec-dir examples/acme \
  --from 2026-03-01 --as-of 2026-03-31 --known-on 2026-04-01 --check --html march.html
corpospec-report subscriptions . --corpospec-dir examples/acme \
  --from 2026-03-01 --as-of 2026-04-01 --json
```

| Service through | Known on | Active days from March 1 | With readings | With invoice lines | Monthly commitment |
| --- | --- | ---: | ---: | ---: | ---: |
| March 31 | March 31 | 93 | 0 | 0 | EUR 3,000 |
| March 31 | April 1 | 93 | 93 | 93 | EUR 3,000 |
| April 1 | April 1 | 94 | 93 | 93 | EUR 1,000 |

The register counts one day per active subscription, including both endpoints
of the requested window. The March interval for each customer was filed on
April 1. A prepaid invoice can exist earlier. The two dates control which
decisions and interval declarations enter the review. The underlying
company files are the current checkout. The report cannot reconstruct
historical edits, omitted customers or unrecorded decisions.

`--known-on` defaults to `--as-of` and cannot precede it. Use `--entity`
with a canonical billing entity ID. All records must validate, including
those outside the selected dates and company. A valid review prints before
`--check` returns 1 for no active days or any active days without both
billing and activity evidence. A zero reading counts as observed. One
reading for a month does not establish use on every day of the month.

## Record the agreement

Create one [subscription](../../schemas/subscription.schema.json) in
`commercial/subscriptions/` per recurring commitment. Use an ID matching
its extensionless path. Identify the billing entity, product, customer
and a non-draft agreement naming that customer. Customer agreements,
service contracts, licenses, consulting, supply and distribution contracts
can support recurring access. Name a metric if collecting readings.

- Record decisions in effective order. Each must be on file by the time
  a dependent decision is recorded. An effective day starts at midnight.
  Keep a decision source, such as the agreement, a customer order,
  collected audit evidence or an explicit `evidence/` pointer. A pointer
  is a lead for a reviewer. It does not authenticate a signature.
- Start with a free trial or activate directly. A trial requires its
  exclusive end. Activate, renew and amend each require fresh terms.
  Each term ends before `renew_on`. Access expires automatically without
  a further decision. Renewal must start at that boundary. A pause can
  immediately follow renewal on the same day. Otherwise days must differ.
- Paid days cannot precede customer onboarding. A free trial or prepayment
  can precede it. For a churned, terminated or archived customer, an explicit
  churn date is the latest possible service day. An active or paused record
  can reflect later reactivation. A snapshot cannot date those transitions.
- A pause suspends service and fees. Resume restores the retained rate
  without extending expiry. Cancellation and termination end access
  immediately. A later purchase requires its own agreement record.
- Give positive units and an exact positive price before tax in the
  plan currency. A flat commitment uses one unit. List prices must match a
  flat or per-seat plan. A contract rate records an agreed exception.
  The review cannot read the agreement text to verify that exception.
- Closing commitments include active rates only. The calculation adds
  exact amounts per currency after dividing unit price times units by
  1, 3, 12, 24 or 36 months. Non-terminating or finer decimals appear as
  reduced fractions. No currency conversion, usage fee, discount schedule,
  proration or revenue recognition is inferred.

## Connect a completed interval

Use ordered, non-overlapping periods wholly inside uninterrupted paid
service. Include the recording date and one or both forms of evidence.
An observation or an invoice line can only support one period. An interval
that ends after the cutoff contributes no evidence. For an interval that
starts before the window, count only the days inside the window.

1. Match the customer dimension to the canonical account ID. The metric,
   entity and service dates must agree. Reserved product, subscription,
   contract and entity dimensions must agree when supplied. A sourced
   reading requires a successful import naming this observation and
   the same integration. For manual readings use a dated audit collection
   or a matching sales delivery. The import manifest establishes neither
   the authenticity nor the numeric accuracy of incoming values.
2. Select the issued invoice and one-based line number. Match its entity,
   customer, product, currency, quantity, unit rate and net amount.
   A credit cannot support billing or serve as the invoice named by a
   recognition schedule, even if it includes a positive line.
   The period must cover a full billing cycle anchored on the term start
   or resumption. A pause or amendment can leave a partial period requiring
   separate review. An invoice can be prepaid or issued later, no later
   than the interval recording date. Collection is checked separately.
3. Optionally reference a deferred-revenue schedule spanning the interval.
   A named counterparty or source document must agree. Several customers
   can share a pooled schedule without an individual attribution. This
   link alone cannot establish the amount or time of recognition.

Run `python3 scripts/check_subscriptions.py` after building the workspace
to replay the [pilot schedule](../../examples/acme/financials/accruals/berlin-pilot.yaml),
its three prepayments and USD 3,300 journal release. The example uses an
explicit USD 1.10 per euro. Foreign currency diagnostics against the
USD parent remain visible. Review billing, bank value and booking dates,
service records and journal releases separately.

The interactive HTML and data-room appendix contain private identifiers.
The HTML includes the effective decisions and source links in scope.
Filtering changes the visible list only. Printing restores all selected
subscriptions. The appendix selects decisions by effective date and
intervals by full containment in the requested period. Use the command
above for a date-specific reconstruction.
