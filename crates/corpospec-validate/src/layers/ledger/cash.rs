use super::{Check, Index, active, add, amount, converted, list, require, text, trial, valid_key};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn registry(v: &Value) -> Check {
    let mut keys = BTreeSet::new();
    for a in list(v, "accounts") {
        if !a["key"].is_null() {
            require(
                a["closed"].as_str().is_none_or(|d| text(a, "opened") <= d),
                "bank account closes before it opens",
            )?;
            let key = text(a, "key");
            require(
                valid_key(key) && keys.insert(key),
                "bank keys must be nonblank and unique within the registry",
            )?;
        }
    }
    Ok(())
}

fn bank<'a>(
    registry: &'a Value,
    v: &Value,
    currency: &str,
    date: &str,
) -> Check<Option<&'a Value>> {
    let accounts = list(registry, "accounts");
    if v["account_key"].is_null() && accounts.iter().all(|a| a["key"].is_null()) {
        return Ok(None);
    }
    let key = text(v, "account_key");
    let mut matches = accounts.iter().filter(|a| text(a, "key") == key);
    let account = matches
        .next()
        .ok_or("choose a valid bank account_key in the referenced registry")?;
    require(
        valid_key(key) && matches.next().is_none(),
        "account_key must identify exactly one bank account",
    )?;
    require(
        account["currency"] == currency
            && active(account, "opened", "closed", date)
            && (account["status"] == "active" || account["closed"].is_string()),
        "bank account must match the currency and be open on the stated date",
    )?;
    Ok(Some(account))
}

pub(super) fn transaction(index: &Index<'_>, v: &Value) -> Check {
    let registry = index.target(v, "bank_account", "bank-account")?;
    for field in ["value_date", "booking_date"] {
        bank(registry, v, text(v, "currency"), text(v, field))?;
    }
    Ok(())
}

pub(super) fn account(index: &Index<'_>, v: &Value) -> Check {
    if v["registry"].is_null() {
        return require(
            v["account_key"].is_null(),
            "account_key needs a bank registry",
        );
    }
    let registry = index.target(v, "registry", "bank-account")?;
    if bank(registry, v, text(v, "currency"), text(v, "opened"))?.is_some() {
        require(
            index.same_entity(v, registry),
            "cash account and bank key must select the same account and entity",
        )?;
    }
    Ok(())
}

fn money(v: &Value, ccy: &str, x: i128) -> Check {
    require(
        v["currency"] == ccy && amount(&v["amount"])? == x,
        "cash totals must match the balances in the reported currency",
    )
}

// Validate the full feed, including quotes not yet used by cash positions.
pub(super) fn rates(table: &Value) -> Check {
    let mut quotes = BTreeSet::new();
    for row in list(table, "rates") {
        let key = (
            text(row, "currency"),
            text(row, "date"),
            text(row, "rate_type"),
        );
        let price = amount(&row["rate"])?;
        require(
            price > 0 && quotes.insert(key),
            "expected one positive quote per currency, date and rate type",
        )?;
        require(
            row["currency"] != table["base_currency"] || price == trial::SCALE,
            "same currency requires an FX rate of one",
        )?;
    }
    Ok(())
}

// A direct quote gives units of foreign currency per base. An indirect
// quote gives units of base per foreign currency. Allow either orientation.
fn quote(index: &Index<'_>, line: &Value, date: &str, rate: i128) -> Check {
    let table = index.target(line, "fx_rate_source", "fx-rate-table")?;
    let from = text(line, "ledger_currency");
    let to = text(line, "reporting_currency");
    let base = text(table, "base_currency");
    require(
        base == from || base == to,
        "FX source must quote the selected currency pair",
    )?;
    let foreign = if base == from { to } else { from };
    let direct = (base == from) == (table["quote_basis"] == "direct");
    let candidates: Vec<_> = list(table, "rates")
        .iter()
        .filter(|row| row["currency"] == foreign && text(row, "date") <= date)
        .collect();
    let day = candidates
        .iter()
        .map(|r| text(r, "date"))
        .max()
        .ok_or("no applicable FX quote by the balance date")?;
    let mut matching = false;
    for row in candidates.into_iter().filter(|r| r["date"] == day) {
        let price = amount(&row["rate"])?;
        matching |= if direct {
            rate == price
        } else {
            converted(rate, price, trial::SCALE).is_ok()
        };
    }
    require(
        matching,
        "cash FX rate must match the latest applicable quote",
    )
}
fn sum<'a>(map: &mut BTreeMap<&'a str, i128>, key: &'a str, x: i128) -> Check {
    let prior = map.entry(key).or_default();
    *prior = add(*prior, x)?;
    Ok(())
}

// A historical trial can support a later cash snapshot only if subsequent
// postings through that snapshot's cutoff leave each cash balance unchanged.
fn check_cash_cutoff(index: &Index<'_>, source: &Value, chart: &str, cutoff: &str) -> Check {
    let generated = text(source, "generated_at");
    if generated == cutoff {
        return Ok(());
    }
    let coa = index.lookup(chart, "coa")?;
    let mut changes = BTreeMap::new();
    for &entry in &index.journals {
        let posted = text(entry, "posted_at");
        if posted <= generated || posted > cutoff || !trial::in_scope(index, source, chart, entry) {
            continue;
        }
        let activity = trial::journal(index, entry)?;
        require(
            !activity.accounts.is_empty(),
            "provide account codes to check cash postings after the trial cutoff",
        )?;
        for (code, movement) in activity.accounts {
            let account = index.account(coa, &code)?;
            if account["cash_classification"].is_string() {
                sum(&mut changes, text(account, "code"), movement.net())?;
            }
        }
    }
    require(
        changes.values().all(|n| *n == 0),
        "refresh the linked trial to include cash postings through the position's generation date",
    )
}

fn tie_to_trial(index: &Index<'_>, v: &Value, mut classes: BTreeMap<&str, i128>) -> Check {
    let source = index.target(v, "trial_balance", "trial-balance")?;
    require(
        index.same_entity(source, v)
            && source["as_of"] == v["as_of"]
            && text(source, "generated_at") <= text(v, "generated_at"),
        "cash position and trial must cover the same entity and date",
    )?;
    let result = trial::check(index, source)?
        .ok_or("cash verification needs trial account codes and a journal range")?;
    require(
        result.has_opening && result.currency == v["reporting_currency"],
        "cash verification requires an opening entry and a trial in the reporting currency",
    )?;
    check_cash_cutoff(index, source, &result.chart, text(v, "generated_at"))?;
    let mut ledger = BTreeMap::new();
    for line in list(source, "lines") {
        let chart = index.target(line, "account", "coa")?;
        if let Some(class) =
            index.account(chart, text(line, "account_code"))?["cash_classification"].as_str()
        {
            sum(&mut ledger, class, amount(&line["ending_balance"])?)?;
        }
    }
    require(
        !ledger.is_empty(),
        "mark the chart's cash accounts with cash_classification",
    )?;
    classes.retain(|_, x| *x != 0);
    ledger.retain(|_, x| *x != 0);
    require(
        classes == ledger,
        "cash position differs from the trial by cash classification",
    )
}

pub(super) fn position(index: &Index<'_>, v: &Value) -> Check {
    let date = text(v, "as_of");
    let ccy = text(v, "reporting_currency");
    require(
        date <= text(v, "generated_at"),
        "cash position was generated before its balance date",
    )?;
    let mut native = BTreeMap::new();
    let mut classes = BTreeMap::new();
    let mut used = BTreeSet::new();
    let mut total = 0;
    let mut restricted = 0;
    for line in list(v, "balances") {
        let registry = index.target(line, "account_ref", "bank-account")?;
        require(
            index.same_entity(registry, v),
            "bank registry must belong to this entity",
        )?;
        let unit = text(line, "ledger_currency");
        let classification = text(line, "classification");
        if let Some(a) = bank(registry, line, unit, date)? {
            require(
                used.insert((text(registry, "id"), text(a, "key"))),
                "duplicate bank balance",
            )?;
            if matches!(text(a, "type"), "tax-reserve" | "escrow") {
                require(
                    matches!(
                        classification,
                        "tax_reserve" | "escrow" | "collateral" | "restricted"
                    ),
                    "restricted bank account cannot be counted as available cash",
                )?;
            }
        } else {
            require(
                v["trial_balance"].is_null(),
                "linked positions need keyed bank balances",
            )?;
        }
        let base = amount(&line["ledger_balance"])?;
        let rate = amount(&line["fx_rate"])?;
        let converted_amount = amount(&line["reporting_balance"])?;
        require(
            line["reporting_currency"] == ccy && (unit != ccy || rate == trial::SCALE),
            "use the position's reporting currency and a rate of one for matching currencies",
        )?;
        converted(base, rate, converted_amount)?;
        if !line["fx_rate_source"].is_null() && unit != ccy {
            quote(index, line, date, rate)?;
        }
        sum(&mut native, unit, base)?;
        sum(&mut classes, classification, converted_amount)?;
        total = add(total, converted_amount)?;
        if matches!(
            classification,
            "tax_reserve" | "escrow" | "collateral" | "restricted"
        ) {
            restricted = add(restricted, converted_amount)?;
        }
    }
    for line in list(v, "total_by_currency") {
        require(
            native.remove(text(line, "currency")) == Some(amount(&line["amount"])?),
            "currency total must match its bank balances exactly once",
        )?;
    }
    require(native.is_empty(), "missing total for a ledger currency")?;
    money(&v["total_reporting_currency"], ccy, total)?;
    let floor = &v["minimum_cash_policy_floor"];
    if !floor.is_null() {
        amount(&floor["amount"])?;
        require(
            floor["currency"] == ccy,
            "compare the cash policy floor in the position's reporting currency",
        )?;
    }
    if !v["restricted_cash_total"].is_null() {
        money(&v["restricted_cash_total"], ccy, restricted)?;
    }
    let mut entries = BTreeSet::new();
    for id in list(v, "journal_entries") {
        let j = index.lookup(id.as_str().unwrap_or_default(), "journal")?;
        require(
            entries.insert(text(j, "id"))
                && index.same_entity(v, j)
                && j["status"] != "draft"
                && text(j, "effective_date") <= date
                && text(j, "posted_at") <= text(v, "generated_at"),
            "cash evidence must be posted for this entity by the snapshot",
        )?;
    }
    if !v["trial_balance"].is_null() {
        tie_to_trial(index, v, classes)?;
    }
    Ok(())
}
