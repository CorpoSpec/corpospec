use super::{
    Amount, BTreeMap, BTreeSet, Document, Index, Key, Match, Result, Value, local, rows, text,
};

use super::{NaiveDate, Record, day, owner};

// A journal linked to a sale, supplier or invoice cannot establish an
// invoice allocation. It can rule out treating the row as unrelated cash.
pub(super) struct JournalHints<'a> {
    related: BTreeSet<&'a str>,
    banks: BTreeSet<&'a str>,
    date: NaiveDate,
}

impl<'a> JournalHints<'a> {
    pub fn new(
        records: &[Record<'a>],
        index: &Index<'a>,
        date: NaiveDate,
        mut related: BTreeSet<&'a str>,
    ) -> Result<Self> {
        let mut banks = BTreeSet::new();
        for r in records.iter().filter(|r| r.slug == "journal") {
            let v = r.value;
            if day(text(&v["posted_at"]))? > date || day(text(&v["effective_date"]))? > date {
                continue;
            }
            let id = text(&v["id"]);
            let targets = rows(&v["references"]);
            if related.contains(id)
                || matches!(text(&v["source"]), "invoice_issued" | "invoice_received")
                || targets
                    .iter()
                    .any(|k| matches!(index.slug(k), "invoice-issued" | "invoice-received"))
                || rows(&v["lines"]).iter().any(|l| {
                    !l["dimension"]["customer"].is_null() || !l["dimension"]["vendor"].is_null()
                })
            {
                related.insert(id);
                banks.extend(
                    targets
                        .iter()
                        .filter(|k| index.slug(k) == "bank-transaction")
                        .map(|k| index.id(k)),
                );
            }
        }
        Ok(Self {
            related,
            banks,
            date,
        })
    }
}

pub(super) struct Bank<'a, 'b> {
    pub index: &'b Index<'a>,
    pub v: &'a Value,
    pub key: Key<'a>,
    pub amount: Amount,
    pub journals: &'b JournalHints<'a>,
}

impl<'a> Bank<'a, '_> {
    /// Prove the whole statement allocation before crediting any invoice.
    /// A valid net or a feasible split cannot substitute for explicit legs.
    pub(super) fn classify(
        &self,
        documents: &BTreeMap<&str, Document<'a>>,
        applications: &BTreeMap<&str, Amount>,
        excluded: bool,
        fx: bool,
    ) -> Result<Match> {
        let bank = self.v;
        if bank["reconciliation_status"] != "reconciled" {
            return Ok(Match::NotReconciled);
        }
        let mut targets = BTreeSet::new();
        let mut journal = false;
        for target in rows(&bank["reconciled_to"]) {
            let slug = self.index.slug(target);
            if !matches!(slug, "invoice-issued" | "invoice-received" | "journal") {
                return Err("Check bank reconciliation targets.");
            }
            let doc = local(self.index, text(target), slug)?;
            if slug == "journal" {
                if self.journals.related.contains(text(&doc["id"]))
                    || doc["status"] != "posted"
                    || owner(self.index, text(&doc["entity"]))? != self.key.0
                    || day(text(&doc["posted_at"]))? > self.journals.date
                    || day(text(&doc["effective_date"]))? > self.journals.date
                {
                    return Ok(Match::IncompleteAllocation);
                }
                journal = true;
            } else if !targets.insert(text(&doc["id"])) {
                return Err("Duplicate reconciliation target.");
            }
        }
        if excluded {
            return Ok(Match::CreditOrWriteOff);
        }
        if targets.is_empty() && applications.is_empty() {
            let party = &bank["counterparty"];
            if self.journals.banks.contains(text(&bank["id"]))
                || (!party.is_null() && !matches!(self.index.slug(party), "entity" | "person"))
            {
                return Ok(Match::Unassigned);
            }
            return Ok(if journal {
                Match::JournalOnly
            } else {
                Match::OutsideInvoices
            });
        }
        if journal || !targets.iter().copied().eq(applications.keys().copied()) {
            return Ok(Match::IncompleteAllocation);
        }
        // Layer 4 verifies the selected account's registry, dates and
        // currency. Legacy unkeyed registries do not select a unique account.
        if bank["account_key"].is_null() {
            return Ok(Match::UnconfirmedAccount);
        }
        let mut total = Amount::default();
        let mut same_party = true;
        for (key, n) in applications {
            let doc = documents
                .get(key)
                .ok_or("Missing invoice for application.")?;
            if self.key.0 != doc.key.0 {
                return Err("Invoice and statement owners disagree.");
            }
            if fx || self.key.1 != doc.key.1 {
                return Ok(Match::ForeignExchange);
            }
            if self.amount.positive() != doc.row.issued || !self.amount.magnitude()?.positive() {
                return Err("Invoice and statement direction disagree.");
            }
            let party = if doc.row.issued { "customer" } else { "vendor" };
            let counterparty = local(self.index, text(&bank["counterparty"]), party).ok();
            same_party &= counterparty
                .zip(doc.party)
                .is_some_and(|(a, b)| std::ptr::eq(a, b));
            total.add(*n)?;
        }
        if self.amount.magnitude()? != total {
            return Ok(Match::IncompleteAllocation);
        }
        // Processors and third-party payers are legitimate. Keep supported
        // cash separate from the question of counterparty attribution.
        Ok(if same_party {
            Match::Matched
        } else {
            Match::CounterpartyReview
        })
    }
}
