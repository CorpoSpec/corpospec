# corpospec-validate

The validator checks [CorpoSpec](https://corpospec.com) repositories in seven layers.

| Layer | Check | Scope |
|---|---|---|
| 1 | YAML syntax | Read and parse `*.yaml` files outside the top-level `schemas/` directory. |
| 2 | JSON Schema | Validate mapped files against their registered Draft 2020-12 schemas. |
| 3 | Cross-references | Check unique IDs, PathRef syntax and local targets. Skip remote resolution and opaque artefacts. |
| 4 | Domain consistency | Check cross-pillar rules, including financial integrity and vendor risk assessments. |
| 5 | BDR completeness | Check the frontmatter and structure of Markdown Business Decision Records. |
| 6 | Scalar style | Flag literal YAML blocks in prose fields that require folded scalars. |
| 7 | Company completeness | Suggest missing pillars, files and fields. |

Validation can confirm that a feature has an allowed status. The product team
still needs to verify when customers can use it. In the
[sales example](https://corpospec.com/#sales), a launch campaign is planned
while the feature is still in progress. [Why Company as Code?](https://corpospec.com/why/#evidence)
explains how teams review the evidence and share the decision with their agents.

## CLI

```bash
corpospec-validate validate .
corpospec-validate validate . --layer 2
corpospec-validate validate . --insights suggestions
corpospec-validate generate-schemas .
```

Pass a repository root containing `.corpospec/`. Use `--corpospec-dir` to select another directory.
Layers 2, 3, 4 and 7 need parsed YAML. Selecting one of these layers also reports syntax errors.
Layers 5 and 6 read the original files independently.

A successful run exits with 0. Validation errors produce 1.
Invalid options and setup failures produce 2. Layer 7 suggestions never fail validation.

## Read older MCP inventories

A company could keep a local `kind: mcp_server` descriptor under
`mcp/servers/` before server registrations were published. The validator
warns and keeps that descriptor local when the root `manifest.yaml` is
valid and both `corpospec_version` and `schema_version` name the same
supported release. The releases with the earlier tool contract are
`0.16.0`, `0.17.0`, `0.17.1`, `0.18.1`, `0.18.2` and `0.19.0`.

The local ID must still be unique. Use `corpospec tree` or
`corpospec report fields --sources` for local inspection. A local
descriptor contributes no typed links, coverage or operating evidence.
An older tool can use an opaque server pointer in a checkout with no
registered servers. Validation reads the inventory offline.

To migrate in place, remove the old `kind`, supply `entity` and `owner`,
and check the transport, authentication, audit settings and reciprocal
tool links against the `mcp-server` schema. Put per-scope rate limits in
`rate_limits.scopes_rpm` and the error reporting variable name in
`observability.error_reporting_env`. Including any of these registration
fields, a schema declaration or a version pin on the descriptor selects
strict validation even on an earlier manifest. Review local extensions
before updating the manifest to 0.20. A descriptor that should remain
company-local belongs outside the registered collection after the upgrade.

## Library

```rust
use std::path::Path;
use corpospec_validate::{InsightFilter, ValidationResult, ValidatorRunner};

fn check(root: &Path) -> ValidationResult<bool> {
    let report = ValidatorRunner::new()
        .with_insights(InsightFilter::Suggestions)
        .run(root)?;
    for layer in &report.layers {
        for error in &layer.errors {
            eprintln!("{error}");
        }
    }
    Ok(report.passed)
}
```

## License

Apache-2.0. See [LICENSE](../../LICENSE) at the workspace root.
