//! Reconstruct ordinary invoice evidence from a validated company snapshot.
//! A bank-only target can constrain a possible allocation in Layer 4.
//! It never supplies the amount of an application here.
mod book;
mod signals;
mod statement;
use super::{
    Check, Index, NANO, Record, active, check_invoice_lines, credits::Credit, decimal, invoice_due,
    rows, text,
};
use crate::{ValidationError, ValidationResult, schemas};
pub use book::*;
use chrono::{Datelike, NaiveDate};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, &'static str>;
type Key<'a> = (&'a str, &'a str);

fn day(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && !raw.starts_with("0000") && d.to_string() == raw)
        .ok_or("Expected a date in YYYY-MM-DD format.")
}

fn currency(v: &Value) -> Result<&str> {
    v["currency"]
        .as_str()
        .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
        .ok_or("Invalid currency.")
}

fn local<'a>(index: &Index<'a>, key: &str, slug: &str) -> Result<&'a Value> {
    let bad = "Resolve ambiguous or missing company records before reviewing collections.";
    let &(kind, doc) = index.by_ref.get(key).ok_or(bad)?;
    let id = doc["id"].as_str().ok_or(bad)?;
    if kind != slug
        || id.trim().is_empty()
        || [key, id]
            .iter()
            .any(|k| k.contains(':') || index.ambiguous.contains(k))
        || !index
            .by_ref
            .get(id)
            .is_some_and(|(_, other)| std::ptr::eq(*other, doc))
    {
        return Err(bad);
    }
    Ok(doc)
}

fn owner<'a>(index: &Index<'a>, key: &str) -> Result<&'a str> {
    Ok(text(&local(index, key, "entity")?["id"]))
}

fn plan(index: &Index<'_>, v: &Value, issuer: &str, issued: bool) -> Plan {
    if !issued {
        return Plan::Supplier;
    }
    let Ok(customer) = local(index, text(&v["customer"]), "customer") else {
        return Plan::NoCustomer;
    };
    let Some(key) = customer["pricing_plan_ref"].as_str() else {
        return Plan::NotListed;
    };
    let Ok(record) = local(index, key, "pricing-plan") else {
        return Plan::Unresolved;
    };
    if owner(index, text(&record["entity"])) != Ok(issuer) {
        Plan::DifferentOwner
    } else if record["currency"] != v["currency"] {
        Plan::DifferentCurrency
    } else if !active(
        record,
        "effective_from",
        "effective_to",
        text(&v["issued_at"]),
    ) {
        Plan::OutsideDates
    } else {
        Plan::Aligned
    }
}

struct Document<'a> {
    key: Key<'a>,
    party: Option<&'a Value>,
    row: Invoice,
    // Keep source identities and evidence for independent payments internal.
    individual_matches: usize,
}

fn document<'a>(
    index: &Index<'a>,
    v: &'a Value,
    key: Key<'a>,
    number: usize,
    issued: bool,
    opened: NaiveDate,
) -> Result<Document<'a>> {
    // Layer 4 permits a standalone invoice without payment evidence. Its
    // declared value still has to reconcile before it can enter this report.
    let mut errors = Vec::new();
    check_invoice_lines(
        v,
        &mut Check {
            path: "invoice",
            errors: &mut errors,
        },
    );
    if !errors.is_empty() || rows(&v["lines"]).is_empty() {
        return Err("Check invoice lines, net, tax and gross before reviewing collections.");
    }
    for line in rows(&v["lines"]) {
        let net = Amount::read(&line["total_net"])?.0;
        let tax = Amount::read(&line["vat_amount"])?.0;
        let rate = Amount::read(&line["vat_rate"])?.0;
        if rate < 0 || (tax != 0 && (rate == 0 || net.signum() != tax.signum())) {
            return Err("Check tax direction and rate on the invoice line.");
        }
    }
    let gross = Amount::read(&v["total_gross"])?;
    let payable = Amount(invoice_due(v).ok_or("Check invoice withholding.")?);
    if payable.0 < 0 || payable > gross {
        return Err("Unsupported payable amount.");
    }
    if payable < gross {
        // This review supports withholding on at most the ordinary gross.
        // Divide before multiplying so intermediate amounts cannot overflow.
        let rate = Amount::read(&v["withholding_tax"]["rate_pct"])?.0;
        let base = 100 * NANO;
        let bound = (gross.0 / base) * rate + (gross.0 % base) * rate / base;
        if gross.0 - payable.0 > bound {
            return Err(
                "Withholding exceeds the stated rate on gross. Review the tax basis and rounding separately.",
            );
        }
    }
    let party = if issued { "customer" } else { "vendor" };
    Ok(Document {
        key,
        party: local(index, text(&v[party]), party).ok(),
        individual_matches: 0,
        row: Invoice {
            number,
            issued,
            opened,
            due: day(text(&v["due_at"]))?,
            plan: plan(index, v, key.0, issued),
            gross,
            withheld: Amount(gross.0 - payable.0),
            payable,
            applied: Amount::default(),
            supported: Amount::default(),
            outstanding: Amount::default(),
            days_past_due: 0,
            external_links: 0,
            applications: Vec::new(),
        },
    })
}

/// Review one full schema- and domain-validated company. Include the
/// registered paths and values for all entities, regardless of filter.
/// The filter is applied after matching. Never round or pool currencies.
pub fn review<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
) -> ValidationResult<Review> {
    let mut docs = Vec::new();
    for (path, value) in records {
        if docs.len() >= 50_000 {
            return Err(ValidationError::msg("Limit the company to 50,000 records."));
        }
        let slug = schemas::schema_for_path(path)
            .ok_or_else(|| ValidationError::msg("Use registered company records."))?;
        docs.push(Record { path, value, slug });
    }
    docs.sort_unstable_by_key(|r| r.path);
    project(&docs, as_of, entity, |_, _| {}).map_err(ValidationError::msg)
}

#[derive(Default)]
struct Register<'a> {
    books: BTreeMap<Key<'a>, Book>,
    invoices: BTreeMap<&'a str, Document<'a>>,
    claims: BTreeMap<&'a str, BTreeMap<&'a str, Amount>>,
    excluded: BTreeSet<&'a str>,
    drafts: BTreeSet<&'a str>,
    fx: BTreeSet<&'a str>,
    journal_links: BTreeSet<&'a str>,
}

// Index every invoice application before looking at any statement or
// narrowing to an owner. The payment amount belongs to the invoice currency.
fn register<'a>(
    records: &[Record<'a>],
    index: &Index<'a>,
    date: NaiveDate,
    select: Option<&str>,
) -> Result<Register<'a>> {
    let mut reg = Register::default();
    let mut next = 0;
    let mut supplier_numbers = BTreeSet::new();
    for r in records
        .iter()
        .filter(|r| matches!(r.slug, "invoice-issued" | "invoice-received"))
    {
        let v = r.value;
        let issued = r.slug == "invoice-issued";
        let opened = day(text(&v[if issued { "issued_at" } else { "received_at" }]))?;
        if opened > date {
            continue;
        }
        let key = (owner(index, text(&v["entity"]))?, currency(v)?);
        let id = text(&v["id"]);
        local(index, id, r.slug)?;
        let book = reg.books.entry(key).or_default();
        for target in rows(&v["journal_entries"]) {
            reg.journal_links.insert(index.id(target));
        }
        if v["status"] == "draft" {
            for application in rows(&v["payments"]) {
                reg.drafts
                    .insert(index.id(&application["bank_transaction"]));
            }
            book.drafts += 1;
            continue;
        }
        let eligible = if Credit::new(v, index, issued).is_some() {
            book.credits += 1;
            false
        } else if v["status"] == "written_off" {
            book.written_off += 1;
            false
        } else {
            true
        };
        let mut external = 0;
        for application in rows(&v["payments"]) {
            let name = text(&application["bank_transaction"]);
            if name.contains(':') {
                external += 1;
                continue;
            }
            let target = local(index, name, "bank-transaction")?;
            let bank_id = text(&target["id"]);
            if !eligible {
                reg.excluded.insert(bank_id);
                continue;
            }
            let rate = &application["fx_rate"];
            if !rate.is_null() && decimal(rate, NANO) != Some(NANO) {
                reg.fx.insert(bank_id);
            }
            let amount = Amount::read(&application["amount"])?;
            if !amount.positive()
                || reg
                    .claims
                    .entry(bank_id)
                    .or_default()
                    .insert(id, amount)
                    .is_some()
            {
                return Err("Check duplicated or nonpositive invoice applications.");
            }
        }
        if !issued && eligible {
            let number = text(&v["supplier_invoice_number"]).trim();
            let vendor = index.id(&v["vendor"]);
            if !super::stock::visible_label(number)
                || !supplier_numbers.insert((key.0, vendor, opened.year(), number))
            {
                return Err(
                    "Check the supplier invoice number. Expected one visible number per vendor, owner and receipt year.",
                );
            }
        }
        if eligible {
            if select.is_none_or(|id| id == key.0) {
                next += 1;
            }
            let mut item = document(index, v, key, next, issued, opened)?;
            item.row.external_links = external;
            if reg.invoices.insert(id, item).is_some() {
                return Err("Duplicate invoice ID.");
            }
        }
    }

    Ok(reg)
}

// Only the internal transition review can use source identities. Never put
// them on a serializable report. Discard all candidates if projection fails.
pub(in crate::layers) fn individual_payments<'a>(
    records: &[Record<'a>],
    through: &str,
) -> Result<BTreeSet<&'a str>> {
    let mut matched = BTreeSet::new();
    project(records, through, None, |id, item| {
        let row = &item.row;
        if row.gross.positive()
            && row.supported == row.gross
            && row.external_links == 0
            && item.individual_matches == row.applications.len()
        {
            matched.insert(id);
        }
    })?;
    Ok(matched)
}

fn project<'a>(
    records: &[Record<'a>],
    as_of: &str,
    entity: Option<&str>,
    mut inspect: impl FnMut(&'a str, &Document<'a>),
) -> Result<Review> {
    if records.len() > 50_000 {
        return Err("Limit the company to 50,000 records.");
    }
    if !records.iter().any(|r| r.slug == "manifest") || !records.iter().any(|r| r.slug == "entity")
    {
        return Err("Supply a company manifest and local legal entity.");
    }
    let date = day(as_of)?;
    let index = Index::new(records);
    let select = entity.map(|key| owner(&index, key)).transpose()?;
    let Register {
        mut books,
        mut invoices,
        mut claims,
        excluded,
        drafts,
        fx,
        journal_links,
    } = register(records, &index, date, select)?;
    let journals = statement::JournalHints::new(records, &index, date, journal_links)?;
    let signals = signals::Signals::new(records, &index, date)?;
    let mut number = 0;
    for r in records.iter().filter(|r| r.slug == "bank-transaction") {
        let v = r.value;
        let booked = day(text(&v["booking_date"]))?;
        let valued = day(text(&v["value_date"]))?;
        if booked > date || valued > date {
            continue;
        }
        let registry = local(&index, text(&v["bank_account"]), "bank-account")?;
        let key = (owner(&index, text(&registry["entity"]))?, currency(v)?);
        if select.is_some_and(|id| id != key.0) {
            continue;
        }
        let id = text(&v["id"]);
        local(&index, id, r.slug)?;
        number += 1;
        let applications = claims.remove(id).unwrap_or_default();
        let amount = Amount::read(&v["amount"])?;
        let bank = statement::Bank {
            index: &index,
            v,
            key,
            amount,
            journals: &journals,
        };
        let state = bank.classify(
            &invoices,
            &applications,
            excluded.contains(id),
            fx.contains(id),
        )?;
        let state = match state {
            _ if drafts.contains(id) => Match::DraftApplication,
            Match::Matched | Match::CounterpartyReview => signals.flag(v).unwrap_or(state),
            _ => state,
        };
        let row = Statement {
            number,
            booked,
            valued,
            amount,
            state,
        };
        let book = books.entry(key).or_default();
        let individual = state == Match::Matched && applications.len() == 1;
        for (invoice, n) in applications {
            let document = invoices
                .get_mut(invoice)
                .ok_or("Missing application target.")?;
            if individual {
                document.individual_matches += 1;
            }
            let item = &mut document.row;
            item.applied.add(n)?;
            item.applications.push(Application {
                statement: number,
                amount: n,
            });
            if row.supported() {
                item.supported.add(n)?;
                let side = if item.issued {
                    &mut book.receivables
                } else {
                    &mut book.payables
                };
                if booked > item.due {
                    side.booked_after_due.add(n)?;
                }
                if valued > item.due {
                    side.valued_after_due.add(n)?;
                }
            }
        }
        book.bank(row)?;
    }
    for (id, item) in invoices {
        inspect(id, &item);
        books.entry(item.key).or_default().total(item.row, date)?;
    }
    let mut last = None;
    let mut issuer = 0;
    let mut included = Vec::new();
    for ((entity, ccy), mut book) in books {
        if select.is_some_and(|id| id != entity) {
            continue;
        }
        if last != Some(entity) {
            issuer += 1;
            last = Some(entity);
        }
        book.issuer = issuer;
        book.currency = ccy.to_owned();
        book.invoices.sort_by_key(|i| (i.due, i.number));
        book.statements.sort_by_key(|s| (s.booked, s.number));
        included.push(book);
    }
    let passed = included.iter().all(Book::complete)
        && included
            .iter()
            .any(|b| b.inflows.supported.positive() || b.outflows.supported.positive());
    Ok(Review {
        as_of: date,
        books: included,
        passed,
        basis: "Current checkout. Both booking and value dates must be visible. Open means payable less supported invoice cash. Unlisted receipts, invoice status history, FX and actual payer identity require separate evidence. Numbers identify rows in this review only.",
    })
}
