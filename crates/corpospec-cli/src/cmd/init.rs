use std::path::Path;

use anyhow::{Context, Result, bail};
use colored::Colorize;
use corpospec_types::common::{
    IsoCountry, IsoCurrency, IsoDate, PathRef, Pillar, Semver, StatusActive,
    expected_currency_for_jurisdiction,
};
use corpospec_types::entity::{Entity, EntityType};
use corpospec_types::ids::CompanyId;
use corpospec_types::manifest::Manifest;

/// CorpoSpec specification version a freshly-initialised repository targets.
/// Derived from the compiled workspace version (`version.workspace = true`) so
/// the release `version.mjs` bump carries it forward automatically — a literal
/// here would go stale at the next release and trip Layer 4's
/// `DeclaredBehindMinor` check on every freshly-`init`-ed repo. The validator
/// keys schema selection off this string; `CARGO_PKG_VERSION` is always SemVer.
const INITIAL_CORPOSPEC_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Independent content-shape version for a brand-new repository.
const INITIAL_SCHEMA_VERSION: &str = "0.1.0";

/// Initial functional currency. Edit the entity record to change it.
const DEFAULT_FUNCTIONAL_CURRENCY: &str = "EUR";

pub fn run(path: &Path, company_id: &str, jurisdiction: &str) -> Result<()> {
    let corpospec_dir = path.join(".corpospec");

    if corpospec_dir.exists() {
        bail!(".corpospec/ already exists at {}", corpospec_dir.display());
    }

    // Check filename and identity before writing any part of the tree.
    if company_id.len() > 128
        || company_id.split(['-', '_']).any(|token| {
            token.is_empty()
                || !token
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
    {
        bail!(
            "Use a company ID of up to 128 lowercase letters and digits, separated by single hyphens or underscores."
        );
    }
    if jurisdiction.len() != 2 || !jurisdiction.bytes().all(|b| b.is_ascii_alphabetic()) {
        bail!("Use a two-letter jurisdiction code.");
    }
    std::fs::create_dir_all(path)?;
    std::fs::create_dir(&corpospec_dir).context("Cannot create a new .corpospec directory")?;

    // Create directory structure. The shape mirrors `corpospec_types::ROOTS`
    // so a freshly-initialized repo passes Layer-7 completeness checks for
    // the four pillars (privacy, operations, knowledge,
    // sustainability) without an additional bootstrap step. Each pillar
    // directory will be populated incrementally; the loaders in
    // corpospec-report tolerate empty subdirs.
    let dirs = [
        // Core (always required).
        "entity",
        "financials",
        "people/team",
        "people/roles",
        "product",
        "market",
        "metrics/definitions",
        "governance/decisions",
        "governance/strategy/okrs",
        "legal/contracts/agreements",
        "legal/policies",
        "integrations/sources",
        "brand",
        // Privacy & data-protection records.
        "privacy/processing-records",
        "privacy/dpias",
        "privacy/subject-requests",
        "privacy/consents",
        "privacy/dpas",
        "privacy/subprocessors",
        "privacy/retention-schedules",
        // Operations.
        "operations/services",
        "operations/slas",
        "operations/sops",
        "operations/runbooks",
        "operations/processes",
        "operations/incidents",
        "operations/change-requests",
        "operations/releases",
        "operations/api_endpoints",
        "operations/feature-flags",
        // Knowledge.
        "knowledge/artefacts",
        "knowledge/meetings",
        // Sustainability.
        "sustainability/emissions-inventories",
        "sustainability/disclosures",
        "sustainability/supply-chain-due-diligence",
    ];

    for dir in &dirs {
        std::fs::create_dir_all(corpospec_dir.join(dir))
            .with_context(|| format!("creating {}", dir))?;
    }

    // Serialize real `Manifest` / `Entity` values rather than hand-written
    // YAML literals. The stub then cannot drift from the canonical types:
    // any field rename or required-field addition is a compile error here,
    // and a freshly-initialised repo always round-trips through the loaders.
    let manifest = Manifest {
        corpospec_version: Semver(INITIAL_CORPOSPEC_VERSION.to_string()),
        company_id: CompanyId::new(company_id),
        lei: None,
        created: IsoDate(today_iso()),
        schema_version: Semver(INITIAL_SCHEMA_VERSION.to_string()),
        pillars: declared_pillars(),
        operating_model: None,
        connected_repos: Vec::new(),
    };
    let manifest_yaml = serde_yaml::to_string(&manifest).context("serializing manifest.yaml")?;
    std::fs::write(corpospec_dir.join("manifest.yaml"), manifest_yaml)
        .context("writing manifest.yaml")?;

    // Use the canonical singleton so schema paths, validation and
    // completeness agree on a fresh checkout. The company slug lives in
    // the manifest. The entity ID is its repository-relative path.
    // Derive the functional currency from the jurisdiction so a freshly
    // `init`-ed repo passes Layer-4's jurisdiction/currency consistency check
    // out of the box (`--jurisdiction us` → USD, not the EUR default).
    // Jurisdictions outside the mapped set fall back to the default, which is
    // a legitimate multi-currency case the founder edits afterwards.
    let functional_currency = expected_currency_for_jurisdiction(&jurisdiction.to_uppercase())
        .unwrap_or(DEFAULT_FUNCTIONAL_CURRENCY);
    let entity = Entity {
        id: PathRef("entity/company".into()),
        entity_type: EntityType::Corporation,
        entity_class: None,
        business_type: None,
        legal_name: company_id.to_string(),
        trade_name: None,
        lei: None,
        legal_form: None,
        jurisdiction: IsoCountry(jurisdiction.to_uppercase()),
        functional_currency: IsoCurrency(functional_currency.to_string()),
        registration_number: None,
        registration_authority: None,
        date_of_incorporation: None,
        company_purpose: None,
        registered_seat: None,
        tax_ids: Vec::new(),
        address: None,
        founders: Vec::new(),
        parent_organization: None,
        subsidiaries: Vec::new(),
        url: None,
        contact: None,
        number_of_employees: None,
        status: StatusActive::PreIncorporation,
        custom: None,
    };
    let entity_yaml = serde_yaml::to_string(&entity).context("serializing entity stub")?;
    std::fs::write(corpospec_dir.join("entity/company.yaml"), entity_yaml)
        .context("writing entity file")?;

    println!(
        "{} Initialized .corpospec/ at {}",
        "ok".green().bold(),
        corpospec_dir.display()
    );
    println!("  Created {} directories.", dirs.len());
    println!(
        "  Next, review entity/company.yaml and run corpospec validate, then corpospec lifecycle from the repository root."
    );

    Ok(())
}

/// Today's date (UTC) in ISO 8601 (`YYYY-MM-DD`).
///
/// Computed from the wall clock without pulling a date crate into the CLI —
/// the days-since-epoch are converted to a civil date with Howard Hinnant's
/// `civil_from_days` algorithm (public domain). A clock before the Unix epoch
/// is not a real-world `init` scenario, so a pre-epoch clock saturates to the
/// epoch date rather than panicking.
fn today_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Convert days since 1970-01-01 to a `(year, month, day)` civil date.
/// Howard Hinnant's algorithm (<https://howardhinnant.github.io/date_algorithms.html>),
/// valid for the full range of `i64` day counts.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day)
}

/// The pillar set a new repository declares up-front. Declaring every pillar
/// gives the founder a complete coverage map from day one; an empty pillar
/// directory is a Layer-7 hint, not an error. Lists the canonical pillars
/// except `Creator`, which is optional. Keep this list in sync with `Pillar`.
fn declared_pillars() -> Vec<Pillar> {
    vec![
        Pillar::Entity,
        Pillar::Financials,
        Pillar::Metrics,
        Pillar::Product,
        Pillar::Market,
        Pillar::People,
        Pillar::Legal,
        Pillar::Governance,
        Pillar::Integrations,
        Pillar::Brand,
        Pillar::Privacy,
        Pillar::Operations,
        Pillar::Knowledge,
        Pillar::Sustainability,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use corpospec_report::loader::load_company_data;
    use corpospec_validate::runner::{Cli, Command, InsightFilter, run};

    #[test]
    fn init_writes_loadable_and_valid_corpospec() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        run_init_or_panic(root, "acme", "de");

        // The loader must ingest the freshly-initialised repo.
        let corpospec = root.join(".corpospec");
        let data = load_company_data(&corpospec)
            .expect("freshly init-ed .corpospec must load via load_company_data");
        assert_eq!(data.manifest.company_id.as_str(), "acme");
        assert_eq!(data.entities.len(), 1);
        assert_eq!(data.entities[0].id.0, "entity/company");
        assert_eq!(data.entities[0].status, StatusActive::PreIncorporation);

        // The validator must pass every layer against the stub.
        let cli = Cli {
            command: Some(Command::Validate {
                root: root.to_path_buf(),
                layer: None,
                corpospec_dir: ".corpospec".to_string(),
                insights: InsightFilter::All,
            }),
        };
        let ok = run(&cli).expect("validation must not error");
        assert!(ok, "freshly init-ed .corpospec must validate");
    }

    #[test]
    fn init_refuses_to_clobber_existing_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".corpospec")).unwrap();

        let err = super::run(root, "acme", "de").expect_err("must refuse existing .corpospec");
        assert!(err.to_string().contains("already exists"));
    }

    #[test]
    fn init_derives_functional_currency_from_jurisdiction() {
        // `--jurisdiction us` must derive USD, not the EUR default, so a
        // freshly-init-ed US repo passes Layer-4's jurisdiction/currency
        // consistency check instead of tripping it on the first validate.
        let tmp = tempfile::tempdir().unwrap();
        run_init_or_panic(tmp.path(), "acme-us", "us");
        let data = load_company_data(&tmp.path().join(".corpospec"))
            .expect("freshly init-ed .corpospec must load");
        assert_eq!(data.entities[0].jurisdiction.0, "US");
        assert_eq!(
            data.entities[0].functional_currency.0, "USD",
            "functional currency must be derived from the jurisdiction, not hardcoded EUR"
        );

        // A jurisdiction outside the mapped set is a legitimate multi-currency
        // case → fall back to the default rather than guessing.
        let tmp2 = tempfile::tempdir().unwrap();
        run_init_or_panic(tmp2.path(), "acme-jp", "jp");
        let data2 = load_company_data(&tmp2.path().join(".corpospec")).unwrap();
        assert_eq!(data2.entities[0].functional_currency.0, "EUR");
    }

    fn run_init_or_panic(root: &Path, company_id: &str, jurisdiction: &str) {
        super::run(root, company_id, jurisdiction).expect("init must succeed");
    }
}
