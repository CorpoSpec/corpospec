//! Layer 5: BDR (Business Decision Record) completeness.
//!
//! Walks every `*.md` file under `governance/decisions/`, extracts the
//! YAML frontmatter, and checks:
//! - required frontmatter fields (`id`, `status`, `date`, `decision_makers`, `pillars`, `risk_level`)
//! - renderable title (frontmatter `title:` or body `# H1`)
//! - required section headers (Problem Statement / Alternatives / Decision)
//!   accepting both ADR-style and memo-style headings
//! - decision identities, local links and supersession history.

use crate::yaml::Budget;
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

mod links;

/// Layer 5: BDR (Business Decision Record) completeness.
///
/// This standalone check reads only Markdown decisions. Full validation
/// also checks names against the YAML records already decoded by Layer 1.
///
/// Returns (error_messages, warning_messages).
pub fn layer5_bdr_completeness(root: &Path) -> (Vec<String>, Vec<String>) {
    layer5_with_records(root, &[])
}

// Traverse the same nested collection as the record index without
// following links out of the selected company or recursing on the stack.
fn decision_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut base = root.to_owned();
    for segment in ["governance", "decisions"] {
        base.push(segment);
        match base.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Ok(meta) if !meta.is_dir() => {
                return Err(std::io::Error::other(
                    "expected a local decisions directory",
                ));
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    let mut dirs = vec![base];
    let mut files = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(std::io::Error::other(
                    "use local decision files without symbolic links",
                ));
            }
            if kind.is_dir() {
                dirs.push(entry.path());
            } else if entry.path().extension().is_some_and(|s| s == "md") {
                if !kind.is_file() {
                    return Err(std::io::Error::other("expected a regular Markdown file"));
                }
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn layer5_with_records(
    root: &Path,
    yaml: &[(PathBuf, Value)],
) -> (Vec<String>, Vec<String>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let paths = match decision_files(root) {
        Ok(paths) => paths,
        Err(e) => {
            return (
                vec![format!("Layer 5: Cannot list decisions: {e}")],
                warnings,
            );
        }
    };
    let mut decisions = Vec::new();
    let mut budget = Budget::with_limit(128 * 1024 * 1024);
    for path in paths {
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let mut content = String::new();
        const LIMIT: u64 = 4 * 1024 * 1024;
        match fs::File::open(&path).and_then(|f| f.take(LIMIT + 1).read_to_string(&mut content)) {
            Ok(len) if len as u64 <= LIMIT => {}
            Ok(_) => {
                errors.push(format!(
                    "Layer 5: {relative} exceeds the 4 MiB decision record limit."
                ));
                continue;
            }
            Err(e) => {
                errors.push(format!("Layer 5: Cannot read {relative}: {e}"));
                continue;
            }
        }

        let Some((source, body)) = split_frontmatter(&content) else {
            errors.push(format!("Layer 5: {relative} has no YAML frontmatter."));
            continue;
        };
        let fm = match budget.parse(source.as_bytes()) {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!("Layer 5: {relative} frontmatter parse error: {e}"));
                continue;
            }
        };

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
            let found = body
                .lines()
                .any(|line| variants.iter().any(|v| line.starts_with(v)));
            if !found {
                errors.push(format!(
                    "Layer 5: {} is missing required section for '{}'.",
                    relative, concept
                ));
            }
        }
        decisions.push((relative, fm));
    }

    links::validate(&decisions, root, yaml, &mut errors, &mut warnings);
    (errors, warnings)
}

/// A delimiter occupies its own line. Inline punctuation in a quoted
/// title or an indented block scalar does not end the YAML document.
fn split_frontmatter(content: &str) -> Option<(&str, &str)> {
    let source = content.trim_start();
    let mut lines = source.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut pos = first.len();
    for line in lines {
        if line.trim_end() == "---" {
            return Some((&source[first.len()..pos], &source[pos + line.len()..]));
        }
        pos += line.len();
    }
    None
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

    fn write_decision(root: &Path, file: &str, id: &str, day: &str, links: &str) {
        let path = root.join("governance/decisions").join(format!("{file}.md"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let content = format!(
            r#"---
id: "{id}"
title: "A title --- with punctuation"
status: accepted
date: "{day}"
decision_makers: [Operations director, Legal / finance]
pillars: [governance]
risk_level: low
{links}
---

## Problem Statement
Context
## Considered Options
Alternatives
## Decision
Outcome
"#
        );
        fs::write(path, content).unwrap();
    }

    #[test]
    fn accepts_legacy_ids_reciprocal_related_links_and_external_decisions() {
        let dir = TempDir::new().unwrap();
        write_decision(
            dir.path(),
            "archive/old",
            "BDR-0001",
            "2024-02-29",
            "related: [governance/decisions/current]",
        );
        write_decision(
            dir.path(),
            "current",
            "governance/decisions/new",
            "2026-01-03",
            "related: [BDR-0001, partner:governance/decisions/other]\nsupersedes: [governance/decisions/archive/old, partner:governance/decisions/previous]",
        );
        let (errors, warnings) = layer5_bdr_completeness(dir.path());
        assert!(errors.is_empty(), "{errors:?}");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn duplicate_decision_ids_and_id_path_shadows_fail_even_without_links() {
        for id in ["BDR-0001", "governance/decisions/original"] {
            let dir = TempDir::new().unwrap();
            write_decision(dir.path(), "original", "BDR-0001", "2025-01-01", "");
            write_decision(dir.path(), "other", id, "2025-02-01", "");
            let (errors, _) = layer5_bdr_completeness(dir.path());
            assert!(
                errors
                    .iter()
                    .any(|e| e.contains("original.md") && e.contains("other.md")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn full_validation_checks_yaml_and_markdown_names_together() {
        let dir = TempDir::new().unwrap();
        let data = dir.path().join(".corpospec");
        write_decision(
            &data,
            "memo",
            "governance/decisions/alias",
            "2025-01-01",
            "",
        );
        fs::create_dir_all(data.join("notes")).unwrap();
        fs::write(
            data.join("notes/local.yaml"),
            "id: governance/decisions/memo",
        )
        .unwrap();
        fs::write(
            data.join("governance/decisions/alias.yaml"),
            "id: notes/other",
        )
        .unwrap();
        let report = crate::runner::run_structured(dir.path(), None).unwrap();
        let bdr = report.layers.iter().find(|r| r.layer == 5).unwrap();
        for file in ["notes/local.yaml", "governance/decisions/alias.yaml"] {
            assert!(
                bdr.errors
                    .iter()
                    .any(|e| e.contains(file) && e.contains("memo.md")),
                "{:?}",
                bdr.errors
            );
        }
    }

    #[test]
    fn aliases_cannot_hide_missing_duplicate_or_self_links() {
        let dir = TempDir::new().unwrap();
        write_decision(dir.path(), "old", "BDR-1", "2025-01-01", "");
        for field in ["related", "supersedes"] {
            for (list, reason) in [
                ("[governance/decisions/missing]", "unresolved"),
                ("[BDR-404]", "unresolved"),
                ("[BDR-1, governance/decisions/old]", "duplicate"),
                ("[BDR-2]", "itself"),
                ("[governance/decisions/new]", "itself"),
            ] {
                write_decision(
                    dir.path(),
                    "new",
                    "BDR-2",
                    "2025-01-02",
                    &format!("{field}: {list}"),
                );
                let (errors, warnings) = layer5_bdr_completeness(dir.path());
                if field == "related" && reason == "unresolved" {
                    assert!(errors.is_empty(), "{errors:?}");
                    assert!(
                        warnings
                            .iter()
                            .any(|e| e.contains(field) && e.contains(reason))
                    );
                } else {
                    assert!(
                        errors
                            .iter()
                            .any(|e| e.contains(field) && e.contains(reason)),
                        "{field} {list}: {errors:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn supersession_rejects_later_predecessors_and_same_day_cycles() {
        let dir = TempDir::new().unwrap();
        let day = "2026-04-02";
        write_decision(
            dir.path(),
            "a",
            "BDR-A",
            day,
            "supersedes: [governance/decisions/b]",
        );
        write_decision(dir.path(), "b", "BDR-B", day, "supersedes: [BDR-C]");
        write_decision(dir.path(), "c", "BDR-C", day, "");
        assert!(layer5_bdr_completeness(dir.path()).0.is_empty());
        write_decision(dir.path(), "c", "BDR-C", day, "supersedes: [BDR-A]");
        assert!(
            layer5_bdr_completeness(dir.path())
                .0
                .iter()
                .any(|e| e.contains("cycle"))
        );
        write_decision(dir.path(), "c", "BDR-C", "2026-04-03", "");
        let errors = layer5_bdr_completeness(dir.path()).0;
        assert!(
            errors
                .iter()
                .any(|e| e.contains("b.md") && e.contains("c.md") && e.contains("later")),
            "{errors:?}"
        );
    }

    #[test]
    fn malformed_identity_date_and_relations_are_diagnosed_without_echoing_prose() {
        let dir = TempDir::new().unwrap();
        for (id, day, extra, field) in [
            ("", "2026-01-01", "", "id"),
            ("governance/../other", "2026-01-01", "", "id"),
            ("BDR-1", "2026-02-29", "", "date"),
            ("BDR-1", "2026-01-01", "related: null", "related"),
            ("BDR-1", "2026-01-01", "related: [' ']", "related"),
            ("BDR-1", "2026-01-01", "supersedes: [42]", "supersedes"),
            (
                "BDR-1",
                "2026-01-01",
                "related: [other:governance/../bad]",
                "related",
            ),
            (
                "BDR-1",
                "2026-01-01",
                "supersedes: private-label",
                "supersedes",
            ),
            (
                "BDR-1",
                "2026-01-01",
                "related: []\nrelated: [private-label]",
                "frontmatter",
            ),
        ] {
            write_decision(dir.path(), "bad", id, day, extra);
            let errors = layer5_bdr_completeness(dir.path()).0;
            assert!(
                errors.iter().any(|e| e.contains(field)),
                "{field} {extra}: {errors:?}"
            );
            assert!(!errors.join(" ").contains("private-label"));
        }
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
