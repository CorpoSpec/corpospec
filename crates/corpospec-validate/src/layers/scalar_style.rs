//! Layer 6: Scalar style.
//!
//! Flags YAML literal block scalars (`|`) on prose fields that should
//! use folded scalars (`>`). Literal scalars preserve embedded
//! newlines, which causes unwanted line breaks when the value is
//! rendered in reports or PDFs. Folded scalars collapse newlines
//! into spaces, producing continuous prose.
//!
//! Operates on raw YAML text because the `|` vs `>` distinction is
//! lost after parsing into `serde_json::Value`.

use regex::Regex;
use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

/// Fields that represent prose paragraphs and should use `>` (folded scalar)
/// instead of `|` (literal scalar) in YAML.
const FOLDED_SCALAR_FIELDS: &[&str] = &[
    "awareness_to_conversion",
    "budget_note",
    "compliance_note",
    "decision_process",
    "description",
    "emotional",
    "flag",
    "icp_alignment",
    "inheritance_note",
    "integration_opportunity",
    "layoff_context",
    "market_sizing_note",
    "not_the_pain",
    "notes",
    "nrr_classification",
    "objective",
    "pricing_note",
    "pricing_rationale",
    "qualifying_criterion",
    "rationale",
    "reason",
    "scaling_note",
    "secondary_description",
    "separation",
    "sub_segment_note",
    "team_notes",
    "tertiary_description",
    "value",
    "willingness_to_pay",
];

/// Pre-compiled regex: captures `  field_name: |` at any indentation.
/// Group 1 = leading whitespace, group 2 = field name.
static LITERAL_SCALAR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*)([a-z][a-z0-9_]*):\s*\|$").expect("literal scalar regex is valid")
});

/// Layer 6: Detect YAML literal block scalars (`|`) on prose fields that should
/// use folded scalars (`>`).
///
/// Returns (error_messages, warning_messages).
pub fn layer6_scalar_style(files: &[PathBuf]) -> (Vec<String>, Vec<String>) {
    let mut warnings: Vec<String> = Vec::new();

    for file in files {
        let content = match fs::read_to_string(file) {
            Ok(c) => c,
            Err(_) => continue, // Layer 1 already reported read errors.
        };

        let relative = file.to_string_lossy().to_string();

        for (line_no, line) in content.lines().enumerate() {
            if let Some(caps) = LITERAL_SCALAR_RE.captures(line) {
                // Group 2 is always present when the regex matches; pattern
                // has two mandatory capture groups.
                let field_name = caps
                    .get(2)
                    .expect("regex pattern always captures group 2")
                    .as_str();
                if FOLDED_SCALAR_FIELDS.contains(&field_name)
                    || field_name.starts_with("relevance_to_")
                {
                    warnings.push(format!(
                        "Layer 6: {}:{} field '{}' uses literal scalar `|` — use folded scalar `>` for prose fields.",
                        relative,
                        line_no + 1,
                        field_name
                    ));
                }
            }
        }
    }

    (vec![], warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn relevance_prose_is_checked_for_any_company() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("company.yaml");
        fs::write(&file, "relevance_to_supplier: |\n  A paragraph.\n").unwrap();
        let (errors, warnings) = layer6_scalar_style(&[file]);
        assert!(errors.is_empty());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("relevance_to_supplier"));
    }

    #[test]
    fn layer6_passes_with_folded_scalars() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("good.yaml");
        fs::write(
            &file,
            "id: test\ndescription: >\n  This is a folded scalar.\n",
        )
        .unwrap();

        let (errors, warnings) = layer6_scalar_style(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer6_warns_on_literal_scalar_prose_field() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("bad.yaml");
        fs::write(
            &file,
            "id: test\ndescription: |\n  This preserves newlines.\n",
        )
        .unwrap();

        let (errors, warnings) = layer6_scalar_style(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn layer6_ignores_non_prose_fields() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("ok.yaml");
        fs::write(&file, "id: test\ncriteria: |\n  - item one\n  - item two\n").unwrap();

        let (errors, warnings) = layer6_scalar_style(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layer6_detects_nested_literal_scalars() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("nested.yaml");
        fs::write(
            &file,
            "id: test\npain_point:\n  description: |\n    Nested literal scalar.\n",
        )
        .unwrap();

        let (errors, warnings) = layer6_scalar_style(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn layer6_counts_multiple_violations() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("multi.yaml");
        fs::write(
            &file,
            "id: test\ndescription: |\n  First.\nobjective: |\n  Second.\nrationale: |\n  Third.\n",
        )
        .unwrap();

        let (errors, warnings) = layer6_scalar_style(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert_eq!(warnings.len(), 3);
    }
}
