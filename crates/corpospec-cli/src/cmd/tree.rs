//! `corpospec tree` — pillar-aware inventory of a CorpoSpec repository.
//!
//! Walks the `.corpospec/` directory (or a custom one passed via
//! `--corpospec-dir`), classifies YAML files and decision front matter using
//! `corpospec_types::root_for_path`, and prints a tree grouped by pillar.
//! Files that don't resolve to a known root are listed under an `(unknown)`
//! group so the user can spot typos or schema gaps at a glance.
//!
//! Output is intentionally compact (one line per file) and uses
//! `corpospec_types::ROOTS::summary` to label each pillar — no extra
//! description authoring lives in this command.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use colored::Colorize;

use corpospec_types::common::Pillar;
use corpospec_types::roots::root_for_path;

use crate::output::OutputFormat;

#[derive(Debug, serde::Serialize)]
struct TreeOutput {
    root: String,
    corpospec_dir: String,
    files_total: usize,
    pillars: Vec<PillarGroup>,
    unknown_files: Vec<String>,
}

#[derive(Debug, serde::Serialize)]
struct PillarGroup {
    pillar: String,
    file_count: usize,
    roots: Vec<RootGroup>,
}

#[derive(Debug, serde::Serialize)]
struct RootGroup {
    slug: String,
    file_count: usize,
    files: Vec<String>,
}

// Keep tree useful for invalid checkouts. A record that cannot be read
// safely stays subject to its registered schema.
fn candidate(path: &Path) -> Option<serde_json::Value> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    if std::fs::File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?
        > LIMIT as usize
    {
        return None;
    }
    corpospec_validate::yaml::Budget::default()
        .parse(&bytes)
        .ok()
}

pub fn run(root: &Path, corpospec_dir: &str, format: OutputFormat) -> Result<()> {
    let cdir = root.join(corpospec_dir);
    if !cdir.exists() {
        bail!(
            "no {} directory at {} — run `corpospec init` first or pass `--corpospec-dir`",
            corpospec_dir,
            cdir.display()
        );
    }

    // Discover every YAML under the corpospec dir. Sort for deterministic
    // output (BTreeMap iteration is sorted; we additionally sort within
    // each group for stability across filesystems).
    let mut yamls: Vec<PathBuf> = Vec::new();
    walk(&cdir, &mut yamls, 0).context("walking corpospec directory")?;
    yamls.sort();

    // Bucket by (pillar, slug). Files that don't resolve to a known root
    // land in `unknown`. The Pillar enum's `directory()` doubles as the
    // group label.
    let mut buckets: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut files_total = 0usize;

    let layout = candidate(&cdir.join("manifest.yaml"))
        .as_ref()
        .map(corpospec_validate::schemas::InputLayout::from_manifest)
        .unwrap_or_default();
    for path in &yamls {
        let rel = path
            .strip_prefix(&cdir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        files_total += 1;
        match root_for_path(&rel).filter(|spec| {
            !layout.allows_opaque_servers()
                || spec.slug != "mcp-server"
                || !candidate(path).is_some_and(|doc| layout.is_local_server(&rel, &doc))
        }) {
            Some(spec) => {
                let pillar_dir = pillar_directory(spec.pillar).to_string();
                buckets
                    .entry(pillar_dir)
                    .or_default()
                    .entry(spec.slug.to_string())
                    .or_default()
                    .push(rel);
            }
            None => unknown.push(rel),
        }
    }

    // Flatten into the serializable shape.
    let mut pillars: Vec<PillarGroup> = buckets
        .into_iter()
        .map(|(pillar, root_map)| {
            let mut roots: Vec<RootGroup> = root_map
                .into_iter()
                .map(|(slug, mut files)| {
                    files.sort();
                    let file_count = files.len();
                    RootGroup {
                        slug,
                        file_count,
                        files,
                    }
                })
                .collect();
            roots.sort_by(|a, b| a.slug.cmp(&b.slug));
            let file_count = roots.iter().map(|r| r.file_count).sum();
            PillarGroup {
                pillar,
                file_count,
                roots,
            }
        })
        .collect();
    pillars.sort_by(|a, b| a.pillar.cmp(&b.pillar));
    unknown.sort();

    let out = TreeOutput {
        root: root.display().to_string(),
        corpospec_dir: corpospec_dir.to_string(),
        files_total,
        pillars,
        unknown_files: unknown,
    };

    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&out)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&out)?),
        OutputFormat::Text => render_text(&out),
    }
    Ok(())
}

fn render_text(out: &TreeOutput) {
    println!(
        "{} {} ({} files)",
        "tree".cyan().bold(),
        format!("{}/{}", out.root, out.corpospec_dir).dimmed(),
        out.files_total
    );
    for (i, p) in out.pillars.iter().enumerate() {
        let last_pillar = i + 1 == out.pillars.len() && out.unknown_files.is_empty();
        let prefix = if last_pillar { "└─" } else { "├─" };
        println!(
            "{} {} {}",
            prefix,
            p.pillar.green().bold(),
            format!("({} files)", p.file_count).dimmed()
        );
        for (j, r) in p.roots.iter().enumerate() {
            let last_root = j + 1 == p.roots.len();
            let pad = if last_pillar { "  " } else { "│ " };
            let sub_prefix = if last_root { "└─" } else { "├─" };
            println!(
                "{}{} {} {}",
                pad,
                sub_prefix,
                r.slug.blue(),
                format!("({})", r.file_count).dimmed()
            );
            for (k, f) in r.files.iter().enumerate() {
                let last_file = k + 1 == r.files.len();
                let inner_pad = if last_pillar { "    " } else { "│   " };
                let file_prefix = if last_root {
                    if last_file { "  └─" } else { "  ├─" }
                } else if last_file {
                    "│ └─"
                } else {
                    "│ ├─"
                };
                println!("{}{} {}", inner_pad, file_prefix, f);
            }
        }
    }
    if !out.unknown_files.is_empty() {
        println!("└─ {}", "(unknown)".yellow().bold());
        for (k, f) in out.unknown_files.iter().enumerate() {
            let last = k + 1 == out.unknown_files.len();
            let p = if last { "  └─" } else { "  ├─" };
            println!("{} {} {}", p, f, "— no matching schema".yellow().dimmed());
        }
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) -> Result<()> {
    anyhow::ensure!(
        dir.symlink_metadata()?.is_dir() && depth <= 48,
        "Use a company directory without symbolic links, at most 48 levels deep."
    );
    for entry in
        std::fs::read_dir(dir).with_context(|| format!("reading directory {}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if depth == 0 && (entry.file_name() == "schemas" || entry.file_name() == ".git") {
            continue;
        }
        let kind = entry.file_type()?;
        anyhow::ensure!(
            !kind.is_symlink(),
            "Use a checkout without symbolic links in the company directory."
        );
        if kind.is_dir() {
            walk(&path, out, depth + 1)?;
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let decision = ext == "md" && dir.ends_with("governance/decisions");
        if matches!(ext.as_str(), "yaml" | "yml") || decision {
            out.push(path);
        }
    }
    Ok(())
}

fn pillar_directory(p: Pillar) -> &'static str {
    p.directory()
}
