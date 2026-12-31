use super::Report;
use anyhow::{Context, Result};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

impl Report {
    pub fn text(&self) -> String {
        let mut out = format!(
            "{} records · {} typed connections · {} fields · {} boundaries · {} broken · {} isolated\n",
            self.records.len(),
            self.links.len(),
            self.typed_fields,
            self.boundaries.len(),
            self.broken,
            self.isolated.len()
        );
        if let Some(scope) = &self.scope {
            writeln!(
                out,
                "Start at {} · {:?} · up to {} steps",
                scope.from, scope.direction, scope.depth
            )
            .unwrap();
            if let Some(route) = &scope.route {
                writeln!(out, "Route   {}", route.join(" → ")).unwrap();
            } else if let Some(to) = &scope.to {
                writeln!(out, "No route to {to} within these limits.").unwrap();
            }
        }
        if !self.isolated.is_empty() {
            out.push_str("No typed connection to another record in this company\n");
            for path in &self.isolated {
                writeln!(out, "  {path}").unwrap();
            }
        }
        for link in &self.links {
            writeln!(
                out,
                "{}  →  {}  [{}]",
                link.source,
                link.target,
                link.fields.join(", ")
            )
            .unwrap();
        }
        for edge in &self.boundaries {
            write!(
                out,
                "{}   {}  [{}]",
                edge.kind.label(),
                edge.source,
                edge.field
            )
            .unwrap();
            if let Some(target) = &edge.target {
                write!(out, "  {target}").unwrap();
            }
            out.push('\n');
        }
        out.push_str("Arrows follow fields in the source file. Run validate separately to check business rules.\n");
        out
    }

    pub fn write_html(&self, path: &Path) -> Result<()> {
        // Avoid partial reports on error and never replace an existing file.
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        let (start, end) = include_str!("explorer.html")
            .split_once("<!--DATA-->")
            .unwrap();
        let data = serde_json::to_string(self)?.replace('<', "\\u003c");
        write!(output, "{start}{data}{end}")?;
        output
            .persist_noclobber(path)
            .context("Choose a new file for the private record explorer.")?;
        Ok(())
    }
}
