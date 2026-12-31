//! Schedules state which period or snapshot their balances came from.
//! Check only explicit links. Never infer one from a date or description.
use super::{Check, Index, active, add, amount, list, require, text, trial};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn forecast(index: &Index<'_>, v: &Value) -> Check {
    let as_of = text(v, "as_of");
    let periods = list(v, "periods");
    require(!periods.is_empty(), "cash forecast needs a period")?;
    let mut opening = None;
    if !v["source_position_ref"].is_null() {
        let position = index.target(v, "source_position_ref", "cash-position")?;
        require(
            index.same_entity(position, v)
                && position["reporting_currency"] == v["currency"]
                && text(position, "as_of") <= as_of
                && text(position, "generated_at") <= as_of,
            "forecast source must be a prior or current position in the same currency and entity",
        )?;
        opening = Some(amount(&position["total_reporting_currency"]["amount"])?);
    }
    let mut previous = "";
    for p in periods {
        let date = text(p, "date");
        require(
            as_of <= date && previous < date,
            "forecast period dates must advance from the forecast date",
        )?;
        previous = date;
        let mut balance = amount(&p["opening_cash"])?;
        require(
            opening.is_none_or(|x| x == balance),
            "forecast opening cash must match the source position or prior closing cash",
        )?;
        for key in ["inflows", "outflows"] {
            for line in list(p, key) {
                let flow = amount(&line["amount"])?;
                require(
                    flow >= 0,
                    "use positive inflows and outflows for cash forecasts",
                )?;
                balance = add(balance, if key == "inflows" { flow } else { -flow })?;
            }
        }
        require(
            balance == amount(&p["closing_cash"])?,
            "forecast closing cash must equal opening cash plus receipts less payments",
        )?;
        require(
            p["restricted_carve_outs"].is_null() || amount(&p["restricted_carve_outs"])? >= 0,
            "forecast restricted cash cannot be negative",
        )?;
        opening = Some(balance);
    }
    Ok(())
}

// One posted entry may release several schedules. Check net activity per
// account so that moving both sides through the same account, or padding
// the journal with memo lines, cannot inflate the amount available.
#[derive(Default)]
pub(super) struct Release {
    remaining: i128,
    deferred_revenue: i128,
    prepaid_expense: i128,
}

impl Release {
    fn from_entry(index: &Index<'_>, j: &Value) -> Check<Self> {
        let activity = trial::journal(index, j)?.accounts;
        let lines = list(j, "lines");
        if activity.is_empty() {
            // Legacy unkeyed entries support only the gross allocation limit.
            let gross = lines
                .iter()
                .filter(|l| !l["debit"].is_null())
                .try_fold(0, |sum, l| add(sum, amount(&l["debit"])?))?;
            return Ok(Self {
                remaining: gross,
                deferred_revenue: gross,
                prepaid_expense: gross,
            });
        }
        let chart = index.target(&lines[0], "account", "coa")?;
        let (mut debits, mut liability, mut income, mut expense, mut asset) = (0, 0, 0, 0, 0);
        for (code, totals) in activity {
            let account = index.account(chart, &code)?;
            let net = totals.net();
            let debit = net.max(0);
            let credit = (-net).max(0);
            match text(account, "account_type") {
                "memo" => continue,
                "liability" | "contra_liability" => liability = add(liability, debit)?,
                "income" | "contra_income" => income = add(income, credit)?,
                "expense" | "contra_expense" => expense = add(expense, debit)?,
                "asset" | "contra_asset" => asset = add(asset, credit)?,
                _ => {}
            }
            debits = add(debits, debit)?;
        }
        Ok(Self {
            remaining: debits,
            deferred_revenue: liability.min(income),
            prepaid_expense: expense.min(asset),
        })
    }

    fn allocate(&mut self, kind: &str, x: i128) -> Check {
        require(
            x <= self.remaining,
            "accrual allocations exceed the posted release",
        )?;
        let direction = match kind {
            "deferred_revenue" => Some(&mut self.deferred_revenue),
            "prepaid_expense" => Some(&mut self.prepaid_expense),
            // Accrued amounts can be settled against cash or receivables/payables.
            _ => None,
        };
        if let Some(cap) = direction {
            require(
                x <= *cap,
                "release lacks the required balance sheet and income statement postings",
            )?;
            *cap -= x;
        }
        self.remaining -= x;
        Ok(())
    }
}

pub(super) fn accrual<'a>(
    index: &Index<'a>,
    v: &Value,
    allocated: &mut BTreeMap<&'a str, Release>,
) -> Check {
    let total = amount(&v["total_amount"]["amount"])?;
    let start = text(v, "start");
    let end = text(v, "end");
    require(
        total > 0 && start <= end,
        "accrual needs a positive amount and an ordered recognition window",
    )?;
    let mut scheduled = 0;
    let mut posted = 0;
    let mut periods = BTreeSet::new();
    for row in list(v, "release_periods") {
        let p = index.target(row, "period", "accounting-period")?;
        let x = amount(&row["amount"])?;
        require(
            x >= 0
                && index.same_entity(p, v)
                && text(p, "end") >= start
                && text(p, "start") <= end
                && periods.insert(text(p, "id")),
            "use one nonnegative release per matching period in the recognition window",
        )?;
        scheduled = add(scheduled, x)?;
        if !row["gl_entry"].is_null() {
            let j = index.target(row, "gl_entry", "journal")?;
            let id = text(j, "id");
            let reversed = j["status"] == "reversed" || index.reversals.contains_key(id);
            require(
                index.same_entity(j, v)
                    && index.canonical(j, "period") == text(p, "id")
                    && active(v, "start", "end", text(j, "effective_date"))
                    && j["currency"] == v["total_amount"]["currency"]
                    && j["source"] == "accrual_release"
                    && j["status"] != "draft"
                    && (!reversed || v["status"] == "reversed"),
                "accrual release needs its posted journal in the same currency, entity and period",
            )?;
            use std::collections::btree_map::Entry;
            let release = match allocated.entry(id) {
                Entry::Vacant(slot) => slot.insert(Release::from_entry(index, j)?),
                Entry::Occupied(slot) => slot.into_mut(),
            };
            release.allocate(text(v, "kind"), x)?;
            posted = add(posted, x)?;
        }
    }
    require(
        scheduled == total,
        "scheduled releases must sum to the accrual total",
    )?;
    let balance = amount(&v["current_balance"])?;
    if v["status"] == "reversed" {
        require(balance == 0, "a reversed schedule has no remaining balance")?;
    } else {
        require(
            balance == total - posted
                && match text(v, "status") {
                    "released" => posted == total,
                    "partially_released" => posted > 0 && posted < total,
                    "active" => posted < total,
                    _ => false,
                },
            "accrual balance and status must agree with posted releases",
        )?;
    }
    Ok(())
}
