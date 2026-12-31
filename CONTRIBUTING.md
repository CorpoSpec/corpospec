# Contributing to CorpoSpec

Start with a small example that reproduces the problem. Use invented data or
the public companies in `examples/`. Remove local paths, credentials and identifying
details from code, fixtures, logs and screenshots before opening a pull request.

## Development

Use rustup with the checked-in toolchain, Python 3.11 or later, and Typst 0.15.1.
Report checks require Poppler's `pdftotext` (`poppler-utils` on Ubuntu).
The PDF tests need the Typst packages referenced by the templates. Typst can
download them on first use. For offline use, populate its package cache first.

```sh
CI=true scripts/check.sh
```

The check runs formatting, Clippy, workspace tests, feature tests, TypeScript
exports, validation of every example company, report coverage and schema verification.
For a focused check use `cargo test --locked -p <crate>`.

### Replay the website examples

Use the exported company directories from a reviewed site checkout. Set
`CORPOSPEC_EXAMPLES_ROOT` to their absolute parent directory. Measurement
plans, transition overlays and other scenarios always come from this
workspace's `examples/flows/`. Without an override the tests also use the
local company records. CI exercises a company-only export during the
`--features schema` test pass. Run from the workspace root.

```sh
(
set -e
CORPOSPEC_EXAMPLES_ROOT="$(cd ../corpospec.com/content/examples && pwd)"
export CORPOSPEC_EXAMPLES_ROOT
cargo build --locked --workspace --bins
python3 scripts/check_companies.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_local_claims.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_programs.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_creator.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_continuity.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_retention.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_subscriptions.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_confirmations.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_imports.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_population.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_relay.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
python3 scripts/check_measures.py --examples-root "$CORPOSPEC_EXAMPLES_ROOT"
cargo test --locked -p corpospec-tui --test terminal
cargo test --locked -p corpospec-cli --test close --test transition
)
```

To check both the workspace and a website export, run the full suite twice.
The example suites use the selected root. Keep all eight companies from one
checkout for each run.

```sh
site_examples="$(cd ../corpospec.com/content/examples && pwd)" &&
  env -u CORPOSPEC_EXAMPLES_ROOT CI=true scripts/check.sh &&
  CI=true CORPOSPEC_EXAMPLES_ROOT="$site_examples" scripts/check.sh
```

The v0.20.0 export contains 991 registered documents. Both v0.21.0 and
v0.21.1 have 993, including a survey definition and its observation. The survey rule
must fail on an empty selection in v0.20.0 and match one of four ACME
observations in either v0.21 release. Every set checks first-pass yield
against Forge’s production execution.

The retention replay checks the schema comment for each release and compares
the underlying batch before applying the simulated hold. The field table
in `PILLARS.md` tracks the workspace. The export gets a separate field count.

After building the site with the same version and examples, add
`--site-indexes ../corpospec.com/dist/agents/examples` to `check_companies.py`
to compare source hashes, typed field paths and targets, company-specific
references and opaque artifact fields with the site indexer.

The first matrix compares validator output, schemas, record usage, record links, lifecycle
reports, trial balances, lot and location counts and each PDF profile across both interfaces. It requires
at least one valid example of every registered type. It compares conditional
link checks across all fifteen source pillars in both CLIs and offline HTML.
The cases include rules that should fail even when related records exist. The eight public examples also require a typed incoming or outgoing link for every registered record. Update the inventory in
[PILLARS.md](PILLARS.md) when changing the records or the registry. It checks the analytics
commands and reports missing prerequisites separately. Its fixed review date
keeps expired contracts reproducible. ACME's share authorization and Studio's
expired active contracts are expected findings. Inspect changes to these
findings before adjusting tests. The program matrix checks separate executable
inputs alongside the company records. The creator and marketplace scripts
also change individual source facts, sale prices and settlement timing in
disposable copies. The continuity replay checks notice, restoration and
monthly service credits separately. The retention replay compares dated
reviews with histories truncated on the same day. The subscription replay
compares recurring commitments with independent activity, statement and
billing records across trial, renewal, pause and cancellation. Each script also checks
that inconsistent evidence fails.

The close integration tests adapt a synthetic Atlas scenario to the entity,
jurisdiction, currency and a cash assumption from each company. They use
the same cash assumption as additional opening capital in Ridge and
Northstar, reconcile their trial balances, rerun the adjusted book and
stream the exported inventory through two ephemeral fixture signers. They make no claim that these companies actually raise
equity, own subsidiaries or have independent signed statements on file.

## Updating examples

Edit public sample records here first. Follow the [root registry](crates/corpospec-types/src/roots/registry.rs)
for file locations and include the published schema ID in the first YAML line,
including in decision front matter. Keep both example manifest versions aligned
with the workspace release. This is a convention for these examples. An independent
company may maintain its own content version.

Use existing IDs for references. Reconcile invoices with payments, revenue with
the relevant period, and physical quantities with the reported stock. Update
the company coverage in [roundtrip.rs](crates/corpospec-types/tests/roundtrip.rs)
when adding a company or migrating an extension. Run `scripts/check.sh`.
The [website](https://github.com/CorpoSpec/corpospec.com) imports the published
examples in its own release pull request.

If you change ACME’s launch campaign, feature status or March 2026 accounts,
check the [README walkthrough](README.md#try-it) and the website’s
[sales](https://corpospec.com/#sales) and [runway](https://corpospec.com/why/#runway)
examples against the new records. Keep hypothetical changes separate from
the company’s recorded results.

## Changing a schema

Edit the Rust models in `crates/corpospec-types/src/`. Register new roots in
`roots/registry.rs`. Add tests for validation, round trips and field coverage.
Review the [register rules](crates/corpospec-report/REGISTER.md) for every
new path, including every alternative in tagged records. Keep private
values out of the report before passing data to a template.
Choose an unpublished version before changing a published schema. On a
release branch, run `python3 scripts/release.py --prepare X.Y.Z` with a
higher stable version. It updates the workspace and exact internal pins,
runs `cargo update --workspace`, regenerates schemas and path rules, and
refreshes example headers and manifests. Review the diff and run
`CI=true scripts/check.sh`. Preparation leaves tagging and publishing to
the separate release process below.

Repeat the generation steps after further edits at the same unpublished version.

```sh
cargo run --locked -p corpospec-validate -- generate-schemas .
cargo run --locked -p corpospec-cli -- schema paths --format json > schema-paths.json
python3 scripts/update_examples.py
python3 scripts/release.py
```

Refresh the root [schema-paths.json](schema-paths.json) whenever the published
registry or workspace version changes. Keep this discovery file outside the
schema bundle. Preserve registry order because it breaks ties in
[path matching](README.md#find-a-records-schema). The CLI integration tests
compare the export byte for byte and check lookup against `root_for_path`.
To run them separately, use `cargo test --locked -p corpospec-cli --test cli_test schema_paths`.

The example update refreshes schema URLs and both manifest versions. CI runs
`python3 scripts/update_examples.py --check` without writing files, then checks
registered paths, schema IDs, decision metadata and record references. Review any
field or path migrations separately and rerun the workspace checks.

The generator writes `schemas/*.schema.json`. Review `schemas/context.jsonld`
separately when changing the vocabulary. Each schema ID must point to its exact
versioned file on CorpoSpec.com. Existing published versions are immutable.

## Publishing schemas

A release includes binaries, templates, font notices, the complete example tree,
the schema bundle and checksum, path registry, Cargo.lock, installer and release
manifest. The manifest binds each asset to a SHA-256 digest and one Git commit.
The schema archive retains the version directory and internal SHA256SUMS file.

Before the first release, restrict creation of stable tags to maintainers, enable
[immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)
and set the repository variable `CORPOSPEC_IMMUTABLE_RELEASES=true` to acknowledge
the setting. The workflow token cannot read administrator settings. A manual run
of Check CorpoSpec rehearses the full matrix without publishing.

1. Review the schema and example changes, internal version pins and generated files.
   Use an unpublished version even for a correction. Tag the reviewed commit on
   main with the exact stable workspace version, `vX.Y.Z`.
2. The tag run verifies ancestry, tests the workspace, builds Linux and macOS
   archives on native runners and exercises an extracted installation. Only
   the final job has publication permissions. It attests the files, creates a
   draft, uploads the complete set and publishes it. A failed draft upload
   requires maintainer inspection before retrying. Never replace published assets.
3. Check `gh release verify "$TAG"` and the asset list. The website stages the
   release in its own reviewed pull request. Confirm the served files match
   the published schema archive and path registry. Keep earlier URLs intact.

For local review use `python3 scripts/distribution.py data` after the checks.
Build with `cargo build --locked --workspace --bins --release --target "$TARGET"`,
then run `python3 scripts/distribution.py native --target "$TARGET"`. Assemble
all four platforms in a clean dist directory before running
`python3 scripts/distribution.py finalize`. For an offline install pass the
verified archive directory to `sh install.sh --archive-dir DIR --prefix DIR`.
