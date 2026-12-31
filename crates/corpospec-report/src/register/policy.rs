//! Reviewed, closed set of field treatments for the private register.
//! An added field cannot fall through to a permissive default.
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Policy<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Rule<'a>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Treatment {
    /// Suppress the value and whether any record supplied it.
    Withhold,
    /// Number of documents with data, regardless of occurrences per document.
    Presence,
    /// Frequencies of explicitly listed literals only.
    Choices,
    /// Frequencies of true and false.
    Flags,
    /// First and last supplied calendar days.
    Days,
    /// Minimum and maximum, only for approved nonmonetary measures.
    Range,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Rule<'a> {
    pub kind: Treatment,
    pub literals: &'a str,
}

pub(super) fn parse(text: &str) -> Result<Policy<'_>> {
    let mut policy = Policy::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let mut columns = line.split('\t');
        let slug = columns.next().context("Missing schema.")?;
        let kind = match columns.next() {
            Some("withhold") => Treatment::Withhold,
            Some("presence") => Treatment::Presence,
            Some("choices") => Treatment::Choices,
            Some("flags") => Treatment::Flags,
            Some("days") => Treatment::Days,
            Some("range") => Treatment::Range,
            _ => bail!("Unknown register treatment on line {}.", n + 1),
        };
        let paths = columns.next().context("Missing path.")?;
        let literals = if kind == Treatment::Choices {
            let set = columns.next().context("Missing approved labels.")?;
            let unique: BTreeSet<_> = set.split(',').collect();
            ensure!(
                !paths.contains(' ')
                    && unique.len() == set.split(',').count()
                    && unique.len() <= 24
                    && unique.iter().all(|s| !s.is_empty()
                        && s.len() <= 48
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))),
                "Invalid register labels on line {}.",
                n + 1
            );
            set
        } else {
            ""
        };
        ensure!(
            columns.next().is_none() && !slug.is_empty() && !paths.trim().is_empty(),
            "Invalid register line {}.",
            n + 1
        );
        let root = policy.entry(slug).or_default();
        for path in paths.split_ascii_whitespace() {
            ensure!(
                !path.starts_with("custom.") || (path == "custom.*" && kind == Treatment::Withhold),
                "Withhold all typed extensions together."
            );
            ensure!(
                root.insert(path, Rule { kind, literals }).is_none(),
                "Repeated register field {slug}.{path}."
            );
        }
    }
    Ok(policy)
}

pub(super) fn policy() -> Result<Policy<'static>> {
    parse(include_str!("fields.tsv"))
}

/// A typed custom extension is a company-specific namespace. Withhold
/// the entire group and never copy its vocabulary into the policy file.
pub(super) fn expand<'a>(
    slug: &str,
    rules: &BTreeMap<&str, Rule<'static>>,
    paths: impl Iterator<Item = &'a String>,
) -> Result<BTreeMap<&'a str, Rule<'static>>> {
    let mut expanded = BTreeMap::new();
    let mut applied = BTreeSet::new();
    for path in paths {
        let key = if path.starts_with("custom.") {
            "custom.*"
        } else {
            path.as_str()
        };
        let rule = rules
            .get(key)
            .with_context(|| format!("Review the register fields for {slug}."))?;
        applied.insert(key);
        expanded.insert(path.as_str(), *rule);
    }
    ensure!(
        applied.len() == rules.len(),
        "Remove stale register decisions for {slug}."
    );
    Ok(expanded)
}

/// Check the entire catalog, including absent types and unexercised variants.
/// Used by the canonical schema gate independently of template name matches.
pub fn verify_paths(paths: &BTreeMap<String, BTreeSet<String>>) -> Result<()> {
    let policy = policy()?;
    ensure!(
        paths.keys().map(String::as_str).eq(policy.keys().copied()),
        "Register types differ from the schema catalog."
    );
    for (slug, paths) in paths {
        expand(slug, &policy[slug.as_str()], paths.iter())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_fallback_or_ambiguous_decisions() {
        for line in [
            "root\tany\tname",
            "root\tpresence\tcustom.*",
            "root\tchoices\tcustom.kind\tfoo,bar",
            "root\tpresence\tname name",
            "root\twithhold\tname\nroot\tpresence\tname",
            "root\tchoices\tstatus",
            "root\tchoices\tstatus\tok,bad,ok",
            "root\tchoices\tstatus phase\tok,bad",
            "root\tchoices\tstatus\tok,<script>",
            "root\tpresence\tname\texcess",
            "root\tflags\t",
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
    #[test]
    fn equal_totals_do_not_mask_wrong_fields_or_schemas() {
        let mut paths: BTreeMap<String, BTreeSet<String>> = policy()
            .unwrap()
            .into_iter()
            .map(|(slug, fields)| (slug.into(), fields.into_keys().map(String::from).collect()))
            .collect();
        verify_paths(&paths).unwrap();
        let fields = paths.get_mut("invoice-issued").unwrap();
        assert!(fields.remove("status"));
        fields.insert("status_typo".into());
        assert!(verify_paths(&paths).is_err());
        let lost = paths.remove("invoice-issued").unwrap();
        paths.insert("new-type".into(), lost);
        assert!(verify_paths(&paths).is_err());
    }
}
