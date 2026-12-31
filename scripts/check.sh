#!/usr/bin/env bash
# Run from any working directory. CI requires the PDF renderer and public fixtures.
set -euo pipefail
cd "$(dirname "$0")/.."
# Check both tools before compiling. Extraction tests inspect the rendered
# text for missing sections and accidental disclosure of private fields.
typst --version
pdftotext -v
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p corpospec-ontology --example dispatch
cargo run --locked -p corpospec-ontology --example dispatch |
  cargo run --locked -p corpospec-cli -- flow compare - --format json >/dev/null
exports=$(mktemp -d)
trap 'rm -rf "$exports"' EXIT
# Exercise the website layout on an existing test pass. Export only company
# directories, so a test that tries to read plans from the export will fail.
mkdir "$exports/examples"
for manifest in "${CORPOSPEC_EXAMPLES_ROOT:-examples}"/*/manifest.yaml; do
  cp -R "${manifest%/*}" "$exports/examples/"
done
test ! -e "$exports/examples/flows"
CORPOSPEC_EXAMPLES_ROOT="$exports/examples" cargo test --locked --workspace --features schema
cargo test --locked --workspace --features server
# Check the distributable archive as well as local builds. Every offline
# report template is embedded during compilation from its source directory.
(
  cd crates/corpospec-report
  cargo package --locked --allow-dirty --list > "$exports/report-files"
  while IFS= read -r -d '' template; do
    grep -Fxq -- "$template" "$exports/report-files" || {
      echo "Missing report template in crate package: $template" >&2
      exit 1
    }
  done < <(find src -type f \( -name '*.html' -o -name '*.tsv' \) -print0)
)
for crate in corpospec-types corpospec-ontology corpospec-validate; do
  TS_RS_EXPORT_DIR="$exports/$crate" cargo test --locked -p "$crate" --all-features --lib -- export_bindings
  compgen -G "$exports/$crate/*.ts" >/dev/null || { echo "No bindings for $crate" >&2; exit 1; }
done
for manifest in examples/*/manifest.yaml; do
  cargo run --locked -p corpospec-validate -- validate . --corpospec-dir "${manifest%/*}"
done
cargo run --locked -p corpospec-report -- coverage .
cargo build --locked --workspace --bins
python3 scripts/check_companies.py
python3 scripts/test_field_usage.py
python3 scripts/check_field_usage.py --check
python3 scripts/check_local_claims.py
python3 scripts/check_programs.py
python3 scripts/check_creator.py
python3 scripts/check_continuity.py
python3 scripts/check_retention.py
python3 scripts/check_subscriptions.py
python3 scripts/check_confirmations.py
python3 scripts/check_imports.py
python3 scripts/check_population.py
python3 scripts/check_relay.py
python3 scripts/check_measures.py
python3 scripts/test_release.py
python3 scripts/release.py
