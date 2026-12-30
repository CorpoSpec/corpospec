//! Layer 5: BDR (Business Decision Record) completeness.
//!
//! Walks every `*.md` file under `governance/decisions/`, extracts the
//! YAML frontmatter, and checks:
//! - required frontmatter fields (`id`, `status`, `date`, `decision_makers`, `pillars`, `risk_level`)
//! - renderable title (frontmatter `title:` or body `# H1`)
//! - required section headers (Problem Statement / Alternatives / Decision)
//!   accepting both ADR-style and memo-style headings.

use crate::collect::data_glob;
use serde_json::Value;
use std::fs;
use std::path::Path;

use crate::frontmatter::extract_frontmatter;

/// Layer 5: BDR (Business Decision Record) completeness.
///
/// Returns (error_messages, warning_messages).
pub fn layer5_bdr_completeness(root: &Path) -> (Vec<String>, Vec<String>) {
    let decisions_dir = root.join("governance").join("decisions");
    if !decisions_dir.is_dir() {
        return (vec![], vec![]);
    }

    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    let entries = match data_glob(&decisions_dir, "*.md") {
        Ok(entries) => entries,
        Err(e) => {
            return (
                vec![format!("Layer 5: Cannot list decisions: {e}")],
                warnings,
            );
        }
    };
    for entry in entries {
        let path = match entry {
            Ok(p) => p,
            Err(e) => {
                errors.push(format!("Layer 5: Cannot list decisions: {e}"));
                continue;
            }
        };

        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                errors.push(format!("Layer 5: Cannot read {}: {}", path.display(), e));
                continue;
            }
        };

        let Some(fm_str) = extract_frontmatter(&content) else {
            errors.push(format!(
                "Layer 5: {} has no YAML frontmatter.",
                path.display()
            ));
            continue;
        };
        let fm: Value = match serde_yaml::from_str(&fm_str) {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!(
                    "Layer 5: {} frontmatter parse error: {}",
                    path.display(),
                    e
                ));
                continue;
            }
        };

        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();

        let required = [
            "id",
            "status",
            "date",
            "decision_makers",
            "pillars",
            "risk_level",
        ];
        for field in &required {
            if fm.get(*field).is_none() {
                errors.push(format!(
                    "Layer 5: {} is missing required frontmatter field '{}'.",
                    relative, field
                ));
            }
        }

        // A renderable title must come from either the frontmatter `title:`
        // field or the first H1 heading in the body. Without either, UIs
        // surface path-derived fallbacks or parse artifacts.
        let has_frontmatter_title = fm
            .get("title")
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let body = body_after_frontmatter(&content);
        let has_body_h1 = body.lines().any(|l| {
            l.strip_prefix("# ")
                .map(|t| !t.trim().is_empty())
                .unwrap_or(false)
        });
        if !has_frontmatter_title && !has_body_h1 {
            warnings.push(format!(
                "Layer 5: {} has neither a frontmatter 'title:' field nor an H1 heading in the body; UIs will fall back to a path-derived label.",
                relative
            ));
        }

        // Each required concept accepts multiple equivalent section headers.
        // Memos use numbered sections ("## 1. Problem Statement"), ADRs use
        // plain headers ("## Context and Problem Statement"). Both are valid.
        let required_concepts: [(&str, &[&str]); 3] = [
            (
                "Problem Statement",
                &[
                    "## Context and Problem Statement",
                    "## Problem Statement",
                    "## 1. Problem Statement",
                ],
            ),
            (
                "Options / Alternatives",
                &[
                    "## Considered Options",
                    "## Alternatives Evaluated",
                    "## Options Considered",
                    "## 3. Alternatives Evaluated",
                    "## 2. Alternatives Evaluated",
                ],
            ),
            (
                "Decision",
                &[
                    "## Decision Outcome",
                    "## Decision",
                    "## 4. Decision",
                    "## 3. Decision",
                    "## 2. Decision",
                ],
            ),
        ];
        for (concept, variants) in &required_concepts {
            let found = variants.iter().any(|v| content.contains(v));
            if !found {
                errors.push(format!(
                    "Layer 5: {} is missing required section for '{}'.",
                    relative, concept
                ));
            }
        }
    }

    (errors, warnings)
}

/// Return the markdown body after the YAML frontmatter block, or the full
/// content if no frontmatter is present. Mirrors the runtime logic in the
/// server so validator warnings stay consistent with what UIs would surface.
fn body_after_frontmatter(content: &str) -> &str {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return content;
    }
    let after_first = &trimmed[3..];
    match after_first.find("---") {
        Some(end) => &after_first[end + 3..],
        None => content,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn create_valid_bdr(dir: &TempDir) -> PathBuf {
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        let content = r#"---
id: BDR-0001
status: accepted
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
risk_level: low
---

# Entity Jurisdiction

## Context and Problem Statement

We need to decide where to incorporate.

## Considered Options

1. Germany
2. Delaware

## Decision Outcome

Chose Germany.
"#;
        let path = decisions_dir.join("0001-sample.md");
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn layer5_passes_complete_bdr() {
        let dir = TempDir::new().unwrap();
        create_valid_bdr(&dir);
        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(errors.is_empty());
    }

    #[test]
    fn layer5_fails_missing_frontmatter_field() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        // Missing "risk_level" field.
        let content = r#"---
id: BDR-0001
status: accepted
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
---

## Context and Problem Statement

Test.

## Considered Options

1. A

## Decision Outcome

Chose A.
"#;
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer5_fails_missing_section() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        // Missing "## Decision Outcome" section.
        let content = r#"---
id: BDR-0001
status: accepted
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
risk_level: low
---

## Context and Problem Statement

Test.

## Considered Options

1. A
"#;
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer5_fails_no_frontmatter() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        let content = "# No frontmatter\n\nJust text.";
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer5_fails_invalid_frontmatter_yaml() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        let content = "---\nid: [broken yaml {{\n---\n# Body";
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer5_returns_zero_when_no_decisions_dir() {
        let dir = TempDir::new().unwrap();
        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(errors.is_empty());
    }

    #[test]
    fn layer5_warns_when_bdr_has_no_title_or_h1() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        // Valid BDR structure but neither `title:` frontmatter nor body `# H1`.
        let content = r#"---
id: BDR-0001
status: accepted
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
risk_level: low
---

## Context and Problem Statement

Test.

## Considered Options

1. A

## Decision Outcome

Chose A.
"#;
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, warnings) = layer5_bdr_completeness(dir.path());
        assert!(errors.is_empty());
        assert!(
            warnings.iter().any(|w| w.contains("title")),
            "expected a title warning, got {warnings:?}"
        );
    }

    #[test]
    fn layer5_accepts_frontmatter_title_without_h1() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        let content = r#"---
id: BDR-0001
title: "Entity Jurisdiction"
status: accepted
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
risk_level: low
---

## Context and Problem Statement

Test.

## Considered Options

1. A

## Decision Outcome

Chose A.
"#;
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, warnings) = layer5_bdr_completeness(dir.path());
        assert!(errors.is_empty());
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    }

    #[test]
    fn layer5_handles_multiple_bdrs() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        let template = |id: &str| {
            format!(
                r#"---
id: {}
status: accepted
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
risk_level: low
---

## Context and Problem Statement

Test.

## Considered Options

1. A

## Decision Outcome

Chose A.
"#,
                id
            )
        };

        fs::write(decisions_dir.join("0001-first.md"), template("BDR-0001")).unwrap();
        fs::write(decisions_dir.join("0002-second.md"), template("BDR-0002")).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert!(errors.is_empty());
    }

    #[test]
    fn layer5_fails_multiple_missing_fields() {
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        // Missing id, status, risk_level (3 missing fields).
        let content = r#"---
date: 2026-01-15
decision_makers:
  - people/team/member
pillars:
  - entity
---

## Context and Problem Statement

Test.

## Considered Options

1. A

## Decision Outcome

Chose A.
"#;
        fs::write(decisions_dir.join("0001-test.md"), content).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert_eq!(errors.len(), 3);
    }

    // ---- Coverage gap tests ----

    #[test]
    fn layer5_reports_unreadable_bdr_file() {
        // fs::read_to_string fails on permission-denied file.
        let dir = TempDir::new().unwrap();
        let decisions_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&decisions_dir).unwrap();

        let file_path = decisions_dir.join("0001-unreadable.md");
        fs::write(&file_path, "content").unwrap();

        // Remove read permission.
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o000);
        fs::set_permissions(&file_path, perms).unwrap();

        let (errors, _) = layer5_bdr_completeness(dir.path());
        assert_eq!(errors.len(), 1);

        // Restore permissions so TempDir cleanup succeeds.
        let restore = std::fs::Permissions::from_mode(0o644);
        fs::set_permissions(&file_path, restore).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn layer5_reports_unreadable_directory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let decisions = dir.path().join("governance/decisions");
        fs::create_dir_all(&decisions).unwrap();
        let original = fs::metadata(&decisions).unwrap().permissions();
        fs::set_permissions(&decisions, fs::Permissions::from_mode(0o000)).unwrap();

        // Some CI containers can read directories regardless of permission bits.
        let unreadable = fs::read_dir(&decisions).is_err();
        let (errors, _) = layer5_bdr_completeness(dir.path());
        fs::set_permissions(&decisions, original).unwrap();
        if unreadable {
            assert_eq!(errors.len(), 1);
            assert!(errors[0].contains("Cannot list decisions"));
        }
    }
}
