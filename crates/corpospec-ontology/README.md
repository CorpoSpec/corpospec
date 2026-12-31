# corpospec-ontology

Computation library for [CorpoSpec](https://corpospec.com) Company as Code
data. Pure functions over typed inputs — no I/O.

Capabilities:

- [Financing](FINANCING.md) projects debt, equity, fees and covenant checks.
- [Expansion](EXPANSION.md) compares market entry and remittance scenarios.
- [Consolidation](CONSOLIDATION.md) translates trial balances and eliminates internal entries.
- [Ownership](OWNERSHIP.md) separates voting control from economic rights and attributes income.
- [Adjustments](ADJUSTMENTS.md) schedules noncash journals and reconciles adjusted trials.
- [Continuous reconciliation](MONITOR.md) checks signed snapshots against open and closed periods.
- [Signed observations](EVIDENCE.md) verify event confirmations and link group cash to both operating plans with the optional `evidence` feature.
- [Value flows](FLOW.md) model capacity, inventory, time delays, decisions and outcomes.
- [Groups](GROUP.md) compose owners and settle intercompany transfers.
- [Reconciliation](RECONCILE.md) matches individual postings and gross movements.
- [Dispatch](DISPATCH.md) defines separately authorised requests and verified receipts.
- **Financial simulation** — monthly projections under a baseline plus
  parameterised events (hire, raise, churn, price change).
- **Runway** — static + dynamic runway, three-/six-/twelve-month cash
  milestones, profitability gauge.
- **Dilution** — pre-/post-money cap-table delta from a round, option
  pool refresh, founder dilution path.
- **Divergence** — projected vs. actual delta detection with
  configurable thresholds and severities.
- **Consistency** — cross-pillar findings (financial integrity, OKR
  confidence, brand contrast, market funnel ordering).
- **Compliance** — SOC 2 / GDPR readiness checker over a file-path
  evidence index.

The consistency review and Layer 4 validation share `check_balance_sheet`.
For legacy financial models, assets may differ from liabilities plus equity
by at most 0.01 in the model currency, inclusive. The check converts each
decoded amount to billionths before adding. It accepts finite amounts up to
2^53 − 1 in magnitude with up to nine fractional places, allowing tiny
floating-point evaluation errors. Precision lost when decoding numbers cannot
be recovered. Journal and trial balance reconciliation still require exact
agreement.

The bridge crate (`corpospec-bridge`) translates the CorpoSpec data
types into the input shapes consumed here.

## License

Apache-2.0. See [LICENSE](../../LICENSE) at the workspace root.
