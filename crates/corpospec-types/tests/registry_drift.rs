//! Drift gate: every Rust root-document type defined in `corpospec-types/src/`
//! must appear in [`corpospec_types::ROOTS`] (the central registry) or in the
//! explicit `RECOGNISED_NON_ROOTS` allowlist below.
//!
//! Without this gate, a contributor adding a new file like
//! `corpospec-types/src/onboarding_plan.rs` with `pub struct OnboardingPlan`
//! deriving `JsonSchema` would silently ship a new root document type that
//! is invisible to the validator, the report generator, the TUI, the CLI,
//! and the published schema set. This test fails when that drift occurs and
//! tells the contributor exactly which file is unwired.
//!
//! A type whose name matches its file's kebab-case stem AND derives
//! `JsonSchema` is treated as a candidate root. To accept a candidate as
//! intentionally non-root (helper type, aggregate, embedded sub-document),
//! add its kebab-case slug to `RECOGNISED_NON_ROOTS` with a comment
//! justifying the decision and (where applicable) the tracking issue.
//!
//! When a candidate is meant to graduate to a root, add an entry to
//! `corpospec_types::ROOTS` (with `RootStatus::Pending` if its schema is
//! not yet published, otherwise `RootStatus::Stable` or `Experimental`)
//! instead of allowlisting it here.

use std::path::PathBuf;

use corpospec_types::ROOTS;

/// Candidate file slugs that are explicitly NOT root documents.
///
/// Each entry MUST be either:
/// - a helper / common type module that intentionally never backs a YAML
///   file on disk (e.g. `common`, `ids`, `scope`),
/// - an aggregate produced by `corpospec-report` from other roots
///   (e.g. `aggregate`),
/// - a sub-document type embedded inside another root (e.g. `vehicle_kind`
///   embedded in `entity`), or
/// - a root that is in the registry under a different slug (e.g. the
///   `creator/` sub-module — its types are registered individually).
///
/// Anything not in this allowlist and not in `ROOTS` will fail the gate.
const RECOGNISED_NON_ROOTS: &[(&str, &str)] = &[
    // helper / common modules — no on-disk YAML
    (
        "common",
        "Shared scalar types (PathRef, IsoDate, Pillar, ...).",
    ),
    ("ids", "Tenant-scoped newtype identifiers."),
    (
        "scope",
        "Embedded discriminator helpers (FinancialScope, MetricScope).",
    ),
    ("vehicle-kind", "Embedded enum used by equity types."),
    ("business-type", "Embedded enum used by `Entity`."),
    ("ownership", "Embedded ownership-interest helper."),
    ("server", "Server-only crate-feature bridge (cfg(server))."),
    // aggregate / derived
    (
        "aggregate",
        "`CompanyData` aggregate built by corpospec-report; not a root doc.",
    ),
    // `creator/` sub-module — its types are registered individually
    (
        "creator",
        "Aggregator module; each creator type is its own root in ROOTS.",
    ),
    // aggregator modules + multi-doc files + enum-only modules
    // These are NOT root documents and never will be. Removing an entry
    // without adding the slug to ROOTS will fail CI.
    (
        "brand",
        "Aggregator module re-exporting brand sub-pillars; not a root.",
    ),
    (
        "equity",
        "Aggregator module; Stakeholder/StockClass are individual roots.",
    ),
    (
        "financial",
        "Aggregator module; FinancialModel/BankAccountRegistry are roots.",
    ),
    (
        "fx",
        "Multi-document file: FxRateTable / FxPolicy / FxExposure are individual roots in ROOTS.",
    ),
    (
        "governance",
        "Aggregator module; OKR/BDR/etc are individual roots.",
    ),
    (
        "jurisdiction",
        "Aggregator module; jurisdiction-de is the registered root.",
    ),
    (
        "legal",
        "Aggregator module; contract/policy/etc are individual roots.",
    ),
    (
        "market",
        "Aggregator module; campaign/ICP/etc are individual roots.",
    ),
    (
        "metrics",
        "Aggregator module; MetricDefinition/Cohort are individual roots.",
    ),
    (
        "people",
        "Aggregator module; Person/Role/OrgStructure are individual roots.",
    ),
    (
        "product-lifecycle-state",
        "Enum-only module; no doc struct. Not a root.",
    ),
    ("roots", "The registry module itself; not a root doc."),
    (
        "skill-framework",
        "Multi-document file: Skill / SkillProfile are individual roots in ROOTS.",
    ),
    (
        "subledger",
        "Multi-document file: InvoiceIssued / InvoiceReceived / BankTransaction are individual roots in ROOTS.",
    ),
];

/// Convert `kebab-case` slug to CamelCase Rust identifier. Used to derive
/// the expected struct name from a file stem.
fn kebab_to_camel(slug: &str) -> String {
    slug.split('-')
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                None => String::new(),
                Some(c) => c.to_ascii_uppercase().to_string() + chars.as_str(),
            }
        })
        .collect()
}

/// Convert `snake_case` (Rust file stem) to `kebab-case` (slug convention).
fn snake_to_kebab(stem: &str) -> String {
    stem.replace('_', "-")
}

fn src_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.join("src")
}

/// Read a `corpospec-types` source file and look for any
/// `pub struct CamelCase` whose name kebab-cases to the file stem.
/// Returns the matched struct name if found.
fn find_root_struct(file_path: &std::path::Path, expected_name: &str) -> Option<String> {
    let content = std::fs::read_to_string(file_path).ok()?;
    let needle = format!("pub struct {}", expected_name);
    if content.contains(&needle) {
        return Some(expected_name.to_string());
    }
    None
}

#[test]
fn every_root_struct_is_registered_or_allowlisted() {
    let src = src_dir();
    let mut violations: Vec<String> = Vec::new();
    let mut found_files = 0usize;

    for entry in std::fs::read_dir(&src).expect("read src dir") {
        let entry = entry.expect("read dir entry");
        let path = entry.path();
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        if path.is_dir() {
            // Skip the `creator/` sub-module — its individual roots are
            // registered directly and the directory has no root by
            // itself.
            continue;
        }
        if !file_name.ends_with(".rs") || file_name == "lib.rs" || file_name == "roots.rs" {
            continue;
        }
        found_files += 1;
        let stem = file_name.trim_end_matches(".rs").to_string();
        let slug = snake_to_kebab(&stem);
        let camel = kebab_to_camel(&slug);

        // Candidate root: the file contains `pub struct <CamelCase>` and
        // the file stem matches the expected slug.
        let candidate = find_root_struct(&path, &camel);

        if candidate.is_some() {
            let registered = ROOTS.iter().any(|r| r.slug == slug);
            let allowlisted = RECOGNISED_NON_ROOTS.iter().any(|(s, _)| *s == slug);
            if !registered && !allowlisted {
                violations.push(format!(
                    "  - `{}` (file `{}`): defines `pub struct {}` that derives JsonSchema-by-convention but is not in ROOTS and not in RECOGNISED_NON_ROOTS",
                    slug,
                    file_name,
                    camel
                ));
            }
        }
    }

    assert!(
        found_files > 50,
        "expected to scan more than 50 source files in corpospec-types/src/, found {found_files} — \
         test setup may be wrong"
    );

    if !violations.is_empty() {
        panic!(
            "Registry drift detected.\n\n\
             The following root-document candidates exist in `corpospec-types/src/` but \
             are not registered in `corpospec_types::ROOTS` and not in the explicit \
             `RECOGNISED_NON_ROOTS` allowlist of `tests/registry_drift.rs`:\n\n{}\n\n\
             Either add an entry to `ROOTS` (with `RootStatus::Stable`, `Experimental`, \
             or `Pending`) or add the slug to `RECOGNISED_NON_ROOTS` with a justification.",
            violations.join("\n")
        );
    }
}

#[test]
fn recognised_non_roots_do_not_overlap_with_roots() {
    for (slug, _reason) in RECOGNISED_NON_ROOTS {
        let in_roots = ROOTS.iter().any(|r| r.slug == *slug);
        assert!(
            !in_roots,
            "slug `{slug}` is both in RECOGNISED_NON_ROOTS and in ROOTS — \
             remove it from the allowlist now that it's a registered root"
        );
    }
}

#[test]
fn recognised_non_roots_are_unique() {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    for (slug, _) in RECOGNISED_NON_ROOTS {
        assert!(
            seen.insert(*slug),
            "duplicate slug `{slug}` in RECOGNISED_NON_ROOTS allowlist"
        );
    }
}

// Drift gate v2 — multi-document file detection
//
// The v1 gate above (`every_root_struct_is_registered_or_allowlisted`)
// catches new single-doc files whose `pub struct X` matches the file
// stem. It is BLIND to files where the doc struct's name doesn't match
// the file stem (e.g. `coa.rs` → `ChartOfAccounts`) and to files that
// contain MORE THAN ONE doc-shaped struct (e.g. `subledger.rs`).
//
// The v2 gate below closes that hole. It walks every `*.rs` in
// `src/`, locates every `pub struct X` preceded by the canonical
// `#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]`
// attribute, and asserts every such struct name is either:
//   1. registered under the same module and struct name in ROOTS, or
//   2. listed in `EMBEDDED_DOC_TYPES` below as a known embedded /
//      secondary document that isn't yet a top-level root.
//
// Adding a new `pub struct ... deny_unknown_fields` to any
// `corpospec-types/src/*.rs` will fail this test unless one of those
// two paths is taken — preventing silent regressions where a new
// doc struct lands in a multi-doc file (fx.rs, subledger.rs, …) but
// is never wired into the registry / dispatch table.

/// Per-file allowlist of doc-shaped structs that are intentionally
/// NOT top-level roots in the registry.
///
/// Each entry is `(file_stem_without_extension, &[struct_name])`. The
/// struct must derive `deny_unknown_fields` (otherwise the v2 gate
/// ignores it). If the struct should graduate to a root, register
/// it in `corpospec_types::ROOTS` instead of adding it here.
///
/// Empty entry (`&[]`) means: this file's doc structs are all known
/// roots; gate accepts whatever is registered for that file.
const EMBEDDED_DOC_TYPES: &[(&str, &[&str])] = &[
    // A subscription owns its dated terms, decisions and interval claims.
    (
        "subscription",
        &[
            "SubscriptionTerms",
            "SubscriptionEvent",
            "SubscriptionPeriod",
        ],
    ),
    // Nested quantities and scope requirements have no independent record identity.
    (
        "foundation",
        &["Money", "Quantity", "PillarPlan", "RecordRequirement"],
    ),
    // A return owns the inspection events and any requested remedy.
    ("customer_return", &["ReturnEvent", "ReturnClaim"]),
    // Components, order lines and readings are meaningful only in their parent.
    (
        "commerce",
        &[
            "Component",
            "TradeLine",
            "Dimension",
            "MetricSample",
            "MonthlyReading",
            "MetricMonth",
        ],
    ),
    // A series owns its capacity, bookings, dated sessions and outcomes.
    (
        "service_series",
        &[
            "SeriesLimits",
            "SeriesBooking",
            "ServiceSession",
            "SessionCancellation",
            "SessionDelivery",
        ],
    ),
    // Publication and impact measurements and retention steps share the parent ID.
    (
        "stewardship",
        &[
            "PublicationMeasurement",
            "RetentionHold",
            "RetentionCompletion",
            "ImpactTarget",
        ],
    ),
    // multi-document files where the children ARE registered roots
    // (the file stem is listed because the parent module name maps to
    // multiple slugs, not a single one)
    ("fx", &[]),
    ("subledger", &[]),
    ("skill_framework", &[]),
    ("performance_review", &[]),
    // multi-doc files with one root + one embedded secondary
    ("benefit_plan", &["BenefitEnrollment"]),
    ("debt", &["Covenant"]),
    ("leave", &["LeavePolicy"]),
    (
        "onboarding_plan",
        &["OnboardingExecution", "OnboardingTaskExecution"],
    ),
    ("payslip", &["PayrollRun"]),
    ("share_register", &["ShareCertificate"]),
    ("training_module", &["TrainingCompletion"]),
    ("works_council", &["WorksCouncilConsultation"]),
    ("cap_table", &["LiquidationWaterfall"]),
    // aggregator-module embedded helpers
    // Each of these structs lives inside an aggregator module
    // (`market.rs`, `integration.rs`, …). They derive
    // `deny_unknown_fields` for strict serde behaviour but are NOT
    // top-level YAML documents — they're nested helper types referenced
    // by a registered root. Adding a new such struct requires extending
    // the corresponding entry here.
    ("brand", &["IconGrid", "IconVariant", "PhotographyRule"]),
    ("campaign", &["MarketingCampaign"]),
    ("contract", &["ContractRecord"]),
    ("equity", &["StockOption", "ConvertibleInstrument"]),
    ("financial", &["BankAccount", "RevenueStreamAmount"]),
    ("tax_profile", &["ContributionSchedule"]),
    ("governance", &["BoardMember", "Risk"]),
    (
        "integration",
        &[
            "AdMobConfig",
            "AdUnit",
            "AppStoreConnectConfig",
            "EdgeFunction",
            "GitHubConfig",
            "GooglePlayConfig",
            "InputPort",
            "ScheduleBinding",
            "SecretBinding",
            "SportmonksConfig",
            "SupabaseConfig",
        ],
    ),
    (
        "jurisdiction",
        &["JurisdictionProfileGb", "JurisdictionProfileUs"],
    ),
    ("legal", &["AgeGate"]),
    // Server configuration sections are owned by the mcp-server document.
    (
        "mcp_tool",
        &[
            "McpDeployment",
            "McpAuthentication",
            "McpRateLimits",
            "McpAuditLogging",
            "McpObservability",
        ],
    ),
    (
        "market",
        &[
            "AdPlacement",
            "AdStrategy",
            "CapacityConstraints",
            "CompetitorFunding",
            "CompetitorFundingRound",
            "CompetitorPricing",
            "CompetitorPricingTier",
            "CompetitorProduct",
            "CompetitorTargetMarket",
            "CompetitorTraction",
            "DayRate",
            "DiscountProgram",
            "DiscoveryChannels",
            "DiscoveryPartnership",
            "FunnelStage",
            "GrowthFunnel",
            "IcpAdditionalNeed",
            "IcpAntiIcp",
            "IcpBudget",
            "IcpBuyingBehavior",
            "IcpDiscoveryChannels",
            "IcpExclusion",
            "IcpGeography",
            "IcpMotivation",
            "IcpNonExclusion",
            "IcpOverrides",
            "IcpPainPoint",
            "IcpPartnershipChannel",
            "IcpPriorContext",
            "IcpStageRange",
            "IcpSubSegment",
            "IcpVertical",
            "MarketSegment",
            "MarketValue",
            "PlannedDayRate",
            "Pricing",
            "PricingTier",
            "ReferralProgram",
            "ReferralTier",
            "Reward",
            "ServiceDefinition",
            "SubSegmentDemographics",
            "SubSegmentPsychographics",
            "TargetSegment",
            "UsageBasedPricing",
            "ValueProgressionStage",
            "ViralMechanics",
        ],
    ),
    ("metrics", &["CohortPeriod"]),
    ("ownership", &["OwnershipInterest"]),
    (
        "product",
        &["FeatureDimension", "Localization", "ProductPhase"],
    ),
    ("risk_register", &["RiskRegisterEntry"]),
    ("stakeholder", &["StakeholderProfile"]),
];

/// Find every `pub struct X` in a Rust source file that is
/// immediately preceded (within 8 lines) by a
/// `schemars(deny_unknown_fields)` attribute.
///
/// Returns the set of such struct names. Helper structs lacking the
/// deny-unknown-fields marker are ignored — they are not doc-shaped
/// and don't need registration.
fn find_doc_structs(file_path: &std::path::Path) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(file_path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut out = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("pub struct ") else {
            continue;
        };
        // Look back up to 8 lines for `deny_unknown_fields`.
        let start = idx.saturating_sub(8);
        let block: &[&str] = &lines[start..idx];
        if !block.iter().any(|l| l.contains("deny_unknown_fields")) {
            continue;
        }
        // Strip the struct body / generics. `rest` looks like
        // `Name { ... }` or `Name<T> { ... }` or `Name;`.
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            out.push(name);
        }
    }
    out
}

// Use the typed declarations directly. A matching name imported into the
// validator no longer masks an unregistered struct in a different module.
macro_rules! register_roots {
    ($(($slug:literal, $module:ident::$model:ident, $($metadata:tt)*)),+ $(,)?) => {
        const ROOT_MODELS: &[(&str, &str)] = &[$(
            (stringify!($module), stringify!($model)),
        )+];
    };
}

include!("../src/roots/registry.rs");

#[test]
fn every_doc_struct_is_registered_or_allowlisted() {
    let registered: std::collections::HashSet<_> = ROOT_MODELS.iter().copied().collect();
    assert_eq!(
        registered.len(),
        ROOTS.len(),
        "each root requires its own model"
    );

    // Build map of embedded doc allowlist for O(1) lookup.
    let mut embedded_map: std::collections::HashMap<&str, std::collections::HashSet<&str>> =
        std::collections::HashMap::new();
    for (file_stem, structs) in EMBEDDED_DOC_TYPES {
        let entry: std::collections::HashSet<&str> = structs.iter().copied().collect();
        embedded_map.insert(file_stem, entry);
    }

    let src = src_dir();
    let mut violations: Vec<String> = Vec::new();
    let mut total_doc_structs = 0usize;

    for entry in std::fs::read_dir(&src).expect("read src dir") {
        let entry = entry.expect("read dir entry");
        let path = entry.path();
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        if path.is_dir() {
            continue;
        }
        if !file_name.ends_with(".rs") || file_name == "lib.rs" || file_name == "roots.rs" {
            continue;
        }
        let stem = file_name.trim_end_matches(".rs");
        let doc_structs = find_doc_structs(&path);
        if doc_structs.is_empty() {
            continue;
        }
        total_doc_structs += doc_structs.len();

        let allowlist = embedded_map.get(stem);
        for struct_name in &doc_structs {
            let in_registered = registered.contains(&(stem, struct_name.as_str()));
            let in_allowlist = allowlist.is_some_and(|set| set.contains(struct_name.as_str()));
            if !in_registered && !in_allowlist {
                violations.push(format!(
                    "  - `{}` (file `{}`): defines `pub struct {} {{ ... }}` with \
                     `schemars(deny_unknown_fields)` but is neither registered in the root \
                     registry nor in the \
                     `EMBEDDED_DOC_TYPES` allowlist for file stem `{}` in tests/registry_drift.rs.",
                    struct_name, file_name, struct_name, stem,
                ));
            }
        }
    }

    assert!(
        total_doc_structs > 150,
        "expected >150 doc-shaped structs across corpospec-types/src/, found {total_doc_structs} — \
         find_doc_structs detector may have regressed"
    );

    if !violations.is_empty() {
        panic!(
            "Drift gate v2: doc-shaped struct(s) in corpospec-types/src/ have no registration. \
             For each, either:\n\
             - register the type in `src/roots/registry.rs`, OR\n\
             - add the struct name to `EMBEDDED_DOC_TYPES` for its file stem in \
               `tests/registry_drift.rs` (with a justification).\n\n\
             Violations:\n{}",
            violations.join("\n"),
        );
    }
}

#[test]
fn embedded_doc_types_keys_are_unique() {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    for (stem, _) in EMBEDDED_DOC_TYPES {
        assert!(
            seen.insert(*stem),
            "duplicate file stem `{stem}` in EMBEDDED_DOC_TYPES"
        );
    }
}
