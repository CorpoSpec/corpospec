//! Statement evidence that warrants review even if the arithmetic agrees.
//! Keep all numbers, references and party identifiers out of the report.
use super::super::stock::visible_label;
use super::{
    Amount, BTreeMap, BTreeSet, Index, Match, NaiveDate, Record, Result, Value, day, owner, rows,
    text,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Issuer<'a> {
    Company(&'a str),
    Supplier { buyer: &'a str, vendor: &'a str },
}

#[derive(Default)]
struct Invoices<'a> {
    numbers: BTreeSet<(Issuer<'a>, &'a str)>,
    bills: BTreeMap<&'a str, (Issuer<'a>, &'a str)>,
    applications: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

impl<'a> Invoices<'a> {
    fn new(records: &[Record<'a>], index: &Index<'a>, date: NaiveDate) -> Result<Self> {
        let mut invoices = Self::default();
        for r in records {
            let v = r.value;
            let (stamp, number) = match r.slug {
                "invoice-issued" => ("issued_at", "invoice_number"),
                "invoice-received" => ("received_at", "supplier_invoice_number"),
                _ => continue,
            };
            if v["status"] == "draft" || day(text(&v[stamp]))? > date {
                continue;
            }
            let entity = owner(index, text(&v["entity"]))?;
            let issuer = if r.slug == "invoice-issued" {
                Issuer::Company(entity)
            } else {
                Issuer::Supplier {
                    buyer: entity,
                    vendor: index.id(&v["vendor"]),
                }
            };
            let id = text(&v["id"]);
            let number = text(&v[number]).trim();
            invoices.numbers.insert((issuer, number));
            invoices.bills.insert(id, (issuer, number));
            for p in rows(&v["payments"]) {
                let key = &p["bank_transaction"];
                if !text(key).contains(':') {
                    invoices
                        .applications
                        .entry(index.id(key))
                        .or_default()
                        .insert(id);
                }
            }
        }
        Ok(invoices)
    }

    fn linked(&mut self, index: &Index<'a>, bank: &'a Value) -> BTreeSet<&'a str> {
        let mut ids = self
            .applications
            .remove(text(&bank["id"]))
            .unwrap_or_default();
        ids.extend(
            rows(&bank["reconciled_to"])
                .iter()
                .map(|k| index.id(k))
                .filter(|id| self.bills.contains_key(id)),
        );
        ids
    }

    // One remittance may name a single member of a larger allocation.
    // Unknown references are opaque. Never search descriptions or substrings.
    fn conflicts(&self, ids: &BTreeSet<&str>, reference: &str) -> bool {
        !ids.iter().any(|id| self.bills[id].1 == reference)
            && ids
                .iter()
                .any(|id| self.numbers.contains(&(self.bills[id].0, reference)))
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Movement<'a> {
    registry: &'a str,
    key: &'a str,
    booked: NaiveDate,
    valued: NaiveDate,
    currency: &'a str,
    signed_amount: Amount,
    party: &'a str,
    statement: &'a str,
    reference: &'a str,
}

pub(super) struct Signals<'a> {
    flags: BTreeMap<&'a str, Match>,
}

impl<'a> Signals<'a> {
    pub(super) fn new(records: &[Record<'a>], index: &Index<'a>, date: NaiveDate) -> Result<Self> {
        let mut invoices = Invoices::new(records, index, date)?;
        let mut movements = BTreeMap::new();
        let mut flags = BTreeMap::new();
        for r in records.iter().filter(|r| r.slug == "bank-transaction") {
            let v = r.value;
            let booked = day(text(&v["booking_date"]))?;
            let valued = day(text(&v["value_date"]))?;
            if booked > date || valued > date {
                continue;
            }
            let ids = invoices.linked(index, v);
            if ids.is_empty() {
                continue;
            }
            let id = text(&v["id"]);
            let statement = text(&v["bank_statement_id"]).trim();
            if matches!(text(&v["import_source"]), "hbci" | "ebics") && !visible_label(statement) {
                flags.insert(id, Match::MissingStatement);
            }
            let reference = text(&v["reference"]).trim();
            if !visible_label(reference) {
                continue;
            }
            let key = text(&v["account_key"]);
            if visible_label(key) {
                let movement = Movement {
                    registry: index.id(&v["bank_account"]),
                    key,
                    booked,
                    valued,
                    currency: text(&v["currency"]),
                    signed_amount: Amount::read(&v["amount"])?,
                    party: index.id(&v["counterparty"]),
                    statement,
                    reference,
                };
                // Hold every indistinguishable row, including the first one.
                // A shared statement ID alone never identifies a movement.
                if let Some(other) = movements.insert(movement, id) {
                    for row in [id, other] {
                        if flags.get(row) != Some(&Match::MissingStatement) {
                            flags.insert(row, Match::PossibleDuplicate);
                        }
                    }
                }
            }
            if invoices.conflicts(&ids, reference) {
                flags.entry(id).or_insert(Match::AmbiguousReference);
            }
        }
        Ok(Self { flags })
    }

    pub(super) fn flag(&self, v: &Value) -> Option<Match> {
        self.flags.get(text(&v["id"])).copied()
    }
}
