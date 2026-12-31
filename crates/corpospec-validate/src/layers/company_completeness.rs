//! Layer 7: Company completeness.
//!
//! Produces advisory insights (never errors) across three scopes:
//! 1. Pillar presence — cross-references `manifest.yaml` and filesystem.
//! 2. File presence — static registry of expected files per pillar.
//! 3. Field presence — static registry of expected fields within files.
//!
//! The static registries live in this file because they are
//! Layer-7-only metadata and would otherwise need to be imported by
//! `mod.rs` solely to be re-exported here.

use crate::collect::data_glob;
use corpospec_types::Pillar;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::runner::{Insight, InsightCategory, InsightFilter, InsightSeverity};

/// Static registry of expected files per pillar.
struct ExpectedFile {
    path: &'static str,
    pillar: &'static str,
    severity: InsightSeverity,
    reason: &'static str,
    /// If true, path is treated as a glob pattern (check for at least one match).
    is_glob: bool,
}

const EXPECTED_FILES: &[ExpectedFile] = &[
    // entity
    ExpectedFile {
        path: "entity/company.yaml",
        pillar: "entity",
        severity: InsightSeverity::Suggestion,
        reason: "Foundational record for all references, reports, and legal filings.",
        is_glob: false,
    },
    // financials
    ExpectedFile {
        path: "financials/model.yaml",
        pillar: "financials",
        severity: InsightSeverity::Suggestion,
        reason: "Enables runway calculation, burn rate analysis, and investor reporting.",
        is_glob: false,
    },
    ExpectedFile {
        path: "financials/bank-accounts.yaml",
        pillar: "financials",
        severity: InsightSeverity::Hint,
        reason: "Tracks bank accounts for cash management and reconciliation.",
        is_glob: false,
    },
    // market
    ExpectedFile {
        path: "market/tam-sam-som.yaml",
        pillar: "market",
        severity: InsightSeverity::Suggestion,
        reason: "Required for investor-grade market sizing analysis.",
        is_glob: false,
    },
    ExpectedFile {
        path: "market/gtm-strategy.yaml",
        pillar: "market",
        severity: InsightSeverity::Info,
        reason: "Defines go-to-market approach for sales and marketing planning.",
        is_glob: false,
    },
    ExpectedFile {
        path: "market/competitors/*.yaml",
        pillar: "market",
        severity: InsightSeverity::Info,
        reason: "Competitive landscape analysis for positioning and differentiation.",
        is_glob: true,
    },
    // people
    ExpectedFile {
        path: "people/org.yaml",
        pillar: "people",
        severity: InsightSeverity::Info,
        reason: "Maps reporting lines and enables headcount planning.",
        is_glob: false,
    },
    ExpectedFile {
        path: "people/team/*.yaml",
        pillar: "people",
        severity: InsightSeverity::Suggestion,
        reason: "Team member records enable role tracking and organizational analysis.",
        is_glob: true,
    },
    // brand
    ExpectedFile {
        path: "brand/foundation.yaml",
        pillar: "brand",
        severity: InsightSeverity::Info,
        reason: "Captures mission, vision, and values for brand consistency.",
        is_glob: false,
    },
    ExpectedFile {
        path: "brand/voice.yaml",
        pillar: "brand",
        severity: InsightSeverity::Hint,
        reason: "Defines communication style and terminology guidelines.",
        is_glob: false,
    },
    // governance
    ExpectedFile {
        path: "governance/risk/*.yaml",
        pillar: "governance",
        severity: InsightSeverity::Info,
        reason: "Risk tracking for SOC 2 and ISO 27001 compliance readiness.",
        is_glob: true,
    },
    ExpectedFile {
        path: "governance/strategy/okrs/*.yaml",
        pillar: "governance",
        severity: InsightSeverity::Info,
        reason: "OKR tracking for strategic alignment and progress measurement.",
        is_glob: true,
    },
    // legal
    ExpectedFile {
        path: "legal/policies/*.yaml",
        pillar: "legal",
        severity: InsightSeverity::Hint,
        reason: "Documents company rules and compliance posture.",
        is_glob: true,
    },
    ExpectedFile {
        path: "legal/contracts/agreements/*.yaml",
        pillar: "legal",
        severity: InsightSeverity::Hint,
        reason: "Contract tracking for legal obligation management.",
        is_glob: true,
    },
    // product
    ExpectedFile {
        path: "product/*.yaml",
        pillar: "product",
        severity: InsightSeverity::Info,
        reason: "Product definition enables feature tracking and roadmap planning.",
        is_glob: true,
    },
    // metrics
    ExpectedFile {
        path: "metrics/definitions/*.yaml",
        pillar: "metrics",
        severity: InsightSeverity::Info,
        reason: "KPI definitions enable data-driven decision tracking.",
        is_glob: true,
    },
    // Channel-oriented suggestions. An outlet may operate independently
    // of video distribution and monetisation.
    ExpectedFile {
        path: "creator/channels/*.yaml",
        pillar: "creator",
        severity: InsightSeverity::Suggestion,
        reason: "At least one channel anchors the creator-business audience model.",
        is_glob: true,
    },
    ExpectedFile {
        path: "creator/revenue-streams/*.yaml",
        pillar: "creator",
        severity: InsightSeverity::Suggestion,
        reason: "At least one revenue stream is required to model creator-business monetisation.",
        is_glob: true,
    },
    ExpectedFile {
        path: "creator/audience-snapshots/*.yaml",
        pillar: "creator",
        severity: InsightSeverity::Hint,
        reason: "Daily audience snapshots populate growth curves and demographic insights.",
        is_glob: true,
    },
    ExpectedFile {
        path: "creator/videos/*.yaml",
        pillar: "creator",
        severity: InsightSeverity::Hint,
        reason: "Video records ground content-series planning and sponsorship cross-checks.",
        is_glob: true,
    },
];

/// Static registry of expected fields within existing files.
struct ExpectedField {
    schema: &'static str,
    field: &'static str,
    severity: InsightSeverity,
    reason: &'static str,
}

const EXPECTED_FIELDS: &[ExpectedField] = &[
    // entity
    ExpectedField {
        schema: "entity",
        field: "/date_of_incorporation",
        severity: InsightSeverity::Suggestion,
        reason: "Referenced in legal filings, investor due diligence, and compliance checks.",
    },
    ExpectedField {
        schema: "entity",
        field: "/address",
        severity: InsightSeverity::Info,
        reason: "Required for legal documents and compliance reports.",
    },
    ExpectedField {
        schema: "entity",
        field: "/contact",
        severity: InsightSeverity::Info,
        reason: "Contact information appears in official communications.",
    },
    ExpectedField {
        schema: "entity",
        field: "/number_of_employees",
        severity: InsightSeverity::Hint,
        reason: "Headcount tracking for reporting and workforce planning.",
    },
    // financial-model
    ExpectedField {
        schema: "financial-model",
        field: "/balance_sheet",
        severity: InsightSeverity::Suggestion,
        reason: "Enables asset/liability tracking and accounting equation verification.",
    },
    ExpectedField {
        schema: "financial-model",
        field: "/cash_flow",
        severity: InsightSeverity::Suggestion,
        reason: "Cash position analysis and runway calculation.",
    },
    // person
    ExpectedField {
        schema: "person",
        field: "/start_date",
        severity: InsightSeverity::Info,
        reason: "Tenure calculation and timeline analysis.",
    },
    ExpectedField {
        schema: "person",
        field: "/bio",
        severity: InsightSeverity::Hint,
        reason: "Team profiles for external communications and about pages.",
    },
    // product
    ExpectedField {
        schema: "product",
        field: "/roadmap_phases",
        severity: InsightSeverity::Info,
        reason: "Product planning and timeline visibility.",
    },
    ExpectedField {
        schema: "product",
        field: "/localization",
        severity: InsightSeverity::Hint,
        reason: "Multi-language readiness for international markets.",
    },
    // market-sizing
    ExpectedField {
        schema: "market-sizing",
        field: "/description",
        severity: InsightSeverity::Info,
        reason: "Contextualizes TAM/SAM/SOM methodology and assumptions.",
    },
];

/// Contextual reason for each pillar when it is missing entirely.
fn pillar_hint_reason(pillar: &Pillar) -> &'static str {
    match pillar {
        Pillar::Entity => "Contains company identity, jurisdiction, and equity structure.",
        Pillar::Financials => "Tracks income, expenses, balance sheet, and cash flow.",
        Pillar::Metrics => "Defines KPIs and tracking for data-driven decisions.",
        Pillar::Product => "Documents product features, roadmap, and architecture.",
        Pillar::Market => "Captures market sizing, competitors, and go-to-market strategy.",
        Pillar::People => "Records team members, roles, and organizational structure.",
        Pillar::Legal => "Tracks contracts, policies, and regulatory compliance.",
        Pillar::Governance => "Manages decisions, OKRs, risk, and board governance.",
        Pillar::Integrations => "Tracks external tools and service integrations.",
        Pillar::Brand => "Defines brand identity, colors, typography, and voice.",
        Pillar::Creator => {
            "Models publications and outlets, channel measurements, sponsorships, revenue streams and digital products."
        }
        Pillar::Privacy => {
            "Models GDPR processing records, DPIAs, data-subject requests, consent records, DPAs, subprocessors, and retention schedules."
        }
        Pillar::Operations => {
            "Models SOPs, runbooks, service catalogue, SLAs, incidents, change requests, release records, process maps, API endpoints, and feature flags."
        }
        Pillar::Knowledge => {
            "Captures architecture artefacts, meeting records, and internal documentation that participates in PathRef resolution."
        }
        Pillar::Sustainability => {
            "Tracks emissions inventories, sustainability disclosures, and supply-chain due-diligence evidence."
        }
        // The Pillar enum is `#[non_exhaustive]` to allow future spec
        // versions to add variants without breaking downstream tools.
        // Any new variant added in `corpospec-types` after this match arm
        // was written falls through to a neutral placeholder hint rather
        // than panicking — the new variant's hint should be added in the
        // same PR that introduces it.
        _ => "Pillar declared by manifest; no contextual hint defined yet.",
    }
}

/// Layer 7: Company Completeness — identifies what is absent from a CorpoSpec repository.
///
/// Produces advisory insights (never errors). Three scopes:
/// 1. Pillar presence: cross-references `manifest.yaml` and filesystem against known pillars.
/// 2. File presence: checks expected files within active pillars.
/// 3. Field presence: checks expected fields within existing files.
pub fn layer7_company_completeness(
    parsed: &[(PathBuf, Value)],
    data_root: &Path,
    filter: InsightFilter,
) -> Vec<Insight> {
    if filter == InsightFilter::None {
        return vec![];
    }

    let mut insights = Vec::new();

    // Parse manifest.yaml to get declared pillars.
    let manifest_path = data_root.join("manifest.yaml");
    let declared_pillars: HashSet<String> = if manifest_path.is_file() {
        fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|content| serde_yaml::from_str::<Value>(&content).ok())
            .and_then(|v| v.get("pillars")?.as_array().cloned())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        HashSet::new()
    };

    // Scope 1: Pillar presence
    for pillar in Pillar::all() {
        let dir_name = pillar.directory();
        let pillar_dir = data_root.join(dir_name);
        let is_declared = declared_pillars.contains(dir_name);
        let dir_exists = pillar_dir.is_dir();

        if is_declared && dir_exists {
            // Check if directory has any YAML files
            let has_yaml = fs::read_dir(&pillar_dir)
                .map(|entries| {
                    entries.filter_map(|e| e.ok()).any(|e| {
                        e.path()
                            .extension()
                            .is_some_and(|ext| ext == "yaml" || ext == "yml")
                    })
                })
                .unwrap_or(false);
            // Also check subdirectories for YAML files
            let has_yaml_recursive = has_yaml || has_yaml_files_recursive(&pillar_dir);
            if !has_yaml_recursive {
                insights.push(Insight {
                    severity: InsightSeverity::Suggestion,
                    category: InsightCategory::Pillar,
                    path: format!("{}/", dir_name),
                    message: format!(
                        "[{}] Pillar declared in manifest but has no data files.",
                        dir_name
                    ),
                    reason: pillar_hint_reason(pillar).to_string(),
                });
            }
        } else if is_declared && !dir_exists {
            insights.push(Insight {
                severity: InsightSeverity::Suggestion,
                category: InsightCategory::Pillar,
                path: format!("{}/", dir_name),
                message: format!(
                    "[{}] Pillar declared in manifest but directory does not exist.",
                    dir_name
                ),
                reason: format!(
                    "Create {}/ with at least one YAML file. {}",
                    dir_name,
                    pillar_hint_reason(pillar)
                ),
            });
        } else if !is_declared && dir_exists {
            insights.push(Insight {
                severity: InsightSeverity::Info,
                category: InsightCategory::Pillar,
                path: format!("{}/", dir_name),
                message: format!(
                    "[{}] Directory exists but is not declared in manifest.yaml.",
                    dir_name
                ),
                reason:
                    "Declare this pillar in manifest.yaml so validators and tools recognize it."
                        .to_string(),
            });
        } else if !is_declared && !dir_exists {
            insights.push(Insight {
                severity: InsightSeverity::Hint,
                category: InsightCategory::Pillar,
                path: format!("{}/", dir_name),
                message: format!("[{}] Pillar not declared.", dir_name),
                reason: pillar_hint_reason(pillar).to_string(),
            });
        }
    }

    // Determine active pillars (declared or directory exists).
    let active_pillars: HashSet<String> = Pillar::all()
        .iter()
        .map(|p| p.directory().to_string())
        .filter(|dir_name| {
            declared_pillars.contains(dir_name.as_str()) || data_root.join(dir_name).is_dir()
        })
        .collect();

    // Scope 2: File presence
    let outlet_only = active_pillars.contains("creator")
        && has_yaml_files_recursive(&data_root.join("creator/outlets"))
        && !has_yaml_files_recursive(&data_root.join("creator/channels"));
    for ef in EXPECTED_FILES {
        if !active_pillars.contains(ef.pillar) || (outlet_only && ef.pillar == "creator") {
            continue;
        }

        let file_exists = if ef.is_glob {
            data_glob(data_root, ef.path)
                .map(|entries| entries.filter_map(|e| e.ok()).next().is_some())
                .unwrap_or(false)
        } else {
            data_root.join(ef.path).is_file()
        };

        if !file_exists {
            insights.push(Insight {
                severity: ef.severity,
                category: InsightCategory::File,
                path: ef.path.to_string(),
                message: format!("[{}] {} is missing.", ef.pillar, ef.path),
                reason: ef.reason.to_string(),
            });
        }
    }

    // Scope 3: Field presence — check expected fields in parsed YAML files.
    let layout = crate::schemas::InputLayout::for_company(parsed, data_root);
    for (file, value) in parsed {
        let relative = file
            .strip_prefix(data_root)
            .unwrap_or(file)
            .to_string_lossy()
            .to_string();

        let slug = match layout.schema(&relative, value) {
            Some(s) => s,
            None => continue,
        };

        for ef in EXPECTED_FIELDS {
            if ef.schema != slug {
                continue;
            }

            if value.pointer(ef.field).is_none() {
                insights.push(Insight {
                    severity: ef.severity,
                    category: InsightCategory::Field,
                    path: format!("{}:{}", relative, ef.field),
                    message: format!(
                        "[{}] {} missing field '{}'.",
                        slug,
                        relative,
                        ef.field.trim_start_matches('/')
                    ),
                    reason: ef.reason.to_string(),
                });
            }
        }
    }

    // Apply filter
    if filter == InsightFilter::Suggestions {
        insights.retain(|i| i.severity == InsightSeverity::Suggestion);
    }

    insights
}

/// Check if a directory or any of its subdirectories contain YAML files.
fn has_yaml_files_recursive(dir: &Path) -> bool {
    data_glob(dir, "**/*.yaml")
        .map(|entries| entries.filter_map(|e| e.ok()).next().is_some())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Create a minimal repo with manifest and entity pillar for Layer 7 testing.
    fn create_layer7_repo(dir: &TempDir) -> PathBuf {
        let data_root = dir.path().join(".corpospec");
        fs::create_dir_all(&data_root).unwrap();
        fs::write(
            data_root.join("manifest.yaml"),
            "corpospec_version: '0.1.0'\ncompany_id: test\npillars:\n  - entity\n  - financials",
        )
        .unwrap();
        data_root
    }

    #[test]
    fn outlet_only_creators_do_not_receive_channel_or_monetisation_suggestions() {
        let dir = TempDir::new().unwrap();
        let root = create_layer7_repo(&dir);
        fs::create_dir_all(root.join("creator/outlets")).unwrap();
        fs::write(root.join("creator/outlets/radio.yaml"), "medium: radio").unwrap();
        let suggestions = || layer7_company_completeness(&[], &root, InsightFilter::All);
        assert!(
            !suggestions()
                .iter()
                .any(|i| i.category == InsightCategory::File && i.path.starts_with("creator/"))
        );
        fs::create_dir_all(root.join("creator/channels")).unwrap();
        fs::write(root.join("creator/channels/main.yaml"), "platform: youtube").unwrap();
        assert!(
            suggestions()
                .iter()
                .any(|i| i.path == "creator/audience-snapshots/*.yaml")
        );
    }

    #[test]
    fn layer7_reports_missing_files_for_declared_pillars() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);

        // Create empty entity and financials directories
        fs::create_dir_all(data_root.join("entity")).unwrap();
        fs::create_dir_all(data_root.join("financials")).unwrap();

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::All);

        // Should have file-level insights for missing expected files
        let file_insights: Vec<_> = insights
            .iter()
            .filter(|i| i.category == InsightCategory::File)
            .collect();
        assert!(!file_insights.is_empty());

        // entity/company.yaml should be flagged as missing
        assert!(
            file_insights
                .iter()
                .any(|i| i.path == "entity/company.yaml")
        );
    }

    #[test]
    fn layer7_reports_undeclared_existing_pillar() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);

        // Create a "brand" directory that is NOT declared in manifest
        let brand_dir = data_root.join("brand");
        fs::create_dir_all(&brand_dir).unwrap();
        fs::write(brand_dir.join("foundation.yaml"), "name: Test").unwrap();

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::All);

        let brand_pillar = insights
            .iter()
            .find(|i| i.category == InsightCategory::Pillar && i.path == "brand/");
        assert!(brand_pillar.is_some());
        let bp = brand_pillar.unwrap();
        assert_eq!(bp.severity, InsightSeverity::Info);
        assert!(bp.message.contains("not declared in manifest.yaml"));
    }

    #[test]
    fn layer7_reports_missing_pillar_as_hint() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::All);

        // "people" is not declared and directory doesn't exist → Hint
        let people_hint = insights
            .iter()
            .find(|i| i.category == InsightCategory::Pillar && i.path == "people/");
        assert!(people_hint.is_some());
        assert_eq!(people_hint.unwrap().severity, InsightSeverity::Hint);
    }

    #[test]
    fn layer7_reports_missing_fields() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();

        // Create entity/company.yaml without date_of_incorporation
        let file = entity_dir.join("company.yaml");
        fs::write(
            &file,
            "id: entity/company\ntype: UG\nlegal_name: Test GmbH\njurisdiction: DE\nstatus: active",
        )
        .unwrap();

        let value: Value = serde_yaml::from_str(
            "id: entity/company\ntype: UG\nlegal_name: Test GmbH\njurisdiction: DE\nstatus: active",
        )
        .unwrap();
        let parsed = vec![(file, value)];

        let insights = layer7_company_completeness(&parsed, &data_root, InsightFilter::All);

        // Should flag missing date_of_incorporation (Suggestion)
        let doi_insight = insights.iter().find(|i| {
            i.category == InsightCategory::Field && i.path.contains("date_of_incorporation")
        });
        assert!(doi_insight.is_some());
        assert_eq!(doi_insight.unwrap().severity, InsightSeverity::Suggestion);
    }

    #[test]
    fn layer7_skips_existing_fields() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();

        let file = entity_dir.join("company.yaml");
        let yaml = "id: entity/company\ntype: UG\nlegal_name: Test GmbH\njurisdiction: DE\nstatus: active\ndate_of_incorporation: '2026-01-01'\naddress:\n  street: Test St\ncontact:\n  email: test@example.org\nnumber_of_employees: 1";
        fs::write(&file, yaml).unwrap();

        let value: Value = serde_yaml::from_str(yaml).unwrap();
        let parsed = vec![(file, value)];

        let insights = layer7_company_completeness(&parsed, &data_root, InsightFilter::All);

        // No field insights for entity since all expected fields are present
        let entity_field_insights: Vec<_> = insights
            .iter()
            .filter(|i| {
                i.category == InsightCategory::Field && i.path.starts_with("entity/company.yaml")
            })
            .collect();
        assert!(entity_field_insights.is_empty());
    }

    #[test]
    fn layer7_filter_none_returns_empty() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::None);
        assert!(insights.is_empty());
    }

    #[test]
    fn layer7_filter_suggestions_only() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::Suggestions);

        // All remaining insights should be Suggestion severity
        for insight in &insights {
            assert_eq!(
                insight.severity,
                InsightSeverity::Suggestion,
                "Expected only Suggestion but got {:?} for: {}",
                insight.severity,
                insight.message
            );
        }
    }

    #[test]
    fn layer7_declared_empty_pillar_is_suggestion() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);

        // Create declared "entity" pillar directory but with no YAML files
        fs::create_dir_all(data_root.join("entity")).unwrap();

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::All);

        let empty_pillar = insights.iter().find(|i| {
            i.category == InsightCategory::Pillar
                && i.path == "entity/"
                && i.message.contains("no data files")
        });
        assert!(empty_pillar.is_some());
        assert_eq!(empty_pillar.unwrap().severity, InsightSeverity::Suggestion);
    }

    #[test]
    fn layer7_no_manifest_treats_all_as_undeclared() {
        let dir = TempDir::new().unwrap();
        let data_root = dir.path().join(".corpospec");
        fs::create_dir_all(&data_root).unwrap();
        // No manifest.yaml — all pillars should be Hint (undeclared + missing)

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::All);

        let pillar_insights: Vec<_> = insights
            .iter()
            .filter(|i| i.category == InsightCategory::Pillar)
            .collect();
        // Missing, undeclared pillars each produce an advisory hint.
        assert_eq!(pillar_insights.len(), Pillar::all().len());
        for pi in &pillar_insights {
            assert_eq!(pi.severity, InsightSeverity::Hint);
        }
    }

    #[test]
    fn layer7_file_glob_pattern_matches() {
        let dir = TempDir::new().unwrap();
        let data_root = create_layer7_repo(&dir);
        // Add "people" to manifest
        fs::write(
            data_root.join("manifest.yaml"),
            "corpospec_version: '0.1.0'\ncompany_id: test\npillars:\n  - entity\n  - financials\n  - people",
        )
        .unwrap();

        // Create people/team/ with a YAML file — should NOT trigger "people/team/*.yaml is missing"
        let team_dir = data_root.join("people").join("team");
        fs::create_dir_all(&team_dir).unwrap();
        fs::write(
            team_dir.join("participant.yaml"),
            "id: people/team/participant",
        )
        .unwrap();

        let insights = layer7_company_completeness(&[], &data_root, InsightFilter::All);

        let team_missing = insights
            .iter()
            .find(|i| i.category == InsightCategory::File && i.path == "people/team/*.yaml");
        assert!(
            team_missing.is_none(),
            "people/team/*.yaml should not be flagged when files exist"
        );
    }
}
