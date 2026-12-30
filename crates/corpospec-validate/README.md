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
