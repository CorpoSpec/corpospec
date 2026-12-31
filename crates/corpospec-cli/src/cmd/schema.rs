use std::path::Path;

use anyhow::{Result, bail};
use serde::Serialize;

use corpospec_types::{RootPath, published_roots};
use corpospec_validate::{runner, schemas::CORPOSPEC_VERSION};

use crate::output::{self, OutputFormat};

#[derive(Debug, Serialize)]
struct SchemaList {
    schemas: Vec<&'static str>,
}

#[derive(Serialize)]
struct SchemaPaths {
    format_version: u8,
    version: String,
    rules: Vec<PathRule>,
}

#[derive(Serialize)]
struct PathRule {
    slug: &'static str,
    kind: &'static str,
    path: &'static str,
}

pub fn run_paths(format: OutputFormat) -> Result<()> {
    // Keep every path and preserve registry order for equal-length matches.
    let rules = published_roots()
        .flat_map(|root| {
            root.paths.iter().map(move |path| PathRule {
                slug: root.slug,
                kind: match path {
                    RootPath::Singleton(_) => "singleton",
                    RootPath::Collection(_) => "collection",
                    RootPath::Prefix(_) => "prefix",
                },
                path: path.prefix(),
            })
        })
        .collect();
    let paths = SchemaPaths {
        format_version: 1,
        version: format!("v{CORPOSPEC_VERSION}"),
        rules,
    };
    match format {
        OutputFormat::Text => {
            for rule in paths.rules {
                println!("{}\t{}\t{}", rule.slug, rule.kind, rule.path);
            }
        }
        _ => output::render(&paths, format)?,
    }
    Ok(())
}

pub fn run_generate(root: &Path, format: OutputFormat) -> Result<()> {
    format.require_text("schema generate")?;

    let cli = runner::Cli {
        command: Some(runner::Command::GenerateSchemas {
            root: root.to_path_buf(),
        }),
    };

    let success = runner::run(&cli)?;
    if !success {
        bail!("schema generation failed");
    }

    Ok(())
}

pub fn run_list(format: OutputFormat) -> Result<()> {
    let mut slugs: Vec<_> = published_roots().map(|root| root.slug).collect();
    slugs.sort_unstable();

    match format {
        OutputFormat::Text => {
            for slug in &slugs {
                println!("  {}", slug);
            }
        }
        _ => output::render(&SchemaList { schemas: slugs }, format)?,
    }
    Ok(())
}

pub fn show(slug: &str, format: OutputFormat) -> Result<()> {
    let mut schemas = corpospec_validate::schemas::all_schemas();
    let schema = schemas
        .remove(slug)
        .ok_or_else(|| anyhow::anyhow!("Unknown schema. Use corpospec schema list."))?;
    if matches!(format, OutputFormat::Text) {
        let root = corpospec_types::published_roots()
            .find(|r| r.slug == slug)
            .expect("published schema");
        crate::output::text(|out| {
            writeln!(out, "{}  {}", slug, root.summary)?;
            for path in root.paths {
                writeln!(out, "  {}", path.prefix())?;
            }
            writeln!(out)?;
            for path in corpospec_report::coverage::extract_schema_paths(&schema) {
                writeln!(out, "  {path}")?;
            }
            writeln!(
                out,
                "Use --format json for field definitions, referenced types and required properties."
            )?;

            Ok(())
        })?;
    } else {
        output::render(&schema, format)?;
    }
    Ok(())
}

pub fn hash(file: &Path, format: OutputFormat) -> Result<()> {
    use anyhow::{Context, ensure};
    use std::io::Read;
    const LIMIT: u64 = 4 * 1024 * 1024;
    ensure!(
        file.symlink_metadata()?.is_file(),
        "Supply a regular YAML file."
    );
    let mut data = Vec::new();
    std::fs::File::open(file)?
        .take(LIMIT + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= LIMIT, "Record exceeds 4 MiB.");
    let value = corpospec_validate::yaml::Budget::default().parse(&data)?;
    let hash = corpospec_validate::integrity::content_hash(&value)
        .context("Expected one YAML mapping.")?;
    match format {
        OutputFormat::Text => output::text(|out| writeln!(out, "{hash}")),
        _ => output::render(&serde_json::json!({"content_hash":hash}), format),
    }
}
