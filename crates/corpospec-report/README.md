# corpospec-report

The optional `close` feature adds an offline [group close](../corpospec-ontology/CONSOLIDATION.md)
report. Use `corpospec close --html <new.html>` with the linked programs, book,
policy, evidence and reference date, or pass an evaluated report to `close::html`.
Review the control results, individual confirmations and disputes, translations,
eliminations, financing schedule and expansion scenarios without a network connection.

PDF briefing generator for
[CorpoSpec](https://corpospec.com) Company as Code repositories.

Loads a `.corpospec/` tree into a typed `CompanyData` aggregate, then
renders a multi-section briefing via [Typst](https://typst.app)
templates. Sections cover the entity profile, people, product, market,
financials, governance, brand, legal, integrations, cap table, plus
data-room appendices.

## CLI

```bash
corpospec-report generate <root>             # produce company-briefing.pdf
corpospec-report coverage <root>             # verify schema → model field coverage
```

For a complete field inventory and an interactive HTML view, see
[lifecycle reviews](LIFECYCLE.md). Run `corpospec-report fields . --json`
for documented fields and `corpospec-report fields . --sources --json`
for a private list of local keys and files.

### Select a period and sections

From the workspace root, generate a January investor update with three sections.

```bash
corpospec-report generate examples --corpospec-dir acme --profile monthly-update \
  --period 2026-01 --sections financial-highlights,key-metrics,okr-progress \
  --output january.pdf
```

The profiles are `founder-briefing`, `monthly-update`, `board-pack` and
`data-room`. Use `--section-order` to move selected sections to the front.
Each ID must be unique. Covers retain the primary entity's identity. Custom
templates receive the full aggregate, so review their contents before sharing.

- `YYYY`, `YYYY-QN` and `YYYY-MM` select inclusive calendar windows.
  Financial statements and sustainability periods must fit entirely inside.
  Decisions, resolutions, meetings, incidents, changes and releases use the
  event date. Overlapping objectives keep their original dates and latest
  progress. Other registers describe current state.
- The summary uses the primary entity's latest actual by closing date, then
  its model if no actual exists. Forecasts remain labelled separately.
  When no statements exist, local bank rows are counted by currency and
  value date. These counts cannot establish a balance or completeness.
- Optional company snapshots in `metrics/snapshots/*.yaml` use a local
  convention. Supply a metric definition reference in `metric`, an ISO
  `date`, a finite numeric `value` and optionally an inclusive `as_of` date.
  Alternatively use a monthly batch with `period` (YYYY-MM), `recorded_at`
  (an ISO date within the month) and a `values` array of `metric` and
  `value` pairs. A null batch value represents a missing reading. Zero counts.
  The latest complete reading per metric appears in its source units.
  Duplicate readings on a closing date are ambiguous and stop generation.
- Progress is `(current − start) / (target − start)`. A missing or
  unchanged baseline has no progress percentage.

## Review the operating model

Use `corpospec-report pillars . --json` to compare all fifteen pillars with
the [company model](../../PILLARS.md). Add `--check` to enforce the company’s
chosen requirements. Use `--html review.html` to save a local review without
record values, owner names or source paths. The data-room PDF includes operating
records with their values. Treat that PDF as confidential.

## Coverage gate

Run `coverage` on a root containing the complete set of published schemas.
The check rejects missing schema files, unknown slugs and canonical fields absent from the model.
Template coverage runs separately in the [integration tests](tests/coverage_test.rs).

## Templates

Default templates live under `template/`. Per-section files in
`template/sections/` consume `data.<pillar>` keys populated by the
loader.

## Tests

Run `cargo test -p corpospec-report` from the workspace. The PDF tests use
the Typst CLI and the templates' pinned packages. For an offline run, populate
`TYPST_PACKAGE_CACHE_PATH` with the packages and their dependencies first.
The tests load `examples/acme` and `examples/creator-acme` and check the
schemas in `schemas/`. Set `CORPOSPEC_DIR` to an absolute directory containing
`manifest.yaml` to use another dataset for the general report tests.
Example-specific tests continue to exercise the bundled fixtures.

## License

The source and templates use [Apache-2.0](../../LICENSE).
The bundled font files use the SIL Open Font License 1.1. Each family
includes its copyright and license notice.

| Family | Upstream files | Notice |
| --- | --- | --- |
| Inter | [4.1 release, `extras/ttf/`](https://github.com/rsms/inter/releases/tag/v4.1) | [LICENSE.txt](fonts/Inter/LICENSE.txt) |
| JetBrains Mono | [2.304 release, `fonts/ttf/`](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304) | [OFL.txt](fonts/JetBrainsMono/OFL.txt) |
| Space Grotesk | [2.000, `fonts/ttf/static/`](https://github.com/floriankarsten/space-grotesk/tree/03507d024a01282884232081fc6011c09ff4e849/fonts/ttf/static) | [OFL.txt](fonts/SpaceGrotesk/OFL.txt) |
