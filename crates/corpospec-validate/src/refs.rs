use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

/// Canonical PathRef shape: lowercase-kebab segments separated by `/`,
/// no leading slash, no traversal segments, no whitespace.
///
/// The regex permits one or more `pillar` / `sub` / `slug` segments.
/// Anchored at both ends to reject mixed-case, accidental quoting, or
/// trailing whitespace introduced by hand-edited YAML.
pub static PATH_REF_SHAPE: LazyLock<Regex> = LazyLock::new(|| {
    // Canonical kebab: every segment is `[a-z0-9][a-z0-9-]*`. Cross-repo
    // refs (`alias:path`) are permitted via the optional leading group.
    // Underscores are rejected — directory layouts and slugs are
    // kebab-only across the standard.
    Regex::new(r"^(?:[a-z0-9][a-z0-9-]*:)?[a-z0-9][a-z0-9-]*(?:/[a-z0-9][a-z0-9-]*)+$")
        .expect("PathRef shape regex compiles at startup")
});

/// Validate that a PathRef string conforms to the canonical shape.
///
/// Returns `Ok(())` if the string is a syntactically valid PathRef,
/// `Err(reason)` with a short human-readable explanation otherwise.
/// Layer 3 uses this BEFORE attempting `ref_resolves` so syntactically
/// malformed references surface as their own diagnostic rather than as
/// silently-failing existence checks.
///
/// Validation rules (any failure → invalid):
/// 1. Non-empty.
/// 2. No leading or trailing whitespace, no embedded whitespace.
/// 3. No leading `/` (PathRefs are always tenant-relative).
/// 4. No traversal segment `..` or hidden segment `.`.
/// 5. At least one `/` separator (single-token refs are likely typos).
/// 6. Matches [`PATH_REF_SHAPE`] regex.
pub fn validate_path_ref_shape(ref_value: &str) -> Result<(), &'static str> {
    if ref_value.is_empty() {
        return Err("empty PathRef");
    }
    if ref_value != ref_value.trim() {
        return Err("PathRef has leading or trailing whitespace");
    }
    if ref_value.starts_with('/') {
        return Err("PathRef must not start with '/'");
    }
    if ref_value.split('/').any(|seg| seg == ".." || seg == ".") {
        return Err("PathRef must not contain '..' or '.' segments");
    }
    if !ref_value.contains('/') {
        return Err("PathRef must contain at least one '/' separator");
    }
    if !PATH_REF_SHAPE.is_match(ref_value) {
        return Err("PathRef must be lowercase-kebab segments (a-z, 0-9, '-') separated by '/'");
    }
    Ok(())
}

/// Check if a path-based reference resolves to an existing file or known ID.
///
/// Does **not** perform shape validation — call [`validate_path_ref_shape`]
/// first if syntactic correctness matters. Shape errors surface as their
/// own diagnostic class so a malformed PathRef does not get reported
/// twice (once as syntactically invalid, once as unresolved).
pub fn ref_resolves(ref_value: &str, root: &Path, known_ids: &HashSet<String>) -> bool {
    known_ids.contains(ref_value) || ref_exists_on_disk(ref_value, root)
}

pub(crate) fn ref_exists_on_disk(ref_value: &str, root: &Path) -> bool {
    root.join(format!("{ref_value}.yaml")).is_file()
        || root.join(format!("{ref_value}.md")).is_file()
        || root.join(ref_value).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn empty_ids() -> HashSet<String> {
        HashSet::new()
    }

    #[test]
    fn resolves_known_id() {
        let dir = TempDir::new().unwrap();
        let mut ids = HashSet::new();
        ids.insert("people/team/member".to_string());
        assert!(ref_resolves("people/team/member", dir.path(), &ids));
    }

    #[test]
    fn resolves_yaml_file() {
        let dir = TempDir::new().unwrap();
        let file_dir = dir.path().join("people").join("team");
        fs::create_dir_all(&file_dir).unwrap();
        fs::write(file_dir.join("member.yaml"), "id: people/team/member").unwrap();
        assert!(ref_resolves("people/team/member", dir.path(), &empty_ids()));
    }

    #[test]
    fn resolves_markdown_file() {
        let dir = TempDir::new().unwrap();
        let file_dir = dir.path().join("governance").join("decisions");
        fs::create_dir_all(&file_dir).unwrap();
        fs::write(file_dir.join("0001-test.md"), "# Test").unwrap();
        assert!(ref_resolves(
            "governance/decisions/0001-test",
            dir.path(),
            &empty_ids()
        ));
    }

    #[test]
    fn resolves_directory() {
        let dir = TempDir::new().unwrap();
        let sub = dir.path().join("governance").join("board");
        fs::create_dir_all(&sub).unwrap();
        assert!(ref_resolves("governance/board", dir.path(), &empty_ids()));
    }

    #[test]
    fn returns_false_for_nonexistent_ref() {
        let dir = TempDir::new().unwrap();
        assert!(!ref_resolves("nonexistent/path", dir.path(), &empty_ids()));
    }

    #[test]
    fn known_id_takes_priority_over_missing_file() {
        let dir = TempDir::new().unwrap();
        let mut ids = HashSet::new();
        ids.insert("virtual/id".to_string());
        // No file exists, but ID is known.
        assert!(ref_resolves("virtual/id", dir.path(), &ids));
    }

    #[test]
    fn empty_ref_resolves_to_root_directory() {
        // An empty string joined to root = root itself, which is a directory.
        // This is degenerate input; the caller is responsible for filtering.
        let dir = TempDir::new().unwrap();
        assert!(ref_resolves("", dir.path(), &empty_ids()));
    }

    // PathRef shape validation tests

    #[test]
    fn shape_accepts_canonical_ref() {
        assert!(validate_path_ref_shape("people/team/member").is_ok());
        assert!(validate_path_ref_shape("entity/company").is_ok());
        assert!(validate_path_ref_shape("governance/decisions/0001-sample").is_ok());
        assert!(validate_path_ref_shape("entity/equity/cap-tables/2026-05-snapshot").is_ok());
    }

    #[test]
    fn shape_rejects_underscore_segments() {
        // PathRef segments are kebab-only. Snake_case segments must be
        // rejected so legacy directory layouts cannot creep back in.
        assert!(validate_path_ref_shape("financials/cap_tables/2026-05-snapshot").is_err());
        assert!(validate_path_ref_shape("vendors/risk_assessments/provider-a-2026").is_err());
        assert!(validate_path_ref_shape("operations/api_endpoints/list-items").is_err());
    }

    #[test]
    fn shape_accepts_cross_repo_ref() {
        assert!(validate_path_ref_shape("other:entity/company").is_ok());
        assert!(validate_path_ref_shape("sample:people/team/editor").is_ok());
    }

    #[test]
    fn shape_rejects_empty_ref() {
        assert!(validate_path_ref_shape("").is_err());
    }

    #[test]
    fn shape_rejects_leading_slash() {
        assert!(validate_path_ref_shape("/people/team/member").is_err());
    }

    #[test]
    fn shape_rejects_traversal() {
        assert!(validate_path_ref_shape("../etc/passwd").is_err());
        assert!(validate_path_ref_shape("people/../team").is_err());
        assert!(validate_path_ref_shape("people/./team").is_err());
    }

    #[test]
    fn shape_rejects_single_segment() {
        // Without a `/` it's likely a typo or an enum value misclassified
        // as a PathRef.
        assert!(validate_path_ref_shape("member").is_err());
    }

    #[test]
    fn shape_rejects_uppercase() {
        assert!(validate_path_ref_shape("people/team/Member").is_err());
        assert!(validate_path_ref_shape("People/team/member").is_err());
    }

    #[test]
    fn shape_rejects_whitespace() {
        assert!(validate_path_ref_shape("people/team/member ").is_err());
        assert!(validate_path_ref_shape(" people/team/member").is_err());
        assert!(validate_path_ref_shape("people / team/member").is_err());
    }

    #[test]
    fn shape_rejects_trailing_slash() {
        // Trailing slash makes the final segment empty.
        assert!(validate_path_ref_shape("people/team/").is_err());
    }
}
