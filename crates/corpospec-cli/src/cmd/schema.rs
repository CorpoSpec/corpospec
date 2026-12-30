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
