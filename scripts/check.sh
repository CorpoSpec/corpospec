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
companies="${CORPOSPEC_EXAMPLES_ROOT:-examples}"
for manifest in "$companies"/*/manifest.yaml; do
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
# Keep the published field-usage table tied to this workspace. With a
# separate export, independently count its fields against the same CLI too.
python3 scripts/test_field_usage.py
python3 scripts/check_field_usage.py --check
if [[ -n ${CORPOSPEC_EXAMPLES_ROOT:-} ]]; then
  python3 scripts/check_field_usage.py --examples-root "$companies"
fi
for suite in companies local_claims programs creator continuity retention subscriptions confirmations imports population relay measures; do
  python3 "scripts/check_$suite.py" --examples-root "$companies"
done
python3 scripts/test_release.py
python3 scripts/release.py
python3 scripts/test_distribution.py
