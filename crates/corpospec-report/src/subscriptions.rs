//! Recurring service over an interval and contracted value on its closing date.
use anyhow::{Context, Result, ensure};
use clap::Args;
use corpospec_validate::layers::subscriptions::{self, Account};
use serde::Serialize;
use std::{collections::BTreeMap, fmt::Write as _, path::PathBuf};

#[derive(Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// First included service date
    #[arg(long)]
    from: String,
    /// Last service date and closing access state
    #[arg(long)]
    as_of: String,
    /// Only include changes and completed periods recorded by this date
    #[arg(long)]
    known_on: Option<String>,
    /// Filter by canonical billing entity ID
    #[arg(long)]
    entity: Option<String>,
    /// Write a private interactive register in a new local file
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require active days and both billing and activity evidence for every active day
    #[arg(long)]
    pub check: bool,
}

#[derive(Serialize, Debug)]
pub struct Report {
    pub from: String,
    pub as_of: String,
    pub known_on: String,
    pub entity: Option<String>,
    pub passed: bool,
    pub active_days: i64,
    pub observed_days: i64,
    pub billed_days: i64,
    pub subscriptions: Vec<Account>,
    /// Exact normalized amounts by contractual currency. No FX translation.
    pub monthly: BTreeMap<String, String>,
}

// LCM of 1, 3, 12, 24 and 36 months, at the maximum nine-place precision.
// Preserve exact fractions on annual rates and add them before formatting.
const DENOMINATOR: i128 = 72_000_000_000;
fn exact(n: i128) -> String {
    let mut gcd = n;
    let mut rest = DENOMINATOR;
    while rest != 0 {
        (gcd, rest) = (rest, gcd % rest);
    }
    let den = DENOMINATOR / gcd;
    if 1_000_000_000 % den != 0 {
        return format!("{}/{den}", n / gcd);
    }
    let whole = n / DENOMINATOR;
    let fraction = (n % DENOMINATOR) / 72;
    if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{fraction:09}")
            .trim_end_matches('0')
            .to_owned()
    }
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let known_on = self.known_on.as_deref().unwrap_or(&self.as_of);
        let snapshot = crate::stock::checked_snapshot(&self.root, &self.corpospec_dir)?;
        if let Some(entity) = &self.entity {
            ensure!(
                snapshot
                    .documents
                    .get("entity")
                    .is_some_and(|docs| docs.iter().any(|d| d["id"].as_str() == Some(entity))),
                "Unknown billing entity ID."
            );
        }
        let mut subscriptions =
            subscriptions::review(snapshot.records(), &self.from, &self.as_of, known_on)?;
        subscriptions.retain(|a| self.entity.as_ref().is_none_or(|id| id == &a.entity));
        let mut totals = BTreeMap::<String, i128>::new();
        let (mut active_days, mut observed_days, mut billed_days) = (0, 0, 0);
        for s in &subscriptions {
            active_days += s.active_days;
            observed_days += s.observed_days;
            billed_days += s.billed_days;
            if let Some(rate) = &s.rate {
                let v = &rate.unit_price;
                let unit =
                    DENOMINATOR / 10_i128.pow(v.scale.into()) / i128::from(rate.billing_months);
                let amount = i128::from(v.minor) * i128::from(rate.units) * unit;
                let total = totals.entry(v.currency.0.clone()).or_default();
                *total = total
                    .checked_add(amount)
                    .context("Recurring total exceeds exact range.")?;
            }
        }
        let report = Report {
            from: self.from.clone(),
            as_of: self.as_of.clone(),
            known_on: known_on.to_owned(),
            entity: self.entity.clone(),
            active_days,
            observed_days,
            billed_days,
            subscriptions,
            passed: active_days > 0 && active_days == observed_days && active_days == billed_days,
            monthly: totals.into_iter().map(|(k, n)| (k, exact(n))).collect(),
        };
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("subscriptions.html"), &report, path)?;
        }
        Ok(report)
    }
}

impl Report {
    pub fn text(&self) -> String {
        let mut s = format!(
            "Recurring service · {} to {} · known on {}\n",
            self.from, self.as_of, self.known_on
        );
        for (currency, value) in &self.monthly {
            writeln!(s, "Closing monthly commitment  {currency} {value}").unwrap();
        }
        if self.monthly.is_empty() {
            s.push_str("No active paid terms in scope at close.\n");
        }
        for a in &self.subscriptions {
            writeln!(s, "\n{:?}  {} · {}", a.state, a.id, a.customer).unwrap();
            writeln!(
                s,
                "  {} active days · {} observed · {} billed",
                a.active_days, a.observed_days, a.billed_days
            )
            .unwrap();
            for p in &a.periods {
                writeln!(s, "  {} to {} · recorded {}", p.start, p.end, p.recorded_on).unwrap();
                if let Some(id) = &p.observation {
                    writeln!(
                        s,
                        "    {id} · {}",
                        if p.positive_activity {
                            "positive reading"
                        } else {
                            "zero activity"
                        }
                    )
                    .unwrap();
                }
                if let Some(id) = &p.invoice {
                    writeln!(s, "    {id} · line {}", p.invoice_line.unwrap_or_default()).unwrap();
                }
            }
        }
        writeln!(
            s,
            "\n{} active days · {} with readings · {} billed · {}",
            self.active_days,
            self.observed_days,
            self.billed_days,
            if self.passed {
                "Coverage complete"
            } else {
                "Needs review"
            }
        )
        .unwrap();
        s.push_str("Activity and billing are separate. Check collection and revenue recognition against the books.\n");
        s
    }
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Require active days with both activity readings and billing evidence for every paid interval."
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn exact_totals_do_not_round_each_annual_contract() {
        use super::{DENOMINATOR as d, exact};
        assert_eq!(exact(0), "0");
        assert_eq!(exact(72), "0.000000001");
        assert_eq!(exact(d * 100 / 12), "25/3");
        assert_eq!(exact(3 * (d * 100 / 12)), "25");
        assert_eq!(exact(17 * d / 4), "4.25");
    }
}
