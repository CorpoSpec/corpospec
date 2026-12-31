# Company analytics

Run from the workspace root with a built `corpospec` on your path. Each
directory needs a `manifest.yaml`. The default is `.corpospec`. Use
`--format json` or `--format yaml` to inspect sources, assumptions and findings.

```sh
corpospec runway --corpospec-dir examples/studio
corpospec simulate --corpospec-dir examples/acme --horizon 3 --format json
corpospec divergence --corpospec-dir examples/acme --format json
corpospec dilution --corpospec-dir examples/acme --investment 100000 --pre-money 1000000 --option-pool 10
corpospec consistency --corpospec-dir examples/acme --format json
corpospec compliance --corpospec-dir examples/acme --framework gdpr
```

A successful exit means the report ran. Findings, skipped checks and unmatched
periods appear in the report. Invalid inputs and missing projection or dilution
baselines fail the command. Run `corpospec validate` separately for repository checks.

When updating scripts, expect projections to use completed statements and
count revenue once. Divergence now pairs dates instead of file positions.
Consistency counts only checks with evidence. Read each report's status or
scope before interpreting zero findings.

## Runway and simulation

Both use the latest completed period as of today in UTC from `financials/model.yaml`
or `financials/actuals/`. Actuals win ties. Use one entity and currency. Forecasts
stay separate. Duration totals are averaged over complete calendar months.
An instant supplies monthly rates. The default `--cash-basis total` uses the full
closing `cash_and_equivalents` balance, which can include restricted cash.

Monthly net burn is the negative of operating cash flow. If absent, the projection
assumes same-month settlement of revenue, cost of revenue and operating expenses.
A negative projected balance measures a funding gap. With no net burn, the
machine-readable runway is `null` and `runway_status` is `no_net_burn`.

### Available cash and hiring costs

Reproduce the three estimates in the [interactive hiring scenario](https://corpospec.com/why/#runway).
The fourth command projects the balance over three months.

```sh
corpospec runway --corpospec-dir examples/acme
corpospec runway --corpospec-dir examples/acme --cash-basis operating
corpospec runway --corpospec-dir examples/acme --cash-basis operating --extra-burn 50000
corpospec simulate --corpospec-dir examples/acme --cash-basis operating --extra-burn 50000 --horizon 3
```

[ACME's March statement](../../examples/acme/financials/actuals/2026-03.yaml)
records USD 7,300,000 cash, including USD 1,100,000 in restricted funds.
At USD 355,000 monthly net burn, the two balances imply 20.56 months on
total cash and 17.46 months on operating cash. Spending another USD 50,000
per month reduces operating runway to 15.31 months and leaves USD 4,985,000
after three months.

These estimates hold March’s operating cash flow constant apart from the
cost of hiring. ACME’s plan assumes advance annual billings through June.
Before recommending a hire, an agent should ask how much cash customers
will pay in July.

Operating mode requires the selected statement's `custom.cash_split`.
When present, its `operating` and `restricted` amounts must be finite,
nonnegative and sum to reported cash. `--extra-burn` adds a recurring expense
in the statement currency, paid each month from month 0. It keeps headcount
unchanged. To model headcount too, use a hire event and avoid counting the
same salary twice. In JSON, `cash_scope` reports the opening balance choice
and `cash_basis` identifies the source of the burn rate.

### Operating cash flow and events

[Studio](../../examples/studio/financials/actuals/2026-q1.yaml) earned USD 22,400
in Q1 while operations consumed USD 16,000. Its closing USD 14,000 covers
2.625 months at that rate (2.62 in the text report).

Simulation holds the gap between operating cash flow and operating income
constant. Use 1–1,200 months (default 24). Month 0 is the first projected month.
To try a scenario, save this list as `events.yaml` and add `--events-file events.yaml`
to the simulation command above.

```yaml
- {type: capital_injection, month: 0, amount: 100000}
- {type: hire, month: 1, role: operator, monthly_salary: 5000}
- {type: revenue_start, month: 1, monthly: 500000, growth_rate: 0.02}
- {type: one_time_expense, month: 2, amount: 15000}
```

Hiring adds recurring salary immediately. A revenue change replaces that month's
rate, then grows it by 2% each month in this example. Use one revenue change
per month. The example ends month 2 with USD 6,370,000 and 48 people.
The initial headcount comes from `custom.headcount` or the active
roster including people on leave. Without either, the report shows additional hires.

## Divergence

Each forecast in `financials/forecasts/` needs an actual for the same entity
and exact period. Currency mismatches fail. Multiple scenarios compare separately.
The report lists shared metrics and unmatched statements. ACME's monthly actuals
have no matching forecast periods, so the status is `no_comparable_periods`.

Differences must exceed 15% for revenue, 10% for expenses, closing cash or
operating cash flow, and 20% for reported headcount. A change from zero is
flagged with a `null` percentage.

## Dilution

Use a positive pre-money valuation and a nonnegative investment in one currency.
The report assumes the currency of class par values when available. It counts
outstanding holdings in active classes and excludes treasury stock, existing
options, convertibles and unissued reserves. The additional pool defaults to
zero. Enter 10 for 10% of post-round
shares, with allowed values from 0 to below 100. Share counts round to whole shares.

Use `--entity` with the issuer's declared ID to select one table in a group.
The default requires a single issuer. To inspect the two example businesses, run

```sh
corpospec dilution . --corpospec-dir examples/roastery --investment 10 --pre-money 100
corpospec dilution . --corpospec-dir examples/acme --entity entity/acme-corp --investment 100000 --pre-money 1000000 --format json
```

Roastery has 100 issued membership units. An investment of 10 at a pre-money
valuation of 100 would add 10. Its direct shareholder would hold 100 of 110 units.

Subtract `treasury_shares` from `issued_shares` to obtain `outstanding_shares`,
the denominator for the pre-round price. `treasury_by_class` identifies where
the issuer holds stock. Those units still count against class authorization.
A parent company's investment in its subsidiary counts as outstanding.

Check `overissued_classes` and `existing_authorization_deficit` separately.
The latter accounts for shares already reserved within each class.
For planning, `additional_authorization_needed` assumes the proposed investor
shares and any additional pool each need separate authorization. It adds
those quantities to the existing class shortfalls. Unused capacity in one
class cannot settle another class's shortfall.
ACME's [Common A](../../examples/acme/entity/equity/stock-classes/common-a.yaml)
authorizes 10 million shares. The [stakeholder records](../../examples/acme/entity/equity/stakeholders)
list 6 million for Alex Chen, 4 million for Sarah Kim and 250,000 for Jordan Park.
This leaves a 250,000-share discrepancy in the example. The report cannot determine
which record needs correction. This scenario needs 1,325,000 investor shares
plus the 250,000 existing shortfall. See the [capitalization evidence review](../corpospec-bridge/CAPITALIZATION.md)
for the separate historical register and unresolved financing conflicts.

## Consistency and compliance

Consistency checks each available balance sheet and stock class, active contract
expiry, metric snapshots and OKR references. A key result can name a metric
by its declared ID or file path without the extension. Ambiguous identities
block the review. Unresolved references appear in the findings.

The review date limits contract expiry checks to active contracts already
in force. It also limits metric coverage to available readings. A corrected
batch only supplies coverage from `restated_on`. Its original date still
identifies duplicates. The PDF shows both dates without the correction reason.
The other checks use the current files.

To also compare each known measurement with its declared reporting cadence,
provide a review date and request freshness.

```sh
corpospec consistency --corpospec-dir examples/acme --as-of 2026-03-01 \
  --metric-freshness --format json
```

The January survey closed on January 30 and was recorded on January 31.
Before recording, `metric_snapshot_coverage` reports a missing reading.
The monthly reading stays current through February 28. On March 1 it
remains available and triggers a `metric_freshness` warning. A warning
does not fail `--deny-errors`. The output withholds the survey metric ID,
measurement values, dimensions and source details. Keep the report private.

The optional `metric_freshness` summary counts definitions without a known
reading and current and stale scopes. Any stale scope triggers one warning
for its metric. Without known readings the age check is skipped. A scope
uses the metric, entity, unit, currency and exact dimension pairs in any
order. Metric and entity aliases resolve locally. Legacy snapshots stay
separate by metric and optional batch unit. No unit conversions apply.
The validator still allows just one observation per entity, metric, date
range and dimension set. Changing currency or unit alone cannot create a
second reading for that same interval. A change across intervals leaves
the earlier scope visible until you review it.

* Use the latest measurement end known on the review day. A typed reading
  becomes visible on `recorded_on`. A single snapshot uses `as_of` or
  `date`. A batch uses `recorded_at`. A restatement delays availability
  without refreshing the measurement. Zero is observed. Null adds no evidence.
* Allow one day, seven days, or one, three or twelve calendar months from
  that end, inclusive. Preserve month ends and clamp other dates to the
  final day of a shorter month.
* A recent reading cannot establish that earlier intervals were covered,
  that all expected scopes exist or that the metric is still required.
  Review event-driven and retired scopes separately.

In Rust, `corpospec_report::freshness::review(&snapshot, as_of)` returns
the private availability dates used by consistency and a serializable
summary. Run full validation separately for the underlying business events.

Headcount and payroll recipients can refer to different employers, periods
or groups of workers. This review skips that comparison even when the company
has payroll data. For example, ACME supplies one payslip for a March batch
covering 47 recipients. Use `corpospec validate` to check the available statements
against batch totals. A sample cannot establish complete payment.
Zero checks produce `attention`.

Compliance counts nonempty regular files at expected SOC 2 or GDPR paths.
A partial match only indicates a related path. File contents, implementation
and control effectiveness remain unverified.
