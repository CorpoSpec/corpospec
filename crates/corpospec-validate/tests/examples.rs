use corpospec_validate::frontmatter::extract_frontmatter;
use corpospec_validate::schemas::{CORPOSPEC_VERSION, all_schemas, schema_for_path, schema_id_for};
use std::fs;
use std::path::Path;

#[test]
fn public_examples_use_the_current_schema_for_each_path() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    // The CLI validates YAML against JSON Schema, and checks Markdown for
    // completeness. Also validate the structured part of each decision here.
    let decisions = jsonschema::draft202012::new(&all_schemas()["bdr"]).unwrap();
    let mut companies = 0;
    for entry in fs::read_dir(examples).unwrap() {
        let root = entry.unwrap().path();
        if !root.is_dir() || root.ends_with("flows") {
            continue;
        }
        let manifest = root.join("manifest.yaml");
        let text =
            fs::read_to_string(&manifest).unwrap_or_else(|e| panic!("{}: {e}", manifest.display()));
        let data: serde_yaml::Value = serde_yaml::from_str(&text).unwrap();
        for field in ["corpospec_version", "schema_version"] {
            assert_eq!(
                data[field],
                CORPOSPEC_VERSION,
                "{}: {field}",
                manifest.display()
            );
        }
        companies += 1;
        let pattern = format!("{}/**/*", glob::Pattern::escape(&root.to_string_lossy()));
        for path in glob::glob(&pattern).unwrap() {
            let path = path.unwrap();
            let relative = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let decision =
                relative.starts_with("governance/decisions/") && relative.ends_with(".md");
            if !decision && !relative.ends_with(".yaml") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            if decision {
                let metadata = extract_frontmatter(&text)
                    .unwrap_or_else(|| panic!("Missing front matter: {}", path.display()));
                let data: serde_json::Value = serde_yaml::from_str(&metadata).unwrap();
                decisions
                    .validate(&data)
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            }
            let header = text.lines().nth(usize::from(decision)).unwrap_or_default();
            if let Some(slug) = schema_for_path(&relative) {
                let expected = format!("# yaml-language-server: $schema={}", schema_id_for(slug));
                assert_eq!(header, expected, "{}", path.display());
            } else {
                assert!(
                    header.starts_with("# Company-specific record.")
                        && !text.contains("yaml-language-server:"),
                    "{}: use a registered path or explicitly identify a company extension",
                    path.display()
                );
            }
        }
    }
    assert!(companies > 0);
}
