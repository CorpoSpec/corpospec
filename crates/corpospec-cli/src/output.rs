use anyhow::Result;
use serde::Serialize;

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
    Yaml,
}

impl OutputFormat {
    /// Bail if the format is not text. Use for commands that only support text output.
    pub fn require_text(self, command: &str) -> Result<()> {
        match self {
            OutputFormat::Text => Ok(()),
            _ => anyhow::bail!("{} only supports --format text", command),
        }
    }
}

/// Render a serializable value as JSON or YAML.
/// Text format is handled per-command; calling this with Text is a bug.
pub fn render<T: Serialize>(value: &T, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Text => unreachable!("text output handled per-command"),
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(value)?);
        }
        OutputFormat::Yaml => {
            print!("{}", serde_yaml::to_string(value)?);
        }
    }
    Ok(())
}
