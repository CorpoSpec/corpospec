use std::path::PathBuf;

use corpospec_types::brand::*;
use corpospec_types::entity::Entity;
use corpospec_types::equity::{Stakeholder, StockClass};
use corpospec_types::financial::{BankAccountRegistry, FinancialModel};
use corpospec_types::governance::{Bdr, Board, Okr, Resolution};
use corpospec_types::jurisdiction::JurisdictionProfileDe;
use corpospec_types::legal::{Contract, SecurityControl};
use corpospec_types::manifest::Manifest;
use corpospec_types::market::{
    Campaign, Competitor, GtmStrategy, Icp, MarketSizing, ServicesPricing,
};
use corpospec_types::metrics::MetricDefinition;
use corpospec_types::people::{OrgStructure, Person, Role};
use corpospec_types::product::Product;

fn examples_dir() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
}

fn example() -> PathBuf {
    std::env::var_os("CORPOSPEC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| examples_dir().join("acme"))
}

/// Deserialize a YAML file into T, serialize back, deserialize again, assert equal.
fn roundtrip<T>(path: &std::path::Path)
where
    T: serde::de::DeserializeOwned + serde::Serialize + PartialEq + std::fmt::Debug,
{
    let content = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
    let first: T = serde_yaml::from_str(&content)
        .unwrap_or_else(|e| panic!("Failed to deserialize {}: {}", path.display(), e));
    let yaml = serde_yaml::to_string(&first)
        .unwrap_or_else(|e| panic!("Failed to serialize {}: {}", path.display(), e));
    let second: T = serde_yaml::from_str(&yaml)
        .unwrap_or_else(|e| panic!("Failed to re-deserialize {}: {}", path.display(), e));
    assert_eq!(first, second, "Roundtrip failed for {}", path.display());
}

/// Roundtrip all YAML files matching a glob pattern. Returns number of files tested.
fn roundtrip_glob<T>(pattern: &str) -> usize
where
    T: serde::de::DeserializeOwned + serde::Serialize + PartialEq + std::fmt::Debug,
{
    let full_pattern = format!(
        "{}/{}",
        glob::Pattern::escape(&example().to_string_lossy()),
        pattern
    );
    let paths: Vec<_> = glob::glob(&full_pattern)
        .unwrap_or_else(|e| panic!("Invalid glob pattern {}: {}", full_pattern, e))
        .map(Result::unwrap)
        .collect();
    for path in &paths {
        roundtrip::<T>(path);
    }
    paths.len()
}

/// Roundtrip a single file if it exists.
fn roundtrip_if_exists<T>(path: &std::path::Path) -> bool
where
    T: serde::de::DeserializeOwned + serde::Serialize + PartialEq + std::fmt::Debug,
{
    if path.exists() {
        roundtrip::<T>(path);
        true
    } else {
        false
    }
}

#[test]
fn manifest() {
    roundtrip::<Manifest>(&example().join("manifest.yaml"));
}

#[test]
fn entities() {
    let count = roundtrip_glob::<Entity>("entity/*.yaml");
    assert!(count > 0, "No entity YAML files found");
}

#[test]
fn jurisdiction_de() {
    roundtrip_if_exists::<JurisdictionProfileDe>(&example().join("entity/jurisdiction/de.yaml"));
}

#[test]
fn stock_classes() {
    let count = roundtrip_glob::<StockClass>("entity/equity/stock-classes/*.yaml");
    assert!(count > 0, "No stock class YAML files found");
}

#[test]
fn stakeholders() {
    let count = roundtrip_glob::<Stakeholder>("entity/equity/stakeholders/*.yaml");
    assert!(count > 0, "No stakeholder YAML files found");
}

#[test]
fn financial_models() {
    roundtrip_if_exists::<FinancialModel>(&example().join("financials/model.yaml"));
    roundtrip_glob::<FinancialModel>("financials/actuals/*.yaml");
    roundtrip_glob::<FinancialModel>("financials/forecasts/*.yaml");
}

#[test]
fn bank_accounts() {
    roundtrip_if_exists::<BankAccountRegistry>(&example().join("financials/bank-accounts.yaml"));
}

#[test]
fn people() {
    let count = roundtrip_glob::<Person>("people/team/*.yaml");
    assert!(count > 0, "No person YAML files found");
}

#[test]
fn roles() {
    let count = roundtrip_glob::<Role>("people/roles/*.yaml");
    assert!(count > 0, "No role YAML files found");
}

#[test]
fn org_structure() {
    roundtrip::<OrgStructure>(&example().join("people/org.yaml"));
}

#[test]
fn products() {
    let root = example();
    let mut count = 0;
    for file in yaml_files(&root.join("product")) {
        let path = relative_slug_path(&root, &file);
        if corpospec_types::root_for_path(&path).is_some_and(|r| r.slug == "product") {
            roundtrip::<Product>(&file);
            count += 1;
        }
    }
    assert!(count > 0, "No product YAML files found");
}

#[test]
fn market_sizing() {
    roundtrip::<MarketSizing>(&example().join("market/tam-sam-som.yaml"));
}

#[test]
fn gtm_strategy() {
    roundtrip::<GtmStrategy>(&example().join("market/gtm-strategy.yaml"));
}

#[test]
fn campaigns() {
    let count = roundtrip_glob::<Campaign>("market/campaigns/*.yaml");
    assert!(count > 0, "No campaign YAML files found");
}

#[test]
fn competitors() {
    let count = roundtrip_glob::<Competitor>("market/competitors/*.yaml");
    assert!(count > 0, "No competitor YAML files found");
}

#[test]
fn icps() {
    let count = roundtrip_glob::<Icp>("market/icp/*.yaml");
    assert!(count > 0, "No ICP YAML files found");
}

#[test]
fn services_pricing() {
    roundtrip::<ServicesPricing>(&example().join("market/services-pricing.yaml"));
}

#[test]
fn metrics() {
    let count = roundtrip_glob::<MetricDefinition>("metrics/definitions/*.yaml");
    assert!(count > 0, "No metric definition YAML files found");
}

#[test]
fn bdr_frontmatter() {
    let pattern = format!(
        "{}/governance/decisions/*.md",
        glob::Pattern::escape(&example().to_string_lossy())
    );
    let paths: Vec<_> = glob::glob(&pattern).unwrap().map(Result::unwrap).collect();
    assert!(!paths.is_empty(), "No BDR files found");
    for path in paths {
        let content = std::fs::read_to_string(&path).unwrap();
        // Extract YAML frontmatter between --- delimiters
        let parts: Vec<&str> = content.splitn(3, "---").collect();
        assert_eq!(parts.len(), 3, "Missing frontmatter at {}", path.display());
        let frontmatter = parts[1].trim();
        let first: Bdr = serde_yaml::from_str(frontmatter)
            .unwrap_or_else(|e| panic!("Failed to deserialize BDR {}: {}", path.display(), e));
        let yaml = serde_yaml::to_string(&first).unwrap();
        let second: Bdr = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(first, second, "Roundtrip failed for {}", path.display());
    }
}

#[test]
fn okrs() {
    let count = roundtrip_glob::<Okr>("governance/strategy/okrs/*.yaml");
    assert!(count > 0, "No OKR YAML files found");
}

#[test]
fn board() {
    roundtrip::<Board>(&example().join("governance/board/members.yaml"));
}

#[test]
fn resolutions() {
    roundtrip_glob::<Resolution>("governance/resolutions/*.yaml");
}

#[test]
fn contracts() {
    roundtrip_glob::<Contract>("legal/contracts/*.yaml");
}

#[test]
fn security_controls() {
    roundtrip_glob::<SecurityControl>("legal/controls/*.yaml");
}

fn roundtrip_integrations(root: &std::path::Path) -> std::collections::BTreeSet<&'static str> {
    // Integration definitions, bindings and runs have separate document types.
    let mut seen = std::collections::BTreeSet::new();
    for file in yaml_files(&root.join("integrations")) {
        let path = relative_slug_path(root, &file);
        let Some(spec) = corpospec_types::root_for_path(&path) else {
            roundtrip::<serde_yaml::Value>(&file);
            continue;
        };
        let slug = spec.slug;
        let (_, roundtrip) = dispatch::DISPATCH
            .iter()
            .find(|(name, _)| *name == slug)
            .unwrap();
        roundtrip(&file);
        seen.insert(slug);
    }
    seen
}

#[test]
fn integrations() {
    roundtrip_integrations(&example());
}

#[test]
fn acme_integrations_cover_all_three_kinds() {
    let seen = roundtrip_integrations(&examples_dir().join("acme"));
    for slug in ["integration", "integration-binding", "integration-run"] {
        assert!(seen.contains(slug), "Missing {slug} example");
    }
}

#[test]
fn brand_foundation() {
    roundtrip::<BrandFoundation>(&example().join("brand/foundation.yaml"));
}

#[test]
fn brand_colors() {
    roundtrip::<BrandColors>(&example().join("brand/colors.yaml"));
}

#[test]
fn brand_typography() {
    roundtrip::<BrandTypography>(&example().join("brand/typography.yaml"));
}

#[test]
fn brand_logo() {
    roundtrip::<BrandLogo>(&example().join("brand/logo.yaml"));
}

#[test]
fn brand_voice() {
    roundtrip::<BrandVoice>(&example().join("brand/voice.yaml"));
}

#[test]
fn brand_architecture() {
    roundtrip::<BrandArchitecture>(&example().join("brand/architecture.yaml"));
}

// ─────────────────────────────────────────────────────────────────────
// Data-driven roundtrip — every YAML document in a real `.corpospec/`
// tree, dispatched through the `ROOTS` registry.
//
// The per-path tests above pin a hand-picked set of well-known files.
// This section is the general gate: it walks EVERY `*.yaml` under the
// corpospec tree, resolves the owning root document type via
// `corpospec_types::root_for_path`, and roundtrips the file through
// that type. A document whose shape drifts from its Rust type fails
// here even when nobody remembered to write a bespoke test for it, and
// a document that no root claims fails as unclaimed.
// ─────────────────────────────────────────────────────────────────────

// Compile a real typed YAML roundtrip for every registered model.
mod dispatch {
    use super::roundtrip;

    type RoundtripFn = fn(&std::path::Path);
    macro_rules! register_roots {
        ($(($slug:literal, $module:ident::$model:ident, $($metadata:tt)*)),+ $(,)?) => {
            pub const DISPATCH: &[(&str, RoundtripFn)] = &[$(
                ($slug, roundtrip::<corpospec_types::$module::$model>),
            )+];
        };
    }

    include!("../src/roots/registry.rs");
}

/// Every `*.yaml` file below `root`, sorted for deterministic failure output.
fn yaml_files(root: &std::path::Path) -> Vec<PathBuf> {
    let pattern = format!(
        "{}/**/*.yaml",
        glob::Pattern::escape(&root.to_string_lossy())
    );
    let mut paths: Vec<PathBuf> = glob::glob(&pattern)
        .unwrap_or_else(|e| panic!("Invalid glob pattern {}: {}", pattern, e))
        .map(Result::unwrap)
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    paths
}

/// Slash-separated path of `file` relative to `root` — the shape
/// `root_for_path` expects.
fn relative_slug_path(root: &std::path::Path, file: &std::path::Path) -> String {
    file.strip_prefix(root)
        .expect("glob result is below the walked root")
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Roundtrip every YAML document below `root` through the type its
/// registered root declares.
///
/// Returns `(documents_roundtripped, paths_no_root_claims)`.
fn roundtrip_tree(root: &std::path::Path) -> (usize, Vec<String>) {
    let mut roundtripped = 0usize;
    let mut unclaimed = Vec::new();
    for file in yaml_files(root) {
        let relative = relative_slug_path(root, &file);
        let Some(spec) = corpospec_types::root_for_path(&relative) else {
            // Extension documents still need to survive a YAML roundtrip.
            roundtrip::<serde_yaml::Value>(&file);
            unclaimed.push(relative);
            continue;
        };
        let entry = dispatch::DISPATCH
            .iter()
            .find(|(slug, _)| *slug == spec.slug)
            .unwrap_or_else(|| {
                panic!(
                    "root '{}' claims {} but has no entry in the roundtrip DISPATCH table — \
                     add one in tests/roundtrip.rs",
                    spec.slug, relative
                )
            });
        (entry.1)(&file);
        roundtripped += 1;
    }
    (roundtripped, unclaimed)
}

/// Every registered root has one typed decoder. Pending roots are never
/// selected by root_for_path, but compile alongside published ones.
#[test]
fn every_registered_root_has_a_roundtrip_entry() {
    let slugs = dispatch::DISPATCH.iter().map(|(slug, _)| *slug);
    assert!(
        corpospec_types::ROOTS
            .iter()
            .map(|root| root.slug)
            .eq(slugs)
    );
}

/// Exercise every public example, including cross-pillar references.
#[test]
fn every_example_company_yaml_document_roundtrips() {
    let root = examples_dir();
    for (company, minimum, extensions) in [
        ("acme", 413, 38),
        ("creator-acme", 68, 0),
        ("fieldwork", 52, 0),
        ("forge", 75, 0),
        ("relay", 42, 0),
        ("roastery", 54, 0),
        ("studio", 47, 0),
        ("swim", 62, 0),
    ] {
        let path = root.join(company);
        assert!(path.join("manifest.yaml").is_file(), "{company} is missing");
        let (count, unclaimed) = roundtrip_tree(&path);
        assert!(
            count >= minimum,
            "Only {count} typed documents in {company}"
        );
        assert_eq!(
            unclaimed.len(),
            extensions,
            "Review extension paths for {company}: {unclaimed:?}"
        );
    }
}

/// A downstream checkout can exercise its own documents in addition to
/// the public fixtures. The allowlist must match exactly, even after a
/// previously unregistered type gains a schema.
#[test]
fn downstream_documents_match_the_registry() {
    let Some(dir) = std::env::var_os("CORPOSPEC_DIR") else {
        assert!(
            std::env::var_os("CORPOSPEC_UNCLAIMED_FILE").is_none(),
            "CORPOSPEC_UNCLAIMED_FILE requires CORPOSPEC_DIR"
        );
        return;
    };
    let dir = PathBuf::from(dir);
    let allowed = std::env::var_os("CORPOSPEC_UNCLAIMED_FILE")
        .map(|file| std::fs::read_to_string(file).expect("read CORPOSPEC_UNCLAIMED_FILE"))
        .unwrap_or_default();
    let mut expected = allowed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>();
    expected.sort_unstable();
    let (typed, unclaimed) = roundtrip_tree(&dir);
    assert!(
        typed > 100,
        "Only {typed} typed documents in {}",
        dir.display()
    );
    assert_eq!(unclaimed, expected, "Review the unregistered paths");
}

/// Guard: `serde_json::Value` must not appear in corpospec-types source files
/// except in explicitly allowed locations. This prevents untyped catch-all
/// fields from being reintroduced without justification.
///
/// Allowed locations:
/// - `common.rs`: the `Custom` type alias (legacy, being phased out)
/// - `financial.rs`: typed custom extension structs where fields accept
///   heterogeneous values (e.g. rates as string or number, component maps)
/// - `server.rs`: typed forecast custom structs where per-month expense
///   breakdowns, metric projections, and financing structures vary per quarter
#[test]
fn no_untyped_serde_json_value() {
    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();

    // Files where serde_json::Value is permitted in typed custom extension
    // structs. These use Value only for fields that genuinely vary in shape
    // (ad-hoc month keys, heterogeneous rate formats, varying expense lines).
    let allowed_files: &[&str] = &[
        "common.rs",
        "entity.rs",
        "equity.rs",
        "financial.rs",
        "integration.rs",
        "market.rs",
        "people.rs",
        "product.rs",
        "server.rs",
    ];

    for entry in std::fs::read_dir(&src_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        let filename = path.file_name().unwrap().to_string_lossy().to_string();

        // Skip files where serde_json::Value is permitted
        if allowed_files.contains(&filename.as_str()) {
            continue;
        }

        let content = std::fs::read_to_string(&path).unwrap();

        // Split at #[cfg(test)] — only scan production code.
        let production_code = match content.find("#[cfg(test)]") {
            Some(pos) => &content[..pos],
            None => &content,
        };

        for (line_no, line) in production_code.lines().enumerate() {
            if !line.contains("serde_json::Value") && !line.contains("serde_json::value::Value") {
                continue;
            }
            violations.push(format!("{}:{}: {}", filename, line_no + 1, line.trim()));
        }
    }

    assert!(
        violations.is_empty(),
        "Found serde_json::Value in corpospec-types source (outside allowed files):\n{}",
        violations.join("\n")
    );
}
