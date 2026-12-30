# Contributing to CorpoSpec

Start with a small example that reproduces the problem. Use invented data or
the public companies in `examples/`. Remove local paths, credentials and identifying
details from code, fixtures, logs and screenshots before opening a pull request.

## Development

Use rustup with the checked-in toolchain, Python 3.11 or later, and Typst 0.15.1.
The PDF tests need the Typst packages referenced by the templates. Typst can
download them on first use. For offline use, populate its package cache first.

```sh
CI=true scripts/check.sh
```

The check runs formatting, Clippy, workspace tests, feature tests, TypeScript
exports, both example validations, report coverage and schema verification.
For a focused check use `cargo test --locked -p <crate>`.

## Changing a schema

Edit the Rust models in `crates/corpospec-types/src/`. Register new roots in
`roots/registry.rs`. Add tests for validation, round trips and field coverage.
Choose an unpublished version before changing a published schema. Synchronize
the workspace version and exact internal dependency pins in `Cargo.toml`, then
refresh `Cargo.lock` with Cargo. Regenerate and review the resulting diff.

```sh
cargo run --locked -p corpospec-validate -- generate-schemas .
python3 scripts/release.py
```

The generator writes `schemas/*.schema.json`. Review `schemas/context.jsonld`
separately when changing the vocabulary. Each schema ID must point to its exact
versioned file on CorpoSpec.com. Existing published versions are immutable.

## Publishing schemas

A maintainer approves a new stable `vX.Y.Z` tag on a reviewed commit on
`main`. Tags are independent of downstream product releases. The tag workflow
checks the workspace and uploads a deterministic archive and SHA-256 digest.
It has read-only repository access. It cannot change the site.

1. Wait for the tag checks to pass. Use a clean checkout of that tag and a new
   branch from [the site's main branch](https://github.com/CorpoSpec/corpospec.com)
   in a sibling directory. Set `TAG` to the approved tag.
2. Run `python3 scripts/release.py --tag "$TAG" --site ../corpospec.com`.
   The script checks the remote tag, regenerates schemas, verifies IDs and
   stages only the schemas and context in a new `public/schemas/$TAG/` directory.
   It refuses to overwrite an existing version. Without `--site`, the command
   only verifies and builds the local archive in `dist/`.
3. Compare the archive contents with the tag workflow artifact. Review the
   site diff and open a site pull request for that directory alone. Include the
   source tag and commit, schema count and checksum. The site publishes on merge.
4. Verify the served files against the archive. For corrections, publish a new
   version. Keep earlier files and their URLs intact.
