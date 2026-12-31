//! Journal-to-trial reconciliation shared by Layer 4 and reporting.
use super::{
    Check, Index, Record, active, add, amount, chart, converted, list, period, require, text,
    valid_key,
};
use crate::schemas::schema_for_path;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Units per currency unit in the integer totals below.
pub const SCALE: i128 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub debit: i128,
    pub credit: i128,
}
impl Totals {
    fn accumulate(&mut self, other: Self) -> Check {
        self.debit = add(self.debit, other.debit)?;
        self.credit = add(self.credit, other.credit)?;
        Ok(())
    }
    fn side(debit: bool, x: i128) -> Self {
        if debit {
            Self {
                debit: x,
                credit: 0,
            }
        } else {
            Self {
                debit: 0,
                credit: x,
            }
        }
    }
    /// Signed activity for the nonnegative debit and credit totals.
    pub fn net(self) -> i128 {
        self.debit - self.credit
    }
}

#[derive(Clone, Debug)]
pub struct Reconstruction {
    /// Canonical identity of the chart underlying all accounts.
    pub chart: String,
    pub currency: String,
    pub entries: usize,
    /// True only when the opening entries and their posted corrections leave
    /// a nonzero balance on at least one account. Otherwise only gross
    /// activity is verified, never the closing balances.
    pub has_opening: bool,
    pub accounts: BTreeMap<String, Totals>,
    pub total: Totals,
    /// Included for explicit reports only. Validation needs aggregate amounts.
    pub details: BTreeMap<String, AccountDetail>,
}

#[derive(Clone, Debug)]
pub struct AccountDetail {
    pub name: String,
    pub postings: Vec<Posting>,
}

/// Gross postings on this account from one journal, in effective order.
#[derive(Clone, Debug)]
pub struct Posting {
    pub journal: String,
    pub source: String,
    pub effective_date: String,
    pub posted_at: String,
    pub amounts: Totals,
}

/// Reconcile one decoded trial against a complete company inventory. Supply
/// paths relative to the data root, including the file extension. Returns
/// Ok(None) for unkeyed trial lines or an undeclared source range. Callers must
/// validate schemas separately. All amounts are exact at the decoded precision.
pub fn reconstruct(
    trial: &Value,
    records: &[(&str, &Value)],
) -> Result<Option<Reconstruction>, &'static str> {
    let roots: Vec<_> = records
        .iter()
        .filter_map(|&(path, value)| {
            Some(Record {
                slug: schema_for_path(path)?,
                path,
                value,
            })
        })
        .collect();
    reconcile(&Index::new(&roots), trial, true)
}

fn keyed(lines: &[Value]) -> Check<bool> {
    let any = lines.iter().any(|l| !l["account_code"].is_null());
    require(
        !any || lines.iter().all(|l| valid_key(text(l, "account_code"))),
        "provide a nonblank account_code on every line of a keyed book",
    )?;
    Ok(any)
}

// Compare the actual lines rather than the net. A reversal cannot move an
// amount to a different account or silently change its source currency.
// Return whether this corrects an opening in the same period.
fn reversal(index: &Index<'_>, v: &Value) -> Check<bool> {
    let original = index.target(v, "reversal_of", "journal")?;
    require(
        v["source"] == "reversal"
            && original["status"] != "draft"
            && index.same_entity(v, original)
            && v["currency"] == original["currency"]
            && text(v, "posted_at") >= text(original, "posted_at")
            && text(v, "effective_date") >= text(original, "effective_date")
            && (v["status"] == "draft" || index.reversals.get(text(original, "id")) == Some(&1)),
        "reverse a posted journal only once, in the same entity and currency",
    )?;
    let mut previous = original;
    let mut seen = BTreeSet::from([text(v, "id")]);
    loop {
        require(
            seen.insert(text(previous, "id")),
            "journal reversals must not form a cycle",
        )?;
        if previous["reversal_of"].is_null() {
            break;
        }
        previous = index.target(previous, "reversal_of", "journal")?;
    }
    let legs = |entry: &Value, flip: bool| -> Check<_> {
        let mut result = Vec::new();
        for line in list(entry, "lines") {
            let debit = !line["debit"].is_null();
            let x = amount(&line[if debit { "debit" } else { "credit" }])?;
            let native = if line["original_amount"].is_null() {
                x
            } else {
                amount(&line["original_amount"])?
            };
            result.push((
                index.canonical(line, "account").to_owned(),
                text(line, "account_code").to_owned(),
                debit ^ flip,
                x,
                text(line, "original_currency").to_owned(),
                native,
                line["dimension"].to_string(),
            ));
        }
        result.sort_unstable();
        Ok(result)
    };
    require(
        legs(v, false)? == legs(original, true)?,
        "a reversal must exchange debits and credits on the original journal lines",
    )?;
    Ok(previous["source"] == "opening"
        && index.canonical(previous, "period") == index.canonical(v, "period"))
}

pub(super) struct Journal {
    pub(super) accounts: BTreeMap<String, Totals>,
    opening_activity: bool,
}

pub(super) fn journal(index: &Index<'_>, v: &Value) -> Check<Journal> {
    let date = text(v, "effective_date");
    let period = index.period(v, date)?;
    let lines = list(v, "lines");
    require(lines.len() >= 2, "journal requires at least two lines")?;
    let has_codes = keyed(lines)?;
    if period["status"] == "hard_close" && v["status"] != "draft" {
        require(
            !has_codes || period["closed_at"].is_string(),
            "a hard-closed period needs closed_at to verify keyed journal postings",
        )?;
        require(
            period["closed_at"]
                .as_str()
                .is_none_or(|d| text(v, "posted_at") <= d),
            "posting date is after hard close",
        )?;
    }
    let currency = text(v, "currency");
    let mut result = BTreeMap::<String, Totals>::new();
    let mut gross = Totals::default();
    let mut memo = Totals::default();
    let book = index.canonical(&lines[0], "account");
    let mut opening_activity = v["source"] == "opening";
    if has_codes {
        index.target(v, "entity", "entity")?;
        if v["source"] == "reversal" || !v["reversal_of"].is_null() {
            opening_activity = reversal(index, v)?;
        }
        if v["status"] == "reversed" {
            require(
                index.reversals.get(text(v, "id")) == Some(&1),
                "a reversed journal needs its posted reversal",
            )?;
        }
        if v["source"] == "opening" {
            require(
                v["effective_date"] == period["start"],
                "opening entries must be effective at period start",
            )?;
        }
    }
    for line in lines {
        let coa = index.chart(v, line, date)?;
        require(
            text(coa, "id") == book && coa["currency"] == currency,
            "use one chart per entry and post in its currency",
        )?;
        let debit = !line["debit"].is_null();
        require(
            debit == line["credit"].is_null(),
            "each line needs exactly one debit or credit",
        )?;
        let x = amount(&line[if debit { "debit" } else { "credit" }])?;
        require(x > 0, "journal amounts must be positive")?;
        let posting = Totals::side(debit, x);
        gross.accumulate(posting)?;
        let original = line["original_currency"].as_str().unwrap_or(currency);
        // A currency exchange can move value between EUR and USD accounts.
        // Check each original leg against its conversion, then balance the
        // converted debits and credits in the common posting currency.
        if ["original_currency", "original_amount", "fx_rate"]
            .iter()
            .any(|k| !line[k].is_null())
        {
            require(
                line["original_currency"].is_string(),
                "specify the original currency, amount and FX rate together",
            )?;
            let n = amount(&line["original_amount"])?;
            let rate = amount(&line["fx_rate"])?;
            converted(n, rate, x)?;
            require(
                original != currency || rate == SCALE,
                "same currency requires an FX rate of one",
            )?;
        }
        if has_codes {
            let code = text(line, "account_code");
            let a = index.account(coa, code)?;
            if a["account_type"] == "memo" {
                memo.accumulate(posting)?;
            }
            if v["source"] == "opening" {
                require(
                    matches!(
                        text(a, "account_type"),
                        "asset"
                            | "liability"
                            | "equity"
                            | "contra_asset"
                            | "contra_liability"
                            | "contra_equity"
                    ),
                    "opening entries must carry balance sheet accounts",
                )?;
            }
            require(
                active(a, "opened", "closed", date)
                    && (a["status"] == "active" || a["closed"].is_string()),
                "account must be open on the effective date",
            )?;
            require(
                original == currency || a["currency_scope"] == "any",
                "this account does not accept foreign amounts",
            )?;
            result
                .entry(code.to_owned())
                .or_default()
                .accumulate(posting)?;
        }
    }
    require(
        gross.net() == 0,
        "journal debits and credits must balance exactly in the posting currency",
    )?;
    require(
        memo.net() == 0,
        "off-balance-sheet memo lines must balance separately from financial lines",
    )?;
    Ok(Journal {
        accounts: result,
        opening_activity,
    })
}

pub(super) fn check(index: &Index<'_>, v: &Value) -> Check<Option<Reconstruction>> {
    reconcile(index, v, false)
}

// A later cash position can have a different generation cutoff, but it
// must use the same book, accounting period and balance date as the trial.
pub(super) fn in_scope(index: &Index<'_>, trial: &Value, chart: &str, j: &Value) -> bool {
    j["status"] != "draft"
        && index.same_entity(trial, j)
        && index.canonical(j, "period") == index.canonical(trial, "period")
        && text(j, "effective_date") <= text(trial, "as_of")
        && list(j, "lines")
            .iter()
            .any(|line| index.canonical(line, "account") == chart)
}

fn dates(entry: &Value) -> (&str, &str) {
    (text(entry, "effective_date"), text(entry, "posted_at"))
}

fn reconcile(index: &Index<'_>, v: &Value, trace: bool) -> Check<Option<Reconstruction>> {
    let mut details = BTreeMap::new();
    let as_of = text(v, "as_of");
    let generated = text(v, "generated_at");
    let p = index.period(v, as_of)?;
    period(index, p)?;
    require(
        as_of <= generated,
        "trial generation date precedes the balance date",
    )?;
    let lines = list(v, "lines");
    let has_codes = keyed(lines)?;
    let mut stated = BTreeMap::new();
    let mut total = Totals::default();
    let mut book = None;
    for line in lines {
        let coa = index.chart(v, line, as_of)?;
        let current = Totals {
            debit: amount(&line["debit_total"])?,
            credit: amount(&line["credit_total"])?,
        };
        require(
            current.debit >= 0 && current.credit >= 0,
            "trial totals must be nonnegative",
        )?;
        total.accumulate(current)?;
        let ending = amount(&line["ending_balance"])?;
        if has_codes {
            let code = text(line, "account_code");
            let a = index.account(coa, code)?;
            require(
                text(a, "opened") <= as_of,
                "trial references an account that has not opened",
            )?;
            require(
                ending == 0 || a["closed"].as_str().is_none_or(|d| as_of <= d),
                "an account closed before the trial date cannot carry an ending balance",
            )?;
            require(
                stated.insert(code, (current, ending)).is_none(),
                "duplicate account in the trial balance",
            )?;
            require(
                book.is_none_or(|chart: &Value| chart["id"] == coa["id"]),
                "use one chart per trial balance",
            )?;
            if trace {
                details.insert(
                    code.to_owned(),
                    AccountDetail {
                        name: text(a, "name").to_owned(),
                        postings: Vec::new(),
                    },
                );
            }
            book = Some(coa);
        }
    }
    require(
        total.net() == 0,
        "trial debit totals must equal credit totals exactly",
    )?;
    let range = &v["derived_from_journal_range"];
    if !has_codes || range.is_null() {
        return Ok(None);
    }
    let coa = book.ok_or("no accounts in the trial balance")?;
    chart(coa)?;
    let currency = text(coa, "currency");
    let mut entries: Vec<_> = index
        .journals
        .iter()
        .copied()
        .filter(|j| text(j, "posted_at") <= generated && in_scope(index, v, text(coa, "id"), j))
        .collect();
    // IDs stabilize display order. They do not establish which of two
    // journals with the same effective and posting dates came first.
    entries.sort_by_key(|j| (dates(j), text(j, "id")));
    let first = entries
        .first()
        .ok_or("journal range contains no posted entries for this trial")?;
    let last = entries.last().ok_or("journal range has no ending entry")?;
    let start = index.target(range, "first_entry", "journal")?;
    let end = index.target(range, "last_entry", "journal")?;
    let included = |target: &Value| entries.iter().any(|j| j["id"] == target["id"]);
    require(
        dates(start) == dates(first)
            && dates(end) == dates(last)
            && included(start)
            && included(end)
            && (entries.len() == 1 || start["id"] != end["id"]),
        "trial range must cover all posted journal entries for the period through the snapshot",
    )?;
    let mut actual = BTreeMap::<String, Totals>::new();
    let mut seen = BTreeSet::new();
    let mut openings = BTreeMap::<String, Totals>::new();
    let first_post = entries
        .iter()
        .filter(|j| j["source"] != "opening")
        .map(|j| text(j, "posted_at"))
        .min();
    for entry in &entries {
        require(
            seen.insert(text(entry, "id"))
                && matches!(text(entry, "status"), "posted" | "reversed")
                && entry["currency"] == currency,
            "journal entries must be unique and posted in the chart currency",
        )?;
        if entry["source"] == "opening" {
            require(
                first_post.is_none_or(|first| text(entry, "posted_at") <= first),
                "post opening balances on or before regular activity",
            )?;
        }
        let activity = journal(index, entry)?;
        require(
            !activity.accounts.is_empty(),
            "keyed trial requires journal account codes",
        )?;
        for (code, sum) in activity.accounts {
            if activity.opening_activity {
                openings.entry(code.clone()).or_default().accumulate(sum)?;
            }
            if let Some(detail) = details.get_mut(&code) {
                detail.postings.push(Posting {
                    journal: text(entry, "id").to_owned(),
                    source: text(entry, "source").to_owned(),
                    effective_date: text(entry, "effective_date").to_owned(),
                    posted_at: text(entry, "posted_at").to_owned(),
                    amounts: sum,
                });
            }
            actual.entry(code).or_default().accumulate(sum)?;
        }
    }
    // Only the entries visible at this cutoff count. A subsequent reversal
    // cannot invalidate an earlier snapshot, and a fully offset opening is
    // insufficient evidence of the prior balances.
    let opening = openings.values().any(|pair| pair.net() != 0);
    require(
        actual.len() == stated.len()
            && actual.iter().all(|(code, sum)| {
                stated
                    .get(code.as_str())
                    .is_some_and(|(pair, end)| pair == sum && (!opening || sum.net() == *end))
            }),
        "trial lines must match each account's journal debits, credits and any opening-based ending balance",
    )?;
    Ok(Some(Reconstruction {
        chart: text(coa, "id").into(),
        currency: currency.into(),
        entries: entries.len(),
        has_opening: opening,
        accounts: actual,
        details,
        total,
    }))
}
