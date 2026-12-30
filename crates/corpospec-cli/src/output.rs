use anyhow::Result;
use serde::Serialize;
use std::io::{BufWriter, Write};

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
    // A 64-account portfolio can contain hundreds of thousands of account
    // periods. Stream a complete, validated report without another full copy.
    let mut out = BufWriter::new(std::io::stdout().lock());
    match format {
        OutputFormat::Text => unreachable!("text output handled per-command"),
        OutputFormat::Json => {
            serde_json::to_writer_pretty(&mut out, value)?;
            writeln!(out)?;
        }
        OutputFormat::Yaml => {
            serde_yaml::to_writer(&mut out, value)?;
        }
    }
    out.flush()?;
    Ok(())
}

/// A reader such as head may deliberately finish before a long listing.
/// Stop writing without suppressing the caller's subsequent gate checks.
pub fn text(write: impl FnOnce(&mut dyn Write) -> std::io::Result<()>) -> Result<()> {
    let mut out = BufWriter::new(std::io::stdout().lock());
    match write(&mut out).and_then(|_| out.flush()) {
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}
