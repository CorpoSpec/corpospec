# corpospec-types

Canonical Rust data types for the [CorpoSpec](https://corpospec.com) Company as Code standard.

This crate is the foundation of the CorpoSpec workspace. It declares every
root document type that a `.corpospec/` repository can contain, from
`Manifest` and `Entity` through `Round`, `Vendor`, `GdprDpia`,
`EmissionsInventory` to the creator-economy and operations pillars.

## Published schemas

Each release has its own schema URLs. Published versions are immutable.
Use the matching version of `corpospec-validate` to regenerate the schema files.

## Features

- `default` provides the data types.
- `schema` derives `schemars::JsonSchema` on every root. Enabled by
  `corpospec-validate` and `corpospec-report`.
- `roundtrip` provides typed YAML checks through `roundtrip::inspect`.
  The [unified CLI](../corpospec-cli/README.md#check-typed-yaml-documents)
  enables this feature for `validate --roundtrip`.
- `server` adds types for server integrations.
- `ts` enables TypeScript binding generation through the ts-rs tests.

## Add a new root document

Register each model once in [the registry](src/roots/registry.rs).
The entry lists the slug, Rust model, pillar, status, tracking issue, paths and summary.

```rust
("person", people::Person, People, Stable, None,
    &[RootPath::Collection("people/team/")],
    "Team member profile referenced by employment contracts, OKRs and contracts."),
```

`Singleton` matches one document. `Collection` matches a directory.
`Prefix` matches every path starting with its literal text.
The longest match wins. Experimental and pending entries require a tracking issue.

The validator, report coverage and typed roundtrip tests read the same declaration.
The tests use the public companies under `examples/` in this workspace.

```bash
cargo test --locked -p corpospec-types --test roundtrip
```

Set `CORPOSPEC_EXAMPLES_DIR` to an alternate directory containing all the public example companies.
For a downstream repository, `CORPOSPEC_DIR` selects the company data directory
for the individual model tests and an additional full-tree check. This check
expects more than 100 registered documents. If the repository includes extensions,
set `CORPOSPEC_UNCLAIMED_FILE` to a text file listing each unregistered path relative
to the data directory, one per line. The test rejects missing or unexpected entries.

## License

Apache-2.0. See [LICENSE](../../LICENSE) at the workspace root.
