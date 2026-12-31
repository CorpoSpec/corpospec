//! Shared consistency checks for interactive and command-line reviews.
use crate::{BridgeError::InvalidData, BridgeResult, cap_tables, financial};
use corpospec_ontology::{ConsistencyCheck, ConsistencyData, ConsistencyReport, ContractSummary};
use corpospec_types::{
    aggregate::EquityData,
    financial::FinancialModel,
    governance::Okr,
    legal::{Contract, ContractStatus},
    metrics::MetricDefinition,
};

/// Dated observations are (metric ID, closing date) pairs with a measured value.
/// Pass no equity data when validation has excluded part of the cap table.
pub struct ConsistencyInputs<'a> {
    pub contracts: &'a [Contract],
    pub metrics: &'a [MetricDefinition],
    pub observations: &'a [(String, String)],
    pub okrs: &'a [Okr],
    pub equity: Option<&'a EquityData>,
    pub statements: &'a [FinancialModel],
}

pub struct ConsistencyReview {
    pub report: ConsistencyReport,
    pub skipped: Vec<&'static str>,
}

impl ConsistencyInputs<'_> {
    /// Evaluate each active class and each balance sheet separately. Surplus
    /// authorization or a balanced statement elsewhere cannot offset a finding.
    pub fn check(&self, as_of: &str) -> BridgeResult<ConsistencyReview> {
        let current = financial::date(as_of)?;
        let mut skipped = vec!["headcount vs payroll reconciliation (outside this review)"];
        let mut data = ConsistencyData {
            current_date: Some(as_of.into()),
            defined_metrics: self.metrics.iter().map(|d| d.id.0.clone()).collect(),
            ..Default::default()
        };
        for contract in self.contracts {
            let start = financial::date(&contract.effective_date.0)?;
            if let Some(end) = &contract.expiration_date {
                if financial::date(&end.0)? < start {
                    return Err(InvalidData("A contract expires before its effective date."));
                }
                if start <= current && contract.status == ContractStatus::Active {
                    data.contracts.push(ContractSummary {
                        id: contract.id.0.clone(),
                        expiration_date: Some(end.0.clone()),
                        status: "active".into(),
                    });
                }
            }
        }
        if data.contracts.is_empty() {
            skipped.push("contract expiration");
        }
        if data.defined_metrics.is_empty() {
            skipped.push("metric coverage");
        }
        let mut seen = std::collections::BTreeSet::new();
        for (metric, closing_date) in self.observations {
            let when = financial::date(closing_date)?;
            if !seen.insert((metric, when)) {
                return Err(InvalidData(
                    "Duplicate metric observation on the same closing date.",
                ));
            }
            if when <= current {
                data.metrics_with_snapshots.push(metric.clone());
            }
        }
        for okr in self.okrs {
            for objective in &okr.objectives {
                data.okr_metric_refs.extend(
                    objective
                        .key_results
                        .iter()
                        .filter_map(|kr| kr.metric.as_ref().map(|m| m.0.clone())),
                );
            }
        }
        if data.okr_metric_refs.is_empty() {
            skipped.push("OKR metric references");
        }
        let restricted = self
            .metrics
            .iter()
            .filter(|m| {
                m.calculation
                    == Some(corpospec_types::commerce::YieldCalculation::SurveyResponseRate)
            })
            .map(|m| m.id.0.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let mut report =
            ConsistencyCheck::check_with_private_metrics(&data, |id| restricted.contains(id));
        let tables = self.equity.map(cap_tables).transpose()?.unwrap_or_default();
        if tables.values().all(|table| !table.has_positions) {
            skipped.push("share authorization");
        }
        for table in tables.into_values().filter(|table| table.has_positions) {
            for (id, class) in table.classes {
                let mut check = ConsistencyCheck::check(&ConsistencyData {
                    shares_authorized: Some(class.authorized - class.reserved),
                    shares_outstanding: Some(class.issued),
                    ..Default::default()
                });
                if (class.reserved > 0 || class.treasury > 0)
                    && let Some(finding) = check.violations.first_mut()
                {
                    let treasury = if class.treasury == 0 {
                        String::new()
                    } else {
                        format!(", including {} in treasury,", class.treasury)
                    };
                    finding.description = format!(
                        "Issued shares ({}){treasury} and reserves ({}) exceed authorized shares ({}) by {}",
                        class.issued,
                        class.reserved,
                        class.authorized,
                        class.shortfall()
                    );
                }
                report.include(id, check);
            }
        }
        let mut sheets = 0;
        for model in self.statements {
            financial::bounds(model)?;
            if let Some(sheet) = &model.balance_sheet {
                sheets += 1;
                report.include(
                    &model.id.0,
                    ConsistencyCheck::check(&ConsistencyData {
                        total_assets: Some(sheet.assets.total_assets),
                        total_liabilities: Some(sheet.liabilities.total_liabilities),
                        total_equity: Some(sheet.equity.total_equity),
                        ..Default::default()
                    }),
                );
            }
        }
        if sheets == 0 {
            skipped.push("balance sheet equation");
        }
        Ok(ConsistencyReview { report, skipped })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_requires_unique_observations_available_at_the_review_date() {
        let id = "metrics/definitions/orders";
        let metric = serde_json::from_value(serde_json::json!({
            "id": id, "name": "Orders", "description": "Completed orders",
            "unit": "count", "direction": "up", "frequency": "monthly"
        }))
        .expect("metric");
        let row = (id.to_owned(), "2026-03-31".to_owned());
        let inputs = ConsistencyInputs {
            metrics: &[metric],
            observations: std::slice::from_ref(&row),
            contracts: &[],
            okrs: &[],
            equity: None,
            statements: &[],
        };
        let before = inputs.check("2026-03-30").unwrap();
        assert_eq!((before.report.checks_run, before.report.warnings), (1, 1));
        assert!(inputs.check("2026-03-31").unwrap().report.is_clean());
        let repeated = ConsistencyInputs {
            observations: &[row.clone(), row.clone()],
            ..inputs
        };
        assert!(repeated.check("2026-03-31").is_err());
    }
}
