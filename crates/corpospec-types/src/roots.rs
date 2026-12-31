//! Single source of truth for the set of CorpoSpec root document types.
//!
//! Every concrete YAML / Markdown file in a `.corpospec/` tree is an
//! instance of exactly one *root document type*. A root document type is
//! defined by a Rust struct in this crate that derives `JsonSchema` (under
//! the `schema` feature) and is reachable from a top-level YAML file at a
//! well-known path.
//!
//! The registry binds each model to its metadata once. Schema generation,
//! report coverage and the typed YAML roundtrip tests use the same entries.

use crate::common::Pillar;

/// Status of a root document type relative to the published spec.
///
/// Stable and experimental roots ship in the published schema bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RootStatus {
    /// Type, schema, validator coverage, report registration are all wired
    /// end-to-end. Schema is published on every CorpoSpec release.
    Stable,
    /// Type is defined and JSON-Schema-derivable but the spec considers it
    /// experimental: shape may change without a major version bump until
    /// it graduates to `Stable`. Schema is generated and published with an
    /// `x-corpospec-experimental: true` marker.
    Experimental,
    /// Type is defined in `corpospec-types` but intentionally not yet
    /// promoted to a published schema. Tracked so downstream tools can
    /// surface the gap, but the type does not participate in schema
    /// generation, validation, or report coverage today. Each entry must
    /// reference the GitHub issue tracking its promotion.
    Pending,
}

/// Path discovery shape for a root document on disk.
#[derive(Debug, Clone, Copy)]
pub enum RootPath {
    /// Exactly one file at a fixed relative location (without `.yaml` /
    /// `.md` suffix). Example: `entity/company`, `manifest`.
    Singleton(&'static str),
    /// A directory whose every YAML file is an instance. Example:
    /// `people/team/`, `governance/decisions/`.
    Collection(&'static str),
    /// Match a relative path by prefix, such as `entity/company`.
    Prefix(&'static str),
}

impl RootPath {
    /// Return the prefix string used for path resolution.
    pub fn prefix(&self) -> &'static str {
        match self {
            Self::Singleton(p) | Self::Collection(p) | Self::Prefix(p) => p,
        }
    }
}

/// Metadata for a single CorpoSpec root document type.
///
/// `RootSpec` is intentionally type-erased: the generated JSON Schema is
/// available through a function pointer (only when the `schema` feature is
/// enabled) rather than a generic parameter, so the whole registry can
/// live in a `const` slice and be iterated by downstream crates without a
/// macro per call site.
#[derive(Debug, Clone, Copy)]
pub struct RootSpec {
    /// Kebab-case slug used in `<slug>.schema.json`, the published `$id`
    /// URL, and the cross-crate dispatch table. Unique across the
    /// registry.
    pub slug: &'static str,
    /// Pillar the root belongs to. Must agree with the `Pillar` enum.
    pub pillar: Pillar,
    /// One or more disk-path prefixes that resolve to this root type.
    /// The most specific matching path wins, independent of registration order.
    pub paths: &'static [RootPath],
    /// Promotion status. Only `Stable` and `Experimental` participate in
    /// schema generation and validator dispatch.
    pub status: RootStatus,
    /// One-line description used by `cli list`, the TUI tree, and the
    /// CorpoSpec spec site.
    pub summary: &'static str,
    /// GitHub issue tracking promotion. `None` for `Stable` types; `Some`
    /// is required for `Experimental` and `Pending` so the gap is visible.
    pub tracking_issue: Option<u32>,
}

impl RootSpec {
    /// Whether this root participates in schema generation, validator
    /// dispatch, and report coverage tracking.
    pub fn is_published(&self) -> bool {
        matches!(self.status, RootStatus::Stable | RootStatus::Experimental)
    }
}

// Keep the public metadata independent of schemars. Generate schema functions
// from the same declarations, so registering a model also checks its trait bound.
macro_rules! register_roots {
    ($(($slug:literal, $module:ident::$model:ident, $pillar:ident, $status:ident,
        $issue:expr, $paths:expr, $summary:literal)),+ $(,)?) => {
        /// Canonical root documents. Published slugs follow the release contract.
        pub const ROOTS: &[RootSpec] = &[$(RootSpec {
            slug: $slug,
            pillar: Pillar::$pillar,
            paths: $paths,
            status: RootStatus::$status,
            summary: $summary,
            tracking_issue: $issue,
        }),+];

        impl RootSpec {
            /// Verify the canonical reader can consume the document. JSON Schema
            /// treats 1.0 as an integer and leaves integer format ranges optional.
            #[cfg(feature="schema")]
            pub fn accepts_document<'de>(&self, value: impl serde::Deserializer<'de>) -> bool {
                use serde::Deserialize;
                match self.slug {
                    $($slug => crate::$module::$model::deserialize(value).is_ok(),)+
                    _ => false,
                }
            }

            /// Records with path-bound identity, nonblank text and scaled decimals.
            pub fn is_operating_record(&self) -> bool {
                match self.slug {
                    $($slug => matches!(stringify!($module), "subscription"|"commerce"|"customer_return"|"service_series"|"organization"|"stewardship"|"foundation"),)+
                    _ => false,
                }
            }
        }

        /// Generate one raw schema per published root. Consumers supply the draft
        /// settings and add their own publication metadata.
        #[cfg(feature = "schema")]
        pub fn published_schemas(settings: schemars::generate::SchemaSettings)
            -> impl Iterator<Item = (&'static RootSpec, schemars::Schema)>
        {
            use schemars::{JsonSchema, Schema, generate::SchemaSettings};
            type Generate = fn(SchemaSettings) -> Schema;
            fn generate<T: JsonSchema>(settings: SchemaSettings) -> Schema {
                settings.into_generator().into_root_schema_for::<T>()
            }
            const GENERATORS: &[Generate] = &[$(generate::<crate::$module::$model>),+];
            ROOTS.iter().zip(GENERATORS).filter(|(root, _)| root.is_published())
                .map(move |(root, generate)| (root, generate(settings.clone())))
        }
    };
}

include!("roots/registry.rs");

/// Lookup a root by its slug.
pub fn root_by_slug(slug: &str) -> Option<&'static RootSpec> {
    ROOTS.iter().find(|r| r.slug == slug)
}

/// Iterator over every published (stable + experimental) root.
pub fn published_roots() -> impl Iterator<Item = &'static RootSpec> {
    ROOTS.iter().filter(|r| r.is_published())
}

/// Resolve which root document type applies to a given relative path.
///
/// **Longest-prefix-wins.** When two roots claim overlapping prefixes
/// (e.g. `governance/board/` for `board` and `governance/board/committees/`
/// for `board-committee`), the most-specific one wins regardless of
/// registration order. Returns `None` if no root claims the path. The
/// validator and report loader both call this to dispatch per-file logic.
pub fn root_for_path(relative_path: &str) -> Option<&'static RootSpec> {
    let mut best: Option<(&'static RootSpec, usize)> = None;
    let stem = relative_path
        .strip_suffix(".yaml")
        .or_else(|| relative_path.strip_suffix(".md"))
        .unwrap_or(relative_path);
    for root in published_roots() {
        for path in root.paths {
            let prefix = path.prefix();
            let matches = match path {
                RootPath::Singleton(_) => stem == prefix,
                RootPath::Collection(_) | RootPath::Prefix(_) => relative_path.starts_with(prefix),
            };
            if matches {
                let len = prefix.len();
                match best {
                    Some((_, best_len)) if best_len >= len => {}
                    _ => best = Some((root, len)),
                }
            }
        }
    }
    best.map(|(r, _)| r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn slugs_are_unique() {
        let mut seen = HashSet::new();
        for r in ROOTS {
            assert!(
                seen.insert(r.slug),
                "duplicate slug {} in ROOTS registry",
                r.slug
            );
        }
    }

    #[test]
    fn experimental_and_pending_have_tracking_issue() {
        for r in ROOTS {
            match r.status {
                RootStatus::Stable => {}
                RootStatus::Experimental | RootStatus::Pending => {
                    assert!(
                        r.tracking_issue.is_some(),
                        "root '{}' is {:?} but has no tracking_issue",
                        r.slug,
                        r.status
                    );
                }
            }
        }
    }

    #[test]
    fn singleton_paths_require_an_exact_document_name() {
        for name in ["manifest", "manifest.yaml", "manifest.md"] {
            assert_eq!(root_for_path(name).map(|r| r.slug), Some("manifest"));
        }
        for name in [
            "manifest-backup.yaml",
            "manifest.yaml.bak",
            "manifest/test.yaml",
        ] {
            assert!(root_for_path(name).is_none(), "{name}");
        }
        // The general product prefix still catches siblings of fixed documents.
        assert_eq!(
            root_for_path("product/lifecycle-planning.yaml").map(|r| r.slug),
            Some("product")
        );
        assert_eq!(
            root_for_path("product/lifecycle.yaml").map(|r| r.slug),
            Some("product-lifecycle")
        );
    }

    #[test]
    fn root_for_path_resolves_well_known_paths() {
        assert_eq!(
            root_for_path("entity/company.yaml").map(|r| r.slug),
            Some("entity")
        );
        assert_eq!(
            root_for_path("entity/equity/stakeholders/member.yaml").map(|r| r.slug),
            Some("stakeholder")
        );
        assert_eq!(
            root_for_path("financials/model.yaml").map(|r| r.slug),
            Some("financial-model")
        );
        assert_eq!(
            root_for_path("financials/actuals/2026-q1.yaml").map(|r| r.slug),
            Some("financial-model")
        );
        assert_eq!(
            root_for_path("legal/contracts/templates/x.yaml").map(|r| r.slug),
            Some("contract")
        );
        assert_eq!(
            root_for_path("creator/digital-products/course.yaml").map(|r| r.slug),
            Some("digital-product")
        );
        assert!(root_for_path("unknown/file.yaml").is_none());
        assert_eq!(
            root_for_path("people/training-completions/rehearsal.yaml").map(|r| r.slug),
            Some("training-completion")
        );
        assert_eq!(
            root_for_path("people/training/rehearsal.yaml").map(|r| r.slug),
            Some("training-module")
        );
    }

    #[test]
    fn root_count_matches_expected_published_set() {
        // Each added or removed root requires an explicit count update.
        let published = ROOTS.iter().filter(|r| r.is_published()).count();
        assert_eq!(
            published, 198,
            "published root count drifted — bump intentionally"
        );
    }

    #[test]
    fn every_root_has_at_least_one_path() {
        for r in ROOTS {
            assert!(
                !r.paths.is_empty(),
                "root '{}' has no path prefixes",
                r.slug
            );
        }
    }
}
