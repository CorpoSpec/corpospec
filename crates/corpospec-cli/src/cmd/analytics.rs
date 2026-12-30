//! Analytical commands require complete, typed inputs for the selected scope.
//! They must not inherit the report loader's best-effort collection semantics.
use super::yaml::Budget;
use anyhow::{Context, Result, anyhow, ensure};
use corpospec_bridge::{FinancialContext, financial};
use corpospec_types::{
    aggregate::EquityData, financial::FinancialModel, manifest::Manifest, people::Person,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub(super) fn read(file: &Path, budget: &mut Budget) -> Result<Value> {
    ensure!(
        fs::symlink_metadata(file).is_ok_and(|m| m.is_file()),
        "Use regular files for analytics."
    );
    let mut bytes = Vec::new();
    File::open(file)?.take(1_048_577).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 1_048_576,
        "An analytics input exceeds 1 MiB."
    );
    Ok(budget.parse(&bytes)?)
}

pub(super) struct Records {
    dir: PathBuf,
    budget: Budget,
    ids: BTreeSet<String>,
}

impl Records {
    pub fn open(root: &Path, company: &str) -> Result<Self> {
        let dir: PathBuf = root.join(company).components().collect();
        ensure!(
            fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()),
            "Supply a company directory with a manifest."
        );
        let mut budget = Budget::default();
        let value =
            read(&dir.join("manifest.yaml"), &mut budget).context("Check manifest.yaml.")?;
        ensure!(
            value.is_object() && serde_json::from_value::<Manifest>(value).is_ok(),
            "Invalid company manifest."
        );
        Ok(Self {
            dir,
            budget,
            ids: BTreeSet::new(),
        })
    }
    fn directory(&self, name: &str) -> Result<Option<PathBuf>> {
        let mut dir = self.dir.clone();
        for part in name.split('/') {
            dir.push(part);
            match fs::symlink_metadata(&dir) {
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
                result => ensure!(
                    result?.is_dir(),
                    "Use local analytics directories without symlinks."
                ),
            }
        }
        Ok(Some(dir))
    }
    pub fn values(&mut self, section: &str) -> Result<Vec<Value>> {
        let Some(dir) = self.directory(section)? else {
            return Ok(vec![]);
        };
        let mut paths = Vec::new();
        let mut dirs = vec![dir];
        let mut count = 0;
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(dir)? {
                count += 1;
                ensure!(count <= 10_000, "Too many directory entries in {section}.");
                let entry = entry?;
                let kind = entry.file_type()?;
                ensure!(
                    !kind.is_symlink(),
                    "Use local analytics directories without symlinks."
                );
                if kind.is_dir() {
                    dirs.push(entry.path());
                } else if entry.path().extension().is_some_and(|s| s == "yaml") {
                    paths.push(entry.path());
                }
            }
        }
        paths.sort();
        paths
            .iter()
            .map(|p| {
                let v = read(p, &mut self.budget)
                    .with_context(|| format!("Check YAML in {section}."))?;
                ensure!(v.is_object(), "Expected an object in {section}.");
                if section != "metrics/snapshots" {
                    let id = v["id"].as_str().context("Expected document IDs.")?;
                    // Aliases may differ from the filename. A forecast may
                    // never masquerade as an actual statement or vice versa.
                    ensure!(
                        corpospec_validate::refs::validate_path_ref_shape(id).is_ok()
                            && !id.contains(':')
                            && (!section.starts_with("financials/")
                                || id.starts_with(&format!("{section}/"))),
                        "Check document IDs in {section}."
                    );
                    ensure!(
                        self.ids.insert(id.to_owned()),
                        "Duplicate document ID in {section}."
                    );
                }
                Ok(v)
            })
            .collect()
    }
    pub fn list<T: DeserializeOwned>(&mut self, section: &str) -> Result<Vec<T>> {
        self.values(section)?
            .into_iter()
            .map(|v| serde_json::from_value(v).map_err(|_| anyhow!("Check records in {section}.")))
            .collect()
    }
    pub fn equity(&mut self) -> Result<EquityData> {
        Ok(EquityData {
            stock_classes: self.list("entity/equity/stock-classes")?,
            stakeholders: self.list("entity/equity/stakeholders")?,
        })
    }
    pub fn statements(&mut self, include_forecasts: bool) -> Result<Statements> {
        let mut inputs = Vec::new();
        if let Some(dir) = self.directory("financials")? {
            let model = dir.join("model.yaml");
            match fs::symlink_metadata(&model) {
                Err(e) if e.kind() == ErrorKind::NotFound => (),
                _ => {
                    let value = read(&model, &mut self.budget)?;
                    ensure!(value["id"] == "financials/model", "Check the model ID.");
                    self.ids.insert("financials/model".into());
                    inputs.push(value);
                }
            }
        }
        inputs.extend(self.values("financials/actuals")?);
        if include_forecasts {
            inputs.extend(self.values("financials/forecasts")?);
        }
        let mut models = Vec::new();
        let mut headcounts = BTreeMap::new();
        for value in inputs {
            for path in [
                "/income_statement",
                "/cash_flow",
                "/balance_sheet",
                "/balance_sheet/assets",
                "/balance_sheet/liabilities",
                "/balance_sheet/equity",
            ] {
                ensure!(
                    value
                        .pointer(path)
                        .is_none_or(|v| v.is_null() || v.is_object()),
                    "Use keyed financial statements."
                );
            }
            if let Some(expenses) = value.pointer("/income_statement/operating_expenses") {
                ensure!(
                    expenses
                        .as_object()
                        .is_some_and(|o| o.keys().all(|k| matches!(
                            k.as_str(),
                            "research_and_development"
                                | "sales_and_marketing"
                                | "general_and_administrative"
                        ))),
                    "Unknown operating expense field. Use the financial model categories."
                );
            }
            if let Some(h) = value.pointer("/custom/headcount") {
                let count = h
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .context("Check the reported headcount.")?;
                headcounts.insert(
                    value["id"]
                        .as_str()
                        .context("Missing financial statement ID.")?
                        .to_owned(),
                    count,
                );
            }
            ensure!(value["period"].is_object(), "Expected a keyed period.");
            let model: FinancialModel = serde_json::from_value(value)
                .map_err(|_| anyhow!("Check the financial model, actuals and forecasts."))?;
            financial::bounds(&model)?;
            models.push(model);
        }
        Ok(Statements { models, headcounts })
    }
}

pub(super) struct Statements {
    pub models: Vec<FinancialModel>,
    pub headcounts: BTreeMap<String, u32>,
}

impl Statements {
    pub fn baseline(&self, people: &[Person]) -> Result<FinancialContext<'_>> {
        let mut context = FinancialContext::from_models(&self.models, people)?;
        if let Some(h) = self.headcounts.get(&context.model.id.0) {
            context.baseline.headcount = *h;
        }
        Ok(context)
    }
    pub fn describe(&self, context: &FinancialContext<'_>, people: &[Person]) -> Value {
        let model = context.model;
        let headcount = if self.headcounts.contains_key(&model.id.0) {
            "statement"
        } else if people.is_empty() {
            "unavailable"
        } else {
            "active_roster"
        };
        json!({
            "source":model.id,"currency":model.currency,"entity":model.entity,
            "period":model.period,"period_months":context.months,
            "cash_basis":if context.monthly_operating_cash_flow.is_some(){"operating_cash_flow"}else{"same_month_settlement"},
            "headcount_source":headcount,
            "opening_cash":context.baseline.cash,
            "monthly_revenue":context.baseline.monthly_revenue,
            "monthly_expenses":context.baseline.monthly_expenses,
            "monthly_net_burn":context.monthly_burn()
        })
    }
}

pub(super) fn with_details<T: serde::Serialize>(result: &T, details: Value) -> Result<Value> {
    let mut report = serde_json::to_value(result)?;
    report
        .as_object_mut()
        .context("Expected a report object.")?
        .extend(
            details
                .as_object()
                .context("Expected report details.")?
                .clone(),
        );
    Ok(report)
}

pub(super) fn print_basis(context: &FinancialContext<'_>) {
    let model = context.model;
    let end = model.period.end.as_ref().unwrap_or(&model.period.start);
    println!(
        "  {} · {} through {} · {} month(s)",
        model.currency.0, model.id.0, end.0, context.months
    );
    if context.monthly_operating_cash_flow.is_some() {
        println!("  Uses reported operating cash flow. New events settle in the event month.");
    } else {
        println!("  Operating cash flow unavailable. Assumes same-month settlement.");
    }
    println!("  Includes all cash and equivalents. Negative cash indicates a funding gap.");
}
