//! Local, value-bearing reconciliation of declared trial balances.
//! A balanced pair of totals alone cannot establish the balances by account.
use crate::inventory::Snapshot;
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use corpospec_validate::{
    InsightFilter,
    layers::ledger::trial::{SCALE, Totals, reconstruct},
    runner::run_structured_with_dir,
};
use serde::Serialize;
use serde_json::Value;
use std::{fmt::Write as _, path::PathBuf};

/// Both report binaries support identical filters and evidence requirements.
#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Entity ID or local path without the YAML extension
    #[arg(long)]
    entity: Option<String>,
    /// Select snapshots on exactly this date (YYYY-MM-DD)
    #[arg(long, value_parser = date)]
    as_of: Option<NaiveDate>,
    /// Fail unless every selected closing balance can be reconstructed
    #[arg(long)]
    pub check: bool,
    /// Save a new private HTML file containing accounts, journal references and amounts
    #[arg(long)]
    html: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub validation_errors: usize,
    pub reconciled: bool,
    pub trials: Vec<Trial>,
}

#[derive(Debug, Serialize)]
pub struct Trial {
    pub entity: String,
    pub as_of: String,
    pub generated_at: String,
    pub period: String,
    pub chart: Option<String>,
    pub id: String,
    pub status: Status,
    pub message: &'static str,
    pub currency: Option<String>,
    pub journals: usize,
    pub accounts: Vec<Account>,
    pub totals: Option<Amounts>,
}

impl Trial {
    fn sort_key(&self) -> impl Ord + '_ {
        (
            &self.entity,
            &self.as_of,
            &self.period,
            &self.chart,
            &self.generated_at,
            &self.id,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Reconciled,
    ActivityOnly,
    Incomplete,
    Invalid,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Reconciled => "Closing balances reconciled",
            Self::ActivityOnly => "Activity only",
            Self::Incomplete => "Missing evidence",
            Self::Invalid => "Validation failed",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Account {
    pub code: String,
    pub name: String,
    pub postings: Vec<Posting>,
    #[serde(flatten)]
    pub amounts: Amounts,
}

#[derive(Debug, Serialize)]
pub struct Posting {
    pub journal: String,
    pub source: String,
    pub effective_date: String,
    pub posted_at: String,
    #[serde(flatten)]
    pub amounts: Amounts,
}

/// Decimal strings retain every decoded digit even in clients using binary floats.
#[derive(Debug, Serialize)]
pub struct Amounts {
    pub debit: String,
    pub credit: String,
    pub net: String,
}

fn decimal(n: i128) -> String {
    let magnitude = n.unsigned_abs();
    let scale = SCALE as u128;
    let sign = if n < 0 { "-" } else { "" };
    let fraction = format!("{:09}", magnitude % scale);
    let precision = fraction.trim_end_matches('0').len().max(2);
    format!("{sign}{}.{}", magnitude / scale, &fraction[..precision])
}

impl From<Totals> for Amounts {
    fn from(pair: Totals) -> Self {
        Self {
            debit: decimal(pair.debit),
            credit: decimal(pair.credit),
            net: decimal(pair.net()),
        }
    }
}

fn date(value: &str) -> std::result::Result<NaiveDate, &'static str> {
    value
        .parse::<NaiveDate>()
        .ok()
        .filter(|d| value.len() == 10 && d.to_string() == value)
        .ok_or("Expected a calendar date in YYYY-MM-DD format")
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let snapshot = Snapshot::load(&self.root.join(&self.corpospec_dir))?;
        let validation =
            run_structured_with_dir(&self.root, None, &self.corpospec_dir, InsightFilter::None)?;
        let errors = validation.total_errors.max(snapshot.inventory().invalid);
        let date = self.as_of.map(|d| d.to_string());
        let report = Report::build(&snapshot, self.entity.as_deref(), date.as_deref(), errors);
        if let Some(path) = &self.html {
            use std::io::Write;
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options
                .open(path)
                .context("Choose a new file for the private trial balance.")?;
            file.write_all(report.html().as_bytes())?;
        }
        Ok(report)
    }
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

impl Report {
    fn build(
        snapshot: &Snapshot,
        entity: Option<&str>,
        date: Option<&str>,
        validation_errors: usize,
    ) -> Self {
        let records = snapshot.records().collect::<Vec<_>>();
        let mut trials = Vec::new();
        let mut ids = std::collections::BTreeMap::new();
        for &(path, doc) in &records {
            if matches!(
                corpospec_validate::schemas::schema_for_path(path),
                Some("entity" | "accounting-period")
            ) {
                ids.insert(path.trim_end_matches(".yaml"), field(doc, "id"));
            }
        }
        let canonical = |id| ids.get(id).copied().unwrap_or(id);
        for v in snapshot
            .documents
            .get("trial-balance")
            .into_iter()
            .flatten()
        {
            let subject = canonical(field(v, "entity"));
            let as_of = field(v, "as_of");
            if entity.is_some_and(|id| canonical(id) != subject) || date.is_some_and(|d| d != as_of)
            {
                continue;
            }
            let mut trial = Trial {
                entity: subject.to_owned(),
                id: field(v, "id").to_owned(),
                as_of: as_of.to_owned(),
                generated_at: field(v, "generated_at").to_owned(),
                period: canonical(field(v, "period")).to_owned(),
                chart: None,
                status: Status::Invalid,
                message: "Run validation and correct the company records before relying on any balances.",
                journals: 0,
                currency: None,
                totals: None,
                accounts: Vec::new(),
            };
            match reconstruct(v, &records) {
                Err(reason) => trial.message = reason,
                Ok(_) if validation_errors > 0 => {}
                Ok(None) => {
                    trial.status = Status::Incomplete;
                    trial.message =
                        "Supply account codes and a range from the first to the last posted entry.";
                }
                Ok(Some(book)) => {
                    (trial.status, trial.message) = if book.has_opening {
                        (
                            Status::Reconciled,
                            "Debits, credits and closing balances agree with journals including opening entries.",
                        )
                    } else {
                        (
                            Status::ActivityOnly,
                            "Debits and credits agree. Opening entries are missing or fully offset, so the net shows period activity only.",
                        )
                    };
                    trial.chart = Some(book.chart);
                    trial.currency = Some(book.currency);
                    trial.journals = book.entries;
                    trial.totals = Some(book.total.into());
                    trial.accounts = book
                        .details
                        .into_iter()
                        .map(|(code, detail)| Account {
                            amounts: book.accounts[&code].into(),
                            code,
                            name: detail.name,
                            postings: detail
                                .postings
                                .into_iter()
                                .map(|p| Posting {
                                    journal: p.journal,
                                    source: p.source,
                                    effective_date: p.effective_date,
                                    posted_at: p.posted_at,
                                    amounts: p.amounts.into(),
                                })
                                .collect(),
                        })
                        .collect();
                }
            }
            trials.push(trial);
        }
        trials.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let reconciled = validation_errors == 0
            && !trials.is_empty()
            && trials.iter().all(|t| t.status == Status::Reconciled);
        Self {
            validation_errors,
            reconciled,
            trials,
        }
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.reconciled,
            "No fully reconciled selection. Check the date, entity, validation findings and opening entries."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut out = format!(
            "Trial balance · {} selected · {} validation errors\n",
            self.trials.len(),
            self.validation_errors
        );
        if self.trials.is_empty() {
            out.push_str(
                "No matching trial balances. Check financials/trial-balances/ and your filters.\n",
            );
        }
        for t in &self.trials {
            let _ = writeln!(
                out,
                "\n{} · As of {} · Generated {}\n{}\nPeriod {} · Chart {}\n{}\n{}",
                clean(&t.entity),
                clean(&t.as_of),
                clean(&t.generated_at),
                clean(&t.id),
                clean(&t.period),
                clean(t.chart.as_deref().unwrap_or("unverified")),
                t.status.label(),
                t.message
            );
            if let (Some(currency), Some(total)) = (&t.currency, &t.totals) {
                let _ = writeln!(
                    out,
                    "{} journals · {}\n{:<16} {:>19} {:>19} {:>19}",
                    t.journals,
                    clean(currency),
                    "Account",
                    "Debit",
                    "Credit",
                    "Net"
                );
                for row in &t.accounts {
                    let a = &row.amounts;
                    let _ = writeln!(
                        out,
                        "{:<16} {:>19} {:>19} {:>19}  {}",
                        clean(&row.code),
                        a.debit,
                        a.credit,
                        a.net,
                        clean(&row.name)
                    );
                }
                let _ = writeln!(
                    out,
                    "{:<16} {:>19} {:>19} {:>19}",
                    "Total", total.debit, total.credit, total.net
                );
            }
        }
        out
    }
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

fn escape(s: &str) -> String {
    clean(s)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn grouped(amount: &str) -> String {
    let sign = if amount.starts_with('-') { "−" } else { "" };
    let (whole, fraction) = amount
        .trim_start_matches('-')
        .split_once('.')
        .unwrap_or((amount, "00"));
    let mut result = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(c);
    }
    format!("{result}.{fraction}")
}

impl Report {
    fn html(&self) -> String {
        let mut out = String::from(
            r##"<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline';base-uri 'none';form-action 'none'">
<title>Trial balance · CorpoSpec</title>
<style>
*{box-sizing:border-box}body{max-width:68rem;margin:auto;padding:clamp(.85rem,3vw,2.5rem);background:#f4f6f4;color:#163336;font:1rem/1.5 system-ui,sans-serif;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
header{background:#113b3d;color:#fff;padding:clamp(1.25rem,4vw,2.7rem);border-radius:1rem}small{text-transform:uppercase;letter-spacing:.1em;font-weight:650}h1{font-size:clamp(2rem,4vw,3rem);line-height:1.1;letter-spacing:-.04em;margin:.45rem 0 1rem}
article{background:white;border:1px solid #d5e0dc;border-radius:.9rem;margin:1.25rem 0;padding:clamp(.85rem,3vw,2rem)}
h2{font-size:1.4rem;line-height:1.35;margin:.3rem 0}p{margin:.4rem 0}strong{background:#ffefcd;color:#713915;border-radius:.3rem;padding:.2rem .48rem;display:inline-block}strong.ok{background:#dbf4eb;color:#124e42}
footer,.note,caption{color:#405c5c;font-size:.94rem}footer{margin-top:1rem}
.scope{display:flex;flex-wrap:wrap;column-gap:1.2rem}
.view{overflow-x:auto;margin-top:1rem}table{width:100%;border-collapse:collapse;white-space:nowrap}caption{text-align:left;white-space:normal;margin-bottom:.6rem}th,td{text-align:right;border-bottom:1px solid #dfe6e2;padding:.65rem .7rem}th:first-child{text-align:left}
thead,tfoot{background:#eff4f1;color:#164b4c;font-weight:650}tbody tr:hover{background:#f7faf9}tbody th{max-width:18rem;white-space:normal}
progress{display:block;width:100%;height:.34rem;border:0;background:#e6eeed;margin-top:.3rem;accent-color:#13796e}progress::-webkit-progress-bar{background:#e6eeed}progress::-webkit-progress-value{background:#13796e}td+td progress{accent-color:#365890}td+td progress::-webkit-progress-value{background:#365890}
:focus-visible{outline:3px solid #196959;outline-offset:3px}
summary{cursor:pointer;color:#115e59;font-weight:650}summary:hover{text-decoration:underline}
summary span{font-weight:500;color:#193e41}details ol{font-size:.84rem;margin:.5rem 0 0;padding-left:1.1rem;font-weight:400}
details li{margin:.65rem 0}details li span{display:block;color:#405c5c}
th,td{vertical-align:top}th:first-child{width:36%}td::before{display:none}
@media screen and (max-width:46rem){
  .view{overflow:visible}article{padding:.75rem}
  table,caption,tbody,tfoot,tr,th{display:block;width:100%}table{white-space:normal}
  thead{position:absolute;height:1px;width:1px;overflow:hidden;clip-path:inset(50%)}
  tr{padding:.6rem 0;border-top:1px solid #a9bfba}th,td{padding:.3rem .4rem;border:0}
  th:first-child,tbody th{max-width:none;width:100%}tbody tr:nth-child(even){background:#f5f9f8}
  td{display:grid;grid-template-columns:5rem minmax(0,1fr);align-items:baseline;font-size:.94rem}
  td::before{content:attr(data-label);text-align:left;color:#405c5c;font-size:.85rem;display:block}
  td progress{grid-column:2;height:.25rem}td:last-child{font-weight:650}
}
@media print{
  @page{margin:12mm}body{padding:0;background:white;color:black;font-size:10pt}
  header{color:black;background:white;padding:0}h1{font-size:18pt;margin:.1rem 0}h2{font-size:13pt}
  article{padding:.5rem;margin:.4rem 0;border:0;break-before:auto}.view{overflow:visible;margin-top:.4rem}
  table,footer,.note,caption{font-size:9pt}th,td{padding:.25rem .4rem}
  tr{break-inside:avoid}thead{display:table-header-group}tfoot{display:table-row-group}
  summary{list-style:none}details ol,.interactive{display:none}progress{height:.2rem}
}
</style><header><small>CorpoSpec · Private financial data</small><h1>Trial balance</h1>"##,
        );
        let _ = write!(
            out,
            "<p>{} selected · {} fully reconciled · {} validation errors</p></header><main>",
            self.trials.len(),
            self.trials
                .iter()
                .filter(|t| t.status == Status::Reconciled)
                .count(),
            self.validation_errors
        );
        if self.trials.is_empty() {
            out.push_str("<article><h2>No matching balances</h2><p>Check your selection and the files in <code>financials/trial-balances/</code>.</p></article>");
        }
        for t in &self.trials {
            let _ = write!(
                out,
                r#"<article><div class="scope"><small>As of {}</small><small>Generated {}</small></div><h2>{}</h2><p class="note">{}</p><p class="note scope"><span>Period {}</span><span>Chart {}</span></p><strong class="{}">{}</strong><p>{}</p>"#,
                escape(&t.as_of),
                escape(&t.generated_at),
                escape(&t.entity),
                escape(&t.id),
                escape(&t.period),
                escape(t.chart.as_deref().unwrap_or("unverified")),
                if t.status == Status::Reconciled {
                    "ok"
                } else {
                    ""
                },
                t.status.label(),
                escape(t.message)
            );
            if let (Some(currency), Some(total)) = (&t.currency, &t.totals) {
                let net = if t.status == Status::Reconciled {
                    "Closing"
                } else {
                    "Net activity"
                };
                let _ = write!(
                    out,
                    r#"<div class="view" role="region" aria-label="Balances by account" tabindex="0"><table><caption>{} · {} journals · {} accounts. <span class="interactive">Open an account to see its journal entries. </span>Bars show each account's share of total debits or credits.</caption><thead><tr><th scope="col">Account</th><th scope="col">Debit</th><th scope="col">Credit</th><th scope="col">{net}</th></tr></thead><tbody>"#,
                    escape(currency),
                    t.journals,
                    t.accounts.len()
                );
                for row in &t.accounts {
                    let a = &row.amounts;
                    let _ = write!(
                        out,
                        r#"<tr><th scope="row"><details><summary>{} <span>{}</span></summary><ol>"#,
                        escape(&row.code),
                        escape(&row.name)
                    );
                    for posting in &row.postings {
                        let _ = write!(
                            out,
                            r#"<li><b>{}</b><span>{} · Effective {} · Posted {}</span>Debit {} · Credit {}</li>"#,
                            escape(&posting.journal),
                            escape(&posting.source),
                            escape(&posting.effective_date),
                            escape(&posting.posted_at),
                            grouped(&posting.amounts.debit),
                            grouped(&posting.amounts.credit)
                        );
                    }
                    out.push_str("</ol></details></th>");
                    for (label, n, max) in [
                        ("Debit", &a.debit, &total.debit),
                        ("Credit", &a.credit, &total.credit),
                    ] {
                        // Only the formatter's numeric strings reach HTML attributes.
                        let _ = write!(
                            out,
                            r#"<td data-label="{label}">{}<progress aria-hidden="true" value="{n}" max="{max}"></progress></td>"#,
                            grouped(n)
                        );
                    }
                    let _ = write!(
                        out,
                        r#"<td data-label="{net}">{}</td></tr>"#,
                        grouped(&a.net)
                    );
                }
                let _ = write!(
                    out,
                    r#"</tbody><tfoot><tr><th scope="row">Total</th><td data-label="Debit">{}</td><td data-label="Credit">{}</td><td data-label="{net}">{}</td></tr></tfoot></table></div><p class="note">In the {net} column, positive amounts are debits and negative amounts are credits.</p>"#,
                    grouped(&total.debit),
                    grouped(&total.credit),
                    grouped(&total.net)
                );
            }
            out.push_str("</article>");
        }
        out.push_str("</main><footer>This report compares records in one checkout. Confirm completeness and external balances separately with independent statements.</footer></html>");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_decimals_and_display_safety() {
        assert_eq!(decimal(-1), "-0.000000001");
        assert_eq!(decimal(9_000_007 * SCALE + 400_000_000), "9000007.40");
        assert_eq!(grouped("-9000007.40"), "−9,000,007.40");
        assert_eq!(grouped("0.001"), "0.001");
        assert_eq!(escape("x<&>\u{1b}"), "x&lt;&amp;&gt;�");
    }
}
