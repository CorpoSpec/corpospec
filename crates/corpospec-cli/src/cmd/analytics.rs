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

#[derive(Clone, Copy, clap::ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum CashBasis {
    /// Include all reported cash and equivalents, including restricted funds.
    Total,
    /// Use only custom.cash_split.operating from the selected statement.
    Operating,
}

#[derive(clap::Args)]
pub struct CashOptions {
    /// Starting cash available to the projection.
    #[arg(long, value_enum, default_value = "total")]
    cash_basis: CashBasis,
    /// Additional recurring monthly expense in the statement currency.
    #[arg(long, default_value_t = 0.)]
    extra_burn: f64,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CashSplit {
    operating: f64,
    restricted: f64,
}

pub(super) struct CashSelection {
    options: CashOptions,
    total: f64,
    split: Option<CashSplit>,
}

impl CashSelection {
    fn apply(
        options: CashOptions,
        context: &mut FinancialContext<'_>,
        source: Option<&Value>,
    ) -> Result<Self> {
        let total = context.baseline.cash;
        let split = if let Some(value) = source {
            ensure!(value.is_object(), "Use a keyed custom.cash_split.");
            let split: CashSplit = serde_json::from_value(value.clone()).map_err(|_| {
                anyhow!("Provide operating and restricted amounts in custom.cash_split.")
            })?;
            let CashSplit {
                operating,
                restricted,
            } = split;
            // Compare the residual with the smaller component. Allow only
            // floating-point representation noise, never a one-cent difference.
            let residual = (total - operating.max(restricted)) - operating.min(restricted);
            ensure!(
                [operating, restricted]
                    .iter()
                    .all(|n| n.is_finite() && (0.0..=total).contains(n))
                    && residual.abs() <= (f64::EPSILON * total).min(1e-9),
                "Operating and restricted cash must be nonnegative and sum to cash_and_equivalents."
            );
            Some(split)
        } else {
            None
        };
        if matches!(options.cash_basis, CashBasis::Operating) {
            context.baseline.cash = split
                .context("Provide custom.cash_split on the selected statement for operating cash.")?
                .operating;
        }
        let extra = options.extra_burn;
        ensure!(
            extra.is_finite() && extra >= 0.,
            "Use finite, nonnegative extra burn."
        );
        // A recurring cost affects both accrual expenses and same-month
        // settlement. Preserve the observed gap between profit and cash flow.
        context.baseline.monthly_expenses += extra;
        if let Some(flow) = &mut context.monthly_operating_cash_flow {
            *flow -= extra;
        }
        ensure!(
            context.baseline.monthly_expenses.is_finite() && context.monthly_burn().is_finite(),
            "Projected expenses or burn exceed the numeric range."
        );
        Ok(Self {
            options,
            total,
            split,
        })
    }

    pub fn note(&self, context: &FinancialContext<'_>) -> String {
        let scope = match self.options.cash_basis {
            CashBasis::Total => "Total cash. Includes restricted cash if present.",
            CashBasis::Operating => "Operating cash. Excludes restricted cash.",
        };
        let timing = if context.monthly_operating_cash_flow.is_some() {
            "Uses reported operating cash flow."
        } else {
            "Operating cash flow unavailable. Assumes same-month settlement."
        };
        format!(
            "{scope} {timing} Extra monthly expense {:.2} {}.",
            self.options.extra_burn, context.model.currency.0
        )
    }
}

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
    aliases: BTreeMap<String, String>,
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
            aliases: BTreeMap::new(),
        })
    }
    pub(super) fn directory(&self, name: &str) -> Result<Option<PathBuf>> {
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
                if section == "entity"
                    && !entry.file_name().to_string_lossy().starts_with("company")
                {
                    continue;
                }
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
                if section == "entity/equity/transactions" {
                    ensure!(
                        corpospec_validate::integrity::matches(&v),
                        "An equity transaction content_hash disagrees with its payload. Run validation."
                    );
                }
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
                    if section.starts_with("entity/") || matches!(section, "entity" | "people/team") {
                        let stem = p.strip_prefix(&self.dir)?.with_extension("");
                        self.aliases
                            .insert(stem.to_string_lossy().replace('\\', "/"), id.to_owned());
                    }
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
        let mut data = EquityData {
            stock_classes: self.list("entity/equity/stock-classes")?,
            stakeholders: self.list("entity/equity/stakeholders")?,
            shareholders: self.list("entity/shareholders")?,
            share_registers: self.list("entity/equity/share-registers")?,
            transactions: self.list("entity/equity/transactions")?,
        };
        // A declared party ID need not match its file path. Index only the
        // directories that can provide issuers or parties for this extract.
        if !data.stock_classes.is_empty()
            || !data.shareholders.is_empty()
            || !data.share_registers.is_empty()
            || !data.transactions.is_empty()
        {
            self.values("entity")?;
        }
        if data.stakeholders.iter().any(|s| s.person.is_some()) || !data.shareholders.is_empty() {
            self.values("people/team")?;
        }
        if data.stakeholders.iter().any(|s| s.organization.is_some()) {
            self.values("entity/equity/investment-vehicles")?;
        }
        corpospec_bridge::visit_equity_refs(&mut data, |id| {
            ensure!(
                corpospec_validate::refs::validate_path_ref_shape(id).is_ok() && !id.contains(':'),
                "Use a local equity reference."
            );
            Ok::<(), anyhow::Error>(())
        })?;
        corpospec_bridge::resolve_equity_refs(&mut data, &self.aliases)?;
        Ok(data)
    }

    pub fn resolve_equity(&self, id: &mut String) -> Result<()> {
        ensure!(
            corpospec_validate::refs::validate_path_ref_shape(id).is_ok() && !id.contains(':'),
            "Use a local equity reference."
        );
        if !self.ids.contains(id)
            && let Some(actual) = self.aliases.get(id)
        {
            id.clone_from(actual);
        }
        Ok(())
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
        let mut cash_splits = BTreeMap::new();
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
            if let Some(split) = value.pointer("/custom/cash_split") {
                cash_splits.insert(
                    value["id"]
                        .as_str()
                        .context("Missing financial statement ID.")?
                        .to_owned(),
                    split.clone(),
                );
            }
            let model: FinancialModel = serde_json::from_value(value)
                .map_err(|_| anyhow!("Check the financial model, actuals and forecasts."))?;
            financial::bounds(&model)?;
            models.push(model);
        }
        Ok(Statements {
            models,
            headcounts,
            cash_splits,
        })
    }
}

pub(super) struct Statements {
    pub models: Vec<FinancialModel>,
    pub headcounts: BTreeMap<String, u32>,
    cash_splits: BTreeMap<String, Value>,
}

impl Statements {
    pub fn baseline(
        &self,
        people: &[Person],
        options: CashOptions,
    ) -> Result<(FinancialContext<'_>, CashSelection)> {
        let mut context = FinancialContext::from_models(&self.models, people)?;
        if let Some(h) = self.headcounts.get(&context.model.id.0) {
            context.baseline.headcount = *h;
        }
        let split = self.cash_splits.get(&context.model.id.0);
        let cash = CashSelection::apply(options, &mut context, split)?;
        Ok((context, cash))
    }
    pub fn describe(
        &self,
        context: &FinancialContext<'_>,
        people: &[Person],
        cash: &CashSelection,
    ) -> Value {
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
            "cash_scope":cash.options.cash_basis,
            "total_cash":cash.total,
            "operating_cash":cash.split.map(|s|s.operating),
            "restricted_cash":cash.split.map(|s|s.restricted),
            "extra_burn":cash.options.extra_burn,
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

pub(super) fn print_basis(context: &FinancialContext<'_>, cash: &CashSelection) {
    let model = context.model;
    let end = model.period.end.as_ref().unwrap_or(&model.period.start);
    println!(
        "  {} · {} through {} · {} month(s)",
        model.currency.0, model.id.0, end.0, context.months
    );
    println!("  {}", cash.note(context));
    if let Some(s) = cash.split {
        println!(
            "  Reported cash {:.2} · Operating {:.2} · Restricted {:.2}",
            cash.total, s.operating, s.restricted
        );
    }
    println!("  New events settle in the event month. Negative cash indicates a funding gap.");
}
