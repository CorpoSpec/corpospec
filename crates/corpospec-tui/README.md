# corpospec-tui

Ratatui-based terminal UI for browsing
[CorpoSpec](https://corpospec.com) Company as Code repositories.

Nine screens:

| Screen        | Purpose                                                          |
|---------------|------------------------------------------------------------------|
| Dashboard     | Entity / financial / health / OKR / team / decisions panels.     |
| Simulation    | Cash projection chart, monthly table, event editor.              |
| Runway        | Static + dynamic runway, milestones, profitability gauge.        |
| Dilution      | Round-terms editor, before/after cap tables, ownership bars.     |
| Compliance    | SOC 2 / GDPR readiness, controls table, next-step queue.         |
| Consistency   | Violations table with detail pane.                               |
| Validation    | Per-layer pass/fail + selected-layer errors and warnings.        |
| Data browser  | JSON tree of the loaded `CompanyData` aggregate, expand/collapse.|
| Report        | Coverage check + PDF generation kickoff.                         |

## License

Apache-2.0. See [LICENSE](../../LICENSE) at the workspace root.
