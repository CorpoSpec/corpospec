/// Extract YAML frontmatter from a Markdown file (content between first pair of ---).
pub fn extract_frontmatter(content: &str) -> Option<String> {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return None;
    }

    let after_first = &trimmed[3..];
    let end = after_first.find("---")?;
    Some(after_first[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_valid_frontmatter() {
        let content = "---\ntitle: Test\ndate: 2026-01-01\n---\n# Body\nSome text.";
        let result = extract_frontmatter(content).unwrap();
        assert_eq!(result, "\ntitle: Test\ndate: 2026-01-01\n");
    }

    #[test]
    fn returns_none_when_no_opening_delimiter() {
        let content = "title: Test\ndate: 2026-01-01\n---\n# Body";
        assert!(extract_frontmatter(content).is_none());
    }

    #[test]
    fn returns_none_when_no_closing_delimiter() {
        let content = "---\ntitle: Test\ndate: 2026-01-01\n# Body";
        assert!(extract_frontmatter(content).is_none());
    }

    #[test]
    fn handles_empty_frontmatter() {
        let content = "------\n# Body";
        let result = extract_frontmatter(content).unwrap();
        assert_eq!(result, "");
    }

    #[test]
    fn handles_leading_whitespace() {
        let content = "  \n---\ntitle: Test\n---\n# Body";
        let result = extract_frontmatter(content).unwrap();
        assert_eq!(result, "\ntitle: Test\n");
    }

    #[test]
    fn returns_none_for_empty_string() {
        assert!(extract_frontmatter("").is_none());
    }

    #[test]
    fn returns_none_for_whitespace_only() {
        assert!(extract_frontmatter("   \n  ").is_none());
    }

    #[test]
    fn handles_frontmatter_with_nested_yaml_structures() {
        let content = "---\nlist:\n  - a\n  - b\nmap:\n  key: value\n---\n# Body";
        let result = extract_frontmatter(content).unwrap();
        assert!(result.contains("list:"));
        assert!(result.contains("  key: value"));
    }

    #[test]
    fn stops_at_first_closing_delimiter() {
        let content = "---\nfirst: block\n---\nsome text\n---\nsecond: block\n---";
        let result = extract_frontmatter(content).unwrap();
        assert_eq!(result, "\nfirst: block\n");
    }

    #[test]
    fn handles_delimiter_immediately_after_opening() {
        // "------" = "---" + "---", empty frontmatter
        let content = "---\n---\n# Body";
        let result = extract_frontmatter(content).unwrap();
        assert_eq!(result, "\n");
    }
}
