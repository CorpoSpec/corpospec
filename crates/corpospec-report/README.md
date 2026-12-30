# corpospec-report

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
