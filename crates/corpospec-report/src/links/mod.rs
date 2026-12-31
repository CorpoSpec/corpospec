//! Follow declared record references in one bounded, validated snapshot.
//! Only known local records can be visited. References are never filesystem paths.
mod graph;
mod view;

use crate::inventory::Snapshot;
use anyhow::{Result, ensure};
use serde::Serialize;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Start at a typed record ID, relative filename or extensionless path
    #[arg(long)]
    from: Option<String>,
    /// Find a shortest path to this record (defaults to outgoing, up to 32 steps)
    #[arg(long, requires = "from")]
    to: Option<String>,
    /// Explore references from or to the start. Both searches each direction separately
    #[arg(long, value_enum, requires = "from")]
    direction: Option<Direction>,
    /// Maximum steps from the start (default 1 for neighbours, 32 for path search)
    #[arg(long, requires = "from", value_parser=clap::value_parser!(u8).range(1..=32))]
    depth: Option<u8>,
    /// Require at least one typed connection, no broken references in scope and a requested route
    #[arg(long)]
    pub check: bool,
    /// Run --check and require every registered file to have an incoming or outgoing typed link
    #[arg(long, conflicts_with = "from")]
    require_connected: bool,
    /// Write a new private offline explorer containing filenames and field names
    #[arg(long)]
    html: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Incoming,
    Outgoing,
    Both,
}

#[derive(Serialize, Debug)]
pub struct Scope {
    pub from: String,
    pub to: Option<String>,
    pub direction: Direction,
    pub depth: u8,
    /// Present only on a successful route. Edges retain their original orientation.
    pub route: Option<Vec<String>>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Record {
    pub path: String,
    pub schema: &'static str,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Link {
    pub source: String,
    pub target: String,
    pub fields: Vec<String>,
}

#[derive(Serialize, Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Artifact,
    Local,
    External,
    Missing,
    WrongType,
    InvalidReference,
    RequiresLocalType,
}

impl Kind {
    pub fn broken(self) -> bool {
        !matches!(self, Self::Artifact | Self::Local | Self::External)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Artifact => "Artifact pointer",
            Self::Local => "Company-specific file",
            Self::External => "External reference",
            Self::Missing => "Missing target",
            Self::WrongType => "Wrong type",
            Self::InvalidReference => "Malformed reference",
            Self::RequiresLocalType => "Typed local record required",
        }
    }
}

#[derive(Serialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Boundary {
    pub source: String,
    pub field: String,
    pub kind: Kind,
    /// Present only for a known local file. Never repeat an arbitrary field value.
    pub target: Option<String>,
}

impl Boundary {
    fn historical_citation(&self) -> bool {
        self.kind == Kind::Missing
            && self
                .field
                .strip_prefix("related[")
                .and_then(|s| s.strip_suffix(']'))
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            && corpospec_types::root_for_path(&self.source).is_some_and(|r| r.slug == "bdr")
    }
}

#[derive(Serialize, Debug)]
pub struct Report {
    pub scope: Option<Scope>,
    pub records: Vec<Record>,
    pub links: Vec<Link>,
    pub typed_fields: usize,
    pub boundaries: Vec<Boundary>,
    pub broken: usize,
    /// Visible files with no incoming or outgoing typed edge in the whole company.
    pub isolated: Vec<String>,
}

impl Report {
    /// Index the whole company. The result contains filenames and field names.
    pub fn all(snapshot: &Snapshot) -> Result<Self> {
        graph::Graph::index(snapshot)?.report(None)
    }

    /// Operational checks follow validation policy for old background
    /// citations. The strict link audit below still reports every missing
    /// reference. Never excuse supersession links or ambiguous identities.
    pub(crate) fn has_blocking_references(&self) -> bool {
        self.boundaries
            .iter()
            .any(|b| b.kind.broken() && !b.historical_citation())
    }

    pub fn enforce(&self) -> Result<()> {
        if let Some(scope) = &self.scope {
            ensure!(
                scope.to.is_none() || scope.route.is_some(),
                "No typed route within the requested direction and depth."
            );
        }
        ensure!(
            self.broken == 0,
            "Fix the {} broken field references in scope.",
            self.broken
        );
        ensure!(!self.links.is_empty(), "No typed connections in scope.");
        Ok(())
    }
}

impl Options {
    /// Apply the requested checks after presenting the report, including on failure.
    pub fn enforce(&self, report: &Report) -> Result<()> {
        if self.check || self.require_connected {
            report.enforce()?;
        }
        if self.require_connected {
            ensure!(report.scope.is_none(), "Check all records without --from.");
            ensure!(
                report.isolated.is_empty(),
                "Review {} isolated {} without a typed connection to another record.",
                report.isolated.len(),
                if report.isolated.len() == 1 {
                    "file"
                } else {
                    "files"
                }
            );
        }
        Ok(())
    }

    pub fn run(&self) -> Result<Report> {
        let snapshot = Snapshot::load(&self.root.join(&self.corpospec_dir))?;
        let graph = graph::Graph::index(&snapshot)?;
        let scope = if let Some(from) = &self.from {
            let path = self.to.is_some();
            Some(graph.scope(
                from,
                self.to.as_deref(),
                self.direction.unwrap_or(if path {
                    Direction::Outgoing
                } else {
                    Direction::Both
                }),
                self.depth.unwrap_or(if path { 32 } else { 1 }),
            )?)
        } else {
            None
        };
        let report = graph.report(scope)?;
        if let Some(path) = &self.html {
            report.write_html(path)?;
        }
        Ok(report)
    }
}

#[cfg(test)]
mod citations {
    use super::*;

    #[test]
    fn only_a_missing_background_decision_citation_is_nonblocking() {
        let path = "governance/decisions/0001-heat-origin.md";
        for (kind, field, source, allowed) in [
            (Kind::Missing, "related[0]", path, true),
            (Kind::Missing, "related[10]", path, true),
            (Kind::WrongType, "related[0]", path, false),
            (Kind::InvalidReference, "related[0]", path, false),
            (Kind::Missing, "related[]", path, false),
            (Kind::Missing, "related[0].owner", path, false),
            (Kind::Missing, "supersedes[0]", path, false),
            (Kind::Missing, "related[0]", "entity/company.yaml", false),
        ] {
            let b = Boundary {
                source: source.into(),
                field: field.into(),
                kind,
                target: None,
            };
            assert!(b.kind.broken());
            assert_eq!(b.historical_citation(), allowed);
        }
    }
}
