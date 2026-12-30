use std::path::Path;

use corpospec_ontology::*;
use corpospec_types::aggregate::CompanyData;
use corpospec_types::equity::StakeholderType;
use corpospec_types::legal::{ContractStatus, ContractType};

pub mod error;
pub mod process;

pub use error::{BridgeError, BridgeResult};

/// Crate-local alias; external callers can use `BridgeResult<T>` instead.
type Result<T> = BridgeResult<T>;

/// Extract FinancialBaseline from CompanyData.
///
/// Finds the model (id contains "model") and latest forecast.
/// Maps CorpoSpec financial types to ontology ModelData/ForecastData.
pub fn extract_baseline(data: &CompanyData) -> Result<FinancialBaseline> {
    let model_entry = data
        .financials
        .models
        .iter()
        .find(|m| m.id.0.contains("model"))
        .ok_or(BridgeError::ModelNotFound)?;

    let cash = model_entry
        .balance_sheet
        .as_ref()
        .map(|bs| {
            bs.assets
                .cash_and_equivalents
                .unwrap_or(bs.assets.total_assets)
        })
        .unwrap_or(0.0);

    let revenue = model_entry
        .income_statement
        .as_ref()
        .map(|is| is.revenue)
        .unwrap_or(0.0);

    let expenses = model_entry
        .income_statement
        .as_ref()
        .map(|is| is.operating_expenses.total() + is.cost_of_revenue)
        .unwrap_or(0.0);

    let headcount = data.people.team.len() as u32;

    let model_data = ModelData {
        cash,
        monthly_revenue: revenue,
        monthly_expenses: expenses,
        headcount,
    };

    // Collect forecasts
    let forecasts: Vec<ForecastData> = data
        .financials
        .models
        .iter()
        .filter(|m| m.id.0.contains("forecasts/"))
        .map(|f| {
            let f_cash = f
                .balance_sheet
                .as_ref()
                .and_then(|bs| bs.assets.cash_and_equivalents);
            let f_revenue = f.income_statement.as_ref().map(|is| is.revenue);
            let f_expenses = f
                .income_statement
                .as_ref()
                .map(|is| is.operating_expenses.total() + is.cost_of_revenue);

            ForecastData {
                id: f.id.0.clone(),
                period_start: f.period.start.0.clone(),
                cash: f_cash,
                monthly_revenue: f_revenue,
                monthly_expenses: f_expenses,
                headcount: None,
            }
        })
        .collect();

    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let latest = find_current_forecast(&forecasts, &today);
    Ok(FinancialBaseline::resolve(&model_data, latest))
}

/// Build RunwayProjection from a FinancialBaseline.
///
/// burn_trend and revenue_growth_rate default to 0 (conservative).
pub fn baseline_to_runway(baseline: &FinancialBaseline) -> RunwayProjection {
    RunwayProjection {
        cash_position: baseline.cash,
        monthly_burn: baseline.monthly_expenses - baseline.monthly_revenue,
        burn_trend: 0.0,
        revenue: baseline.monthly_revenue,
        revenue_growth_rate: 0.0,
    }
}

/// Extract DilutionScenario from equity data.
///
/// Sums authorized_shares across stock_classes, outstanding from stakeholder holdings.
pub fn extract_dilution_scenario(data: &CompanyData) -> Result<DilutionScenario> {
    let total_authorized: i64 = data
        .equity
        .stock_classes
        .iter()
        .map(|c| c.authorized_shares)
        .sum();

    let total_outstanding: i64 = data
        .equity
        .stakeholders
        .iter()
        .flat_map(|s| s.stock_holdings.iter())
        .map(|h| h.quantity)
        .sum();

    let founder_shares: i64 = data
        .equity
        .stakeholders
        .iter()
        .filter(|s| s.stakeholder_type == StakeholderType::Founder)
        .flat_map(|s| s.stock_holdings.iter())
        .map(|h| h.quantity)
        .sum();

    Ok(DilutionScenario {
        total_authorized: total_authorized.max(0) as u64,
        total_outstanding: total_outstanding.max(0) as u64,
        founder_shares: founder_shares.max(0) as u64,
        option_pool_shares: 0,
    })
}

/// Aggregate ConsistencyData from CompanyData.
///
/// Maps company pillars to the flat structure expected by ConsistencyCheck.
pub fn aggregate_consistency(data: &CompanyData) -> ConsistencyData {
    let org_headcount = Some(data.people.team.len() as u32);

    let payroll_headcount = Some(
        data.legal
            .contracts
            .iter()
            .filter(|c| {
                c.contract_type == ContractType::Employment && c.status == ContractStatus::Active
            })
            .count() as u32,
    );

    let shares_authorized: i64 = data
        .equity
        .stock_classes
        .iter()
        .map(|c| c.authorized_shares)
        .sum();

    let shares_outstanding: i64 = data
        .equity
        .stakeholders
        .iter()
        .flat_map(|s| s.stock_holdings.iter())
        .map(|h| h.quantity)
        .sum();

    let defined_metrics: Vec<String> = data.metrics.iter().map(|m| m.id.0.clone()).collect();

    let contracts: Vec<ContractSummary> = data
        .legal
        .contracts
        .iter()
        .map(|c| {
            let status = serde_json::to_value(&c.status)
                .ok()
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default();
            ContractSummary {
                id: c.id.0.clone(),
                status,
                expiration_date: c.expiration_date.as_ref().map(|d| d.0.clone()),
            }
        })
        .collect();

    let okr_metric_refs: Vec<String> = data
        .governance
        .okrs
        .iter()
        .flat_map(|okr| &okr.objectives)
        .flat_map(|obj| &obj.key_results)
        .filter_map(|kr| kr.metric.as_ref())
        .map(|m| m.0.clone())
        .collect();

    // Balance sheet from first model that has one
    let balance = data
        .financials
        .models
        .iter()
        .find_map(|m| m.balance_sheet.as_ref());

    ConsistencyData {
        current_date: Some(chrono::Utc::now().format("%Y-%m-%d").to_string()),
        org_headcount,
        payroll_headcount,
        shares_outstanding: Some(shares_outstanding.max(0) as u64),
        shares_authorized: Some(shares_authorized.max(0) as u64),
        defined_metrics,
        metrics_with_snapshots: vec![],
        contracts,
        okr_metric_refs,
        total_assets: balance.map(|b| b.assets.total_assets),
        total_liabilities: balance.map(|b| b.liabilities.total_liabilities),
        total_equity: balance.map(|b| b.equity.total_equity),
    }
}

/// Scan .corpospec/ directory for relative file paths (for compliance checks).
pub fn scan_file_paths(corpospec_root: &Path) -> Result<Vec<String>> {
    let pattern = format!("{}/**/*", corpospec_root.display());
    let mut paths = Vec::new();
    for entry in glob::glob(&pattern).map_err(|source| BridgeError::GlobPattern {
        pattern: pattern.clone(),
        source,
    })? {
        let entry = entry?;
        if entry.is_file()
            && let Ok(rel) = entry.strip_prefix(corpospec_root)
        {
            paths.push(rel.to_string_lossy().to_string());
        }
    }
    Ok(paths)
}

/// Extract initial simulation parameters from a FinancialBaseline.
///
/// Returns (cash_position, initial_revenue, initial_expenses, initial_headcount).
pub fn baseline_to_simulation_params(baseline: &FinancialBaseline) -> (f64, f64, f64, u32) {
    (
        baseline.cash,
        baseline.monthly_revenue,
        baseline.monthly_expenses,
        baseline.headcount,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use corpospec_types::aggregate::*;
    use corpospec_types::common::*;
    use corpospec_types::equity::*;
    use corpospec_types::financial::*;
    fn minimal_company_data() -> CompanyData {
        CompanyData {
            generated_at: "2026-03-10T00:00:00Z".to_string(),
            manifest: corpospec_types::manifest::Manifest {
                corpospec_version: Semver("0.1.0".to_string()),
                company_id: corpospec_types::CompanyId::new("entity/company"),
                lei: None,
                created: IsoDate("2026-03-10".to_string()),
                schema_version: Semver("0.1.0".to_string()),
                pillars: vec![],
                connected_repos: Vec::new(),
            },
            entities: vec![],
            jurisdiction: JurisdictionData { de: None },
            equity: EquityData {
                stock_classes: vec![StockClass {
                    id: PathRef("entity/equity/stock-classes/common-a".to_string()),
                    name: "Common A".to_string(),
                    stock_type: StockType::Common,
                    authorized_shares: 100_000,
                    par_value: None,
                    votes_per_share: Some(1.0),
                    board_approval_date: None,
                    liquidation_preference: None,
                    conversion_ratio: None,
                    anti_dilution: None,
                    status: StatusActive::Active,
                    notes: None,
                    custom: None,
                }],
                stakeholders: vec![Stakeholder {
                    id: PathRef("entity/equity/stakeholders/founder".to_string()),
                    person: PathRef("people/team/founder".to_string()),
                    stakeholder_type: StakeholderType::Founder,
                    relationship_status: RelationshipStatus::Active,
                    stock_holdings: vec![StockHolding {
                        stock_class: PathRef("entity/equity/stock-classes/common-a".to_string()),
                        quantity: 50_000,
                        acquisition_date: None,
                        vesting: None,
                    }],
                    options: vec![],
                    convertibles: vec![],
                    custom: None,
                }],
            },
            financials: FinancialsData {
                models: vec![FinancialModel {
                    id: PathRef("financials/model".to_string()),
                    period: Period {
                        period_type: PeriodType::Instant,
                        start: IsoDate("2026-03-01".to_string()),
                        end: None,
                    },
                    entity: PathRef("entity/company".to_string()),
                    currency: IsoCurrency("EUR".to_string()),
                    income_statement: Some(IncomeStatement {
                        revenue: 0.0,
                        cost_of_revenue: 0.0,
                        gross_profit: None,
                        operating_expenses: OperatingExpenses {
                            research_and_development: None,
                            sales_and_marketing: None,
                            general_and_administrative: Some(512.50),
                        },
                        operating_income: None,
                        net_income: -512.50,
                    }),
                    balance_sheet: Some(BalanceSheet {
                        assets: Assets {
                            cash_and_equivalents: Some(10_000.0),
                            accounts_receivable: None,
                            total_assets: 10_000.0,
                        },
                        liabilities: Liabilities {
                            accounts_payable: None,
                            total_liabilities: 0.0,
                        },
                        equity: Equity {
                            total_equity: 10_000.0,
                        },
                    }),
                    cash_flow: None,
                    custom: None,
                }],
                bank_accounts: None,
            },
            people: PeopleData {
                team: vec![],
                roles: vec![],
                org_structure: None,
            },
            products: vec![],
            feature_matrix: None,
            product_features: vec![],
            market: MarketData {
                sizing: None,
                gtm_strategy: None,
                campaigns: vec![],
                services_pricing: None,
                icps: vec![],
                competitors: vec![],
                monetizations: vec![],
            },
            metrics: vec![],
            governance: GovernanceData {
                decisions: vec![],
                okrs: vec![],
                board: None,
                resolutions: vec![],
                risk_register: None,
            },
            brand: BrandData {
                foundation: None,
                colors: None,
                typography: None,
                logo: None,
                voice: None,
                architecture: None,
            },
            legal: LegalData {
                contracts: vec![],
                controls: vec![],
                policies: vec![],
                action_items: vec![],
            },
            integrations: vec![],
            privacy: PrivacyData::default(),
            operations: OperationsData::default(),
            knowledge: KnowledgeData::default(),
            sustainability: SustainabilityData::default(),
        }
    }

    #[test]
    fn extract_baseline_from_model() {
        let data = minimal_company_data();
        let baseline = extract_baseline(&data).unwrap();
        assert_eq!(baseline.cash, 10_000.0);
        assert_eq!(baseline.monthly_revenue, 0.0);
        assert_eq!(baseline.monthly_expenses, 512.50);
        assert!(matches!(baseline.source, BaselineSource::ModelOnly));
    }

    #[test]
    fn extract_baseline_with_forecast() {
        let mut data = minimal_company_data();
        data.financials.models.push(FinancialModel {
            id: PathRef("financials/forecasts/2026-q2".to_string()),
            period: Period {
                period_type: PeriodType::Duration,
                start: IsoDate("2026-04-01".to_string()),
                end: Some(IsoDate("2026-06-30".to_string())),
            },
            entity: PathRef("entity/company".to_string()),
            currency: IsoCurrency("EUR".to_string()),
            income_statement: Some(IncomeStatement {
                revenue: 5_000.0,
                cost_of_revenue: 0.0,
                gross_profit: None,
                operating_expenses: OperatingExpenses {
                    research_and_development: None,
                    sales_and_marketing: None,
                    general_and_administrative: Some(2_000.0),
                },
                operating_income: None,
                net_income: 3_000.0,
            }),
            balance_sheet: Some(BalanceSheet {
                assets: Assets {
                    cash_and_equivalents: Some(50_000.0),
                    accounts_receivable: None,
                    total_assets: 50_000.0,
                },
                liabilities: Liabilities {
                    accounts_payable: None,
                    total_liabilities: 0.0,
                },
                equity: Equity {
                    total_equity: 50_000.0,
                },
            }),
            cash_flow: None,
            custom: None,
        });

        let baseline = extract_baseline(&data).unwrap();
        assert_eq!(baseline.cash, 50_000.0);
        assert_eq!(baseline.monthly_revenue, 5_000.0);
        assert!(matches!(
            baseline.source,
            BaselineSource::ForecastOverlay { .. }
        ));
    }

    #[test]
    fn extract_baseline_missing_model_errors() {
        let mut data = minimal_company_data();
        data.financials.models.clear();
        assert!(extract_baseline(&data).is_err());
    }

    #[test]
    fn baseline_to_runway_creates_projection() {
        let baseline = FinancialBaseline {
            cash: 100_000.0,
            monthly_revenue: 5_000.0,
            monthly_expenses: 10_000.0,
            headcount: 2,
            source: BaselineSource::ModelOnly,
        };
        let proj = baseline_to_runway(&baseline);
        assert_eq!(proj.cash_position, 100_000.0);
        assert_eq!(proj.monthly_burn, 5_000.0); // 10k - 5k
        assert_eq!(proj.revenue, 5_000.0);
    }

    #[test]
    fn extract_dilution_scenario_sums_correctly() {
        let data = minimal_company_data();
        let scenario = extract_dilution_scenario(&data).unwrap();
        assert_eq!(scenario.total_authorized, 100_000);
        assert_eq!(scenario.total_outstanding, 50_000);
        assert_eq!(scenario.founder_shares, 50_000);
        assert_eq!(scenario.option_pool_shares, 0);
    }

    #[test]
    fn aggregate_consistency_maps_fields() {
        let data = minimal_company_data();
        let cd = aggregate_consistency(&data);
        assert_eq!(cd.org_headcount, Some(0)); // no team members in minimal
        assert_eq!(cd.payroll_headcount, Some(0)); // no contracts
        assert_eq!(cd.shares_authorized, Some(100_000));
        assert_eq!(cd.shares_outstanding, Some(50_000));
        assert!(cd.total_assets.is_some());
    }

    #[test]
    fn baseline_to_simulation_params_extracts_correctly() {
        let baseline = FinancialBaseline {
            cash: 10_000.0,
            monthly_revenue: 0.0,
            monthly_expenses: 512.50,
            headcount: 1,
            source: BaselineSource::ModelOnly,
        };
        let (cash, rev, exp, hc) = baseline_to_simulation_params(&baseline);
        assert_eq!(cash, 10_000.0);
        assert_eq!(rev, 0.0);
        assert_eq!(exp, 512.50);
        assert_eq!(hc, 1);
    }

    #[test]
    fn model_not_found_display_matches_context_string() {
        let err = BridgeError::ModelNotFound;
        assert_eq!(
            format!("{err}"),
            "no financial model found (expected id containing 'model')"
        );
    }

    #[test]
    fn glob_pattern_display_includes_pattern() {
        let pattern_err = glob::Pattern::new("[").unwrap_err();
        let err = BridgeError::GlobPattern {
            pattern: "/tmp/foo/[".to_string(),
            source: pattern_err,
        };
        let msg = format!("{err}");
        assert!(
            msg.contains("/tmp/foo/["),
            "pattern field must appear in Display output: {msg}"
        );
    }
}
