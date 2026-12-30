# Direct and indirect ownership

Use `corpospec.ownership/v1` for the first reporting period after a group
acquires its interests. The program follows voting rights to determine control
and economic rights to allocate income. It rebuilds the trial balance of
every investee, including those outside full consolidation. All books use
one currency. For a wholly owned group with foreign currencies, see the
[translation and consolidation program](CONSOLIDATION.md).

## Run Ridge

[Ridge](../../examples/flows/group-close/ownership.json) is a synthetic
distribution group. Its reporting period runs from January 1 through
March 31, 2026. All amounts below are USD cents.

```sh
plan=examples/flows/group-close/ownership.json
work="$(mktemp -d)"
corpospec ownership --schema
corpospec ownership "$plan" --format json \
  --html "$work/ownership.html" --events "$work/expected.json"
cargo test --locked -p corpospec-ontology --test ownership
```

The Rust entry point is
[`corpospec_ontology::ownership::Ownership::run`](src/ownership.rs).
The report includes account movements, journal references, the effective
interests, consolidation entries and the control differences. The optional
offline review and event inventory each require a new output path. Event
export requires a passing close with 1–10,000 cash movements. Only the
six movements in fully consolidated books enter Ridge's expected inventory.
They still need separate confirmation.

| Investee | Direct holder and economic interest | Group votes | Parent economic interest | Method |
| --- | --- | ---: | ---: | --- |
| North | Ridge 70% | 60% | 70% | Full consolidation |
| East | Ridge 10%, North 50% | 60% | 45% | Full consolidation |
| Lens | North 30% | 25% | 21% | Associate |
| Harbor | Ridge 50% | 50% | 50% | Joint venture |

Ridge controls North's entire 40% voting block in East. Its own 20% of
the votes takes the group to 60%. Ridge's economic share of East is
`10% + 70% × 50% = 45%`. East earns 100,000, of which 45,000 belongs to
the parent and 55,000 to noncontrolling interests (NCI).

### Acquisition entries

The opening equity of each subsidiary represents the fair value of its
identifiable net assets in this profile. NCI at acquisition uses the
proportionate share of net assets. The program removes the acquisition
costs from assets and replaces them with the subsidiary's assets and
liabilities plus goodwill.

| Subsidiary | Debit opening equity | Debit goodwill | Credit investments | Credit opening NCI |
| --- | ---: | ---: | ---: | ---: |
| North | 2,000,000 | 100,000 | 1,500,000 | 600,000 |
| East | 1,000,000 | 60,000 | 660,000 | 400,000 |

At acquisition, use the **direct** economic block to avoid counting
minority interests twice. The minority in North already participates in
North's investments. For East the outside block is 40% at acquisition.
For current income, the 55% outside interest includes 15% held through
North by its minority owners.

### Income and closing equity

North charges East 50,000 for services consumed during the period. Eliminate
both the internal revenue and expense and the unpaid receivable and payable.
The service affects each entity's own profit before attribution. Across the
group the two effects cancel.

North recognizes 30,000 of Lens's 100,000 profit. Ridge recognizes 20,000
of Harbor's 40,000 loss. These amounts adjust the investments from 200,000
and 450,000 to 230,000 and 430,000 respectively. The two underlying books
contribute no gross sales or cash to the group.

| Consolidated entity | Own income | Equity-method income | Parent income | NCI income |
| --- | ---: | ---: | ---: | ---: |
| Ridge | 300,000 | −20,000 | 280,000 | 0 |
| North | 300,000 | 30,000 | 231,000 | 99,000 |
| East | 100,000 | 0 | 45,000 | 55,000 |
| **Group** | **700,000** | **10,000** | **556,000** | **154,000** |

Assets of 7,020,000 comprise cash of 5,800,000, other assets of 400,000,
equity-method investments of 660,000 and goodwill of 160,000. Subtracting
1,310,000 liabilities leaves 5,710,000 equity. Parent equity is 4,556,000
and NCI is 1,154,000. Net income of 710,000 reconciles to revenue of
1,500,000 less expenses of 800,000 plus 10,000 equity-method income.

To exercise the control, increase `reported.parent_income` by one and
decrease `reported.nci_income` by one in a copy. Total profit is unchanged.
The CLI emits the original calculation with two differences and exits
unsuccessfully. A fresh event inventory is withheld.

## Input and calculation rules

- Supply 2–64 distinct `entity/<id>` books and 1–512 interests. Use whole
  minor units, integer basis points and inclusive `YYYY-MM-DD` dates.
  Amounts and reported results must fit ±(2⁵³ − 1). Use distinct local
  evidence references for trials, journals, stakes, joint-control agreements,
  elimination pairs and the group controls. A reference names supporting
  material without authenticating it.
- Use the [journal format](CONSOLIDATION.md#double-entry) with debits
  positive and credits negative. Include at most 20,000 accounts and lines
  combined. Every book must open in balance with positive equity. Income
  and expense accounts open at zero. Opening and computed closing accounts
  use their normal debit or credit side. Use `equity` for opening equity.
  This program reserves `investment` for positive, fixed acquisition costs.
  Neither investment nor equity accounts can move during the period.
- Give each owner–investee pair one interest and one dedicated investment
  account in the owner's book. The declared cost must equal the account's
  opening balance. Every investment must have an interest. Declare a
  positive economic share and a voting share from zero to 100%. Neither
  total may exceed 100% for any investee. The graph must start at the parent
  and have no cycles. Every owner must be fully consolidated.
- Add the votes held by fully consolidated owners. A strict majority
  means control. A 50% voting block with a declared `joint_ventures`
  agreement means joint control. Remaining voting blocks of 20–50% use
  significant influence. This profile applies the equity method to joint
  ventures and associates. It rejects passive holdings and a joint-control
  declaration outside the 50% case.
- Direct and indirect interests use exact path products through five edges.
  The report writes `parent_economic_fraction` as a decimal string. For a
  subsidiary, round the group's direct share of opening net assets once
  to the nearest minor unit, ties to even. The remainder is opening NCI.
  The excess purchase cost is goodwill.
- For each equity-method investee, round the group's share of the signed
  result once. Apportion the magnitude by direct economic interests,
  distributing residual minor units to the largest fractional claims.
  Break ties by owner ID and restore the sign. Add each allocation to its
  owner's income and investment value. Any acquisition premium stays in
  that investment.
- Multiply each controlled entity's adjusted earnings by the parent's
  effective economic share. Round once, ties to even, and attribute the
  residual to NCI. Add both income allocations to the corresponding opening
  equity balances. Group assets must equal liabilities plus total equity.
- Link only fully consolidated parties through `due_from` against `due_to`
  or `internal_revenue` against `internal_expense`. Both sides require
  matching counterparties, link ID, evidence, opening balance, gross debits
  against credits and closing balance. A one-sided reversal fails even
  when closing balances still match.
- Every account closing and each independent `reported` amount is a
  control. Differences produce a provisional report with `passed: false`.
  Malformed structures, unsupported treatments, unmatched eliminations,
  invalid journals and arithmetic overflow return errors.

This fixed-interest profile assumes simultaneous opening acquisitions,
fair values equal to carrying amounts, cash consideration already recorded
and no changes in capital. It excludes distributions, bargain purchases,
unrealized internal profit, deferred taxes, impairment, losses beyond an
equity-method stake's carrying value and mid-period acquisitions or
disposals. Voting thresholds express the selected model. Review the rights
in actual agreements before applying it.
