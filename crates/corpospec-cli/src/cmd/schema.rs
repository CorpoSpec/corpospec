use std::path::Path;

use anyhow::{Result, bail};
use serde::Serialize;

use corpospec_validate::runner;

use crate::output::{self, OutputFormat};

#[derive(Debug, Serialize)]
struct SchemaList {
    schemas: Vec<&'static str>,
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
    let mut slugs: Vec<_> = corpospec_types::published_roots()
        .map(|root| root.slug)
        .collect();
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
