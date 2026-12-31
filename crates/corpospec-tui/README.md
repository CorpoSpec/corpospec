# Browse a company in the terminal

Run the interactive terminal from the workspace root with a public company.

```sh
cargo run --locked -p corpospec-cli -- tui . --corpospec-dir examples/creator-acme
```

A directory containing `manifest.yaml` also works as the positional argument.
For example, `corpospec tui examples/forge` reads and validates the same folder.
Using the repository root with `--corpospec-dir` keeps the workspace's `schemas/` directory available to the coverage check.

## Find a field

Press `/` and type `thumbnail_impressions_ctr`. Search checks keys and values even inside collapsed folders.
Use the arrows to select the April 29 audience snapshot. Press Enter to reveal its position in the tree.
The reported value is 4.42. Press Enter again to inspect the full value, then Esc to return.
Use Left to return to a parent, Right to expand, and Home, End or Page Up and Page Down to move through a long list.

Screen 8 has three views.

- `y` opens the source YAML by folder and filename. This includes fields outside the report model and registered decisions' YAML front matter.
- `a` opens the typed report aggregate, including decisions.
- `i` opens the schema inventory. Expand a schema and its `fields` to see how many valid records use each field.
  Zero means the field was not observed. It may be optional.

Paths start at the view name and escape `/` as `~1` and `~` as `~0`.
Start a query with a slash to search paths. For example, type `//YAML/creator` from the dashboard.
The dashboard includes source file counts. The inventory excludes unmapped and invalid records.
Inspect validation findings before relying on figures.

## Trace a sale

Open `corpospec tui examples/forge`. Type `//YAML/market/orders/cedar-bend.yaml/lines/0/offer`
and press Tab on the search result. The Links view selects the connection from `lines[0].offer`
to `market/offers/m42.yaml`. Press Enter to follow it, then `f` to see the offer fields.
Esc twice returns to the order. Press `i` to select the first incoming reference and follow
the delivery record. Tab returns to your original search and selection.

| Key | Action |
| --- | --- |
| Tab | Open links from a source record, field or search match. Press again to restore Data. Outside search, `l` also toggles links. |
| Up, Down, Home, End, Page Up, Page Down | Navigate the list. `j` and `k` also move down and up. |
| `o`, `i`, `b` | Jump to the first outgoing link, incoming link or boundary. |
| Enter, Right | Follow a typed link, or read the selected field in the fields view. |
| `f` | Switch between the current record’s links and its source fields. |
| Space | Read the full path, field names or value. Scroll long text with the arrows. |
| Esc, Left | Return from details or fields, then step back through up to 64 records. |
| `?` | Show link controls. |

Outgoing and incoming counts describe typed records. Each pair lists all referencing fields
on the source record. Plain text that resembles a filename creates no link.
Boundaries include untyped company files, artifact pointers, external references and broken
links. The broken count is a subset of boundaries. A wrong type or a missing target cannot
be followed. The terminal never opens a file or URI from a reference.

Links use the same local snapshot and reference rules as `corpospec report links`.
Invalid registered records or ambiguous IDs can disable tracing. Use screen 7 for validation
and press `r` after repairs. Reloading discards the previous view and history.
Treat the displayed filenames, field names and values as private company data.

## Navigate

Use `1` through `9` to jump or `[` and `]` to cycle screens.
Press `?` for help, `r` to reload, `q` to quit or Ctrl+C to exit from any mode.
Use arrow keys or `j` and `k` to move. A smaller terminal shows one dashboard panel at a time.

| Screen | Actions |
| --- | --- |
| 1 Dashboard | Tab selects a panel. Enter opens its records or the related screen. |
| 2 Simulation | Left and Right adjust the horizon. Use `v` for the full monthly table, `e` to add an event, Tab to select events and `d` to delete a selected event. |
| 3 Runway | Compare closing cash with projections for months 3, 6 and 12. Scroll for assumptions. |
| 4 Dilution | Press `i` to select or change issuer in a group. Choose terms with the arrows. Enter edits or confirms. Esc restores the previous terms. |
| 5 Compliance | Tab switches between SOC 2 and GDPR file checks. Enter displays control details. |
| 6 Consistency | Select a finding to read its explanation. |
| 7 Validation | Enter runs all layers. Choose a layer and use Page Up and Page Down for details. |
| 8 Data | Search, expand and inspect fields. Tab traces a source record’s links. |
| 9 Report | `c` compares canonical schemas with model coverage. `g` generates `company-briefing.pdf` at the repository root. `o` opens the last generated file. |

Simulation months start at zero. In the event form use Left and Right to select the event type
and Tab to advance fields. Enter growth as a fraction such as `0.05` for five percent.
Financial screens use the latest completed statement and display its currency.
Period revenue and expenses are monthly averages. Cash is the closing balance.
Simulation and round edits remain in memory. Treat the screen and generated PDFs as company data.

## Interpret the results

- Cash starts from the latest completed actual or model. Monthly operating cash flow determines burn
  when available. Otherwise the projection assumes same-month collection and payment. The table
  labels headcount from the statement's `custom.headcount` or the current active and on-leave roster.
  Without either source, the simulation counts only new hires.
- A new option pool defaults to 0%. Enter 10 for ten percent of post-round shares. Treasury stock,
  existing options, convertibles and unissued reserves are excluded. Treasury shares still consume
  class authorization. The authorization gap adds class shortfalls
  and proposed new authorizations for the selected issuer. Screen 6 checks all issuers.
  ACME's common-a class exceeds authorization by 250,000 shares even when other classes
  have spare capacity. Reloading clears the issuer selection. Round terms stay in memory,
  so check the currency before reusing them for a different issuer.
- Consistency checks each balance sheet, including forecasts, and counts metric observations through
  the current UTC date. Skipped checks lack input data. The terminal uses the report loader, which can
  omit invalid records. Check the dashboard and validation screen before relying on a result.
  Use `corpospec consistency` for the CLI's strict input checks and machine-readable output.

## Test

```sh
cargo test --locked -p corpospec-tui
```
