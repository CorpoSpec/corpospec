//! Invoice applications and reconciled statement rows are two independent
//! source lists. Validate explicit links first, then compare both directions.
use super::{
    BTreeMap, BTreeSet, Check, Index, NANO, Record, Value, check_invoice_lines,
    check_invoice_totals, credits::Credit, decimal, invoice_due, rows, text,
};

mod allocation;
mod directions;
mod register;
use allocation::Balances;

#[derive(Default)]
struct Applications<'a> {
    issued: BTreeSet<(&'a str, &'a str)>,
    invoices: BTreeMap<&'a str, Invoice<'a>>,
    // Canonical bank ID -> canonical invoice ID -> application(s).
    by_bank: BTreeMap<&'a str, BTreeMap<&'a str, Application>>,
}

#[derive(Default)]
struct Application {
    amount: Option<i128>,
    // A credit may report an unsigned amount as well as a signed refund.
    // Preserve the known leg even if the other direction is ambiguous.
    unsigned: Option<i128>,
}

struct Invoice<'a> {
    record: Record<'a>,
    open: Option<i128>,
    credit: Option<Credit>,
}

impl<'a> Applications<'a> {
    fn register(
        &mut self,
        record: Record<'a>,
        ordered: bool,
        index: &Index<'a>,
        check: &mut Check<'_, '_>,
    ) {
        let v = record.value;
        let id = text(&v["id"]);
        let applications = rows(&v["payments"]);
        let mut credit = if ordered {
            None
        } else {
            Credit::new(v, index, record.slug == "invoice-issued")
        };
        let draft = !ordered && v["status"] == "draft";
        if record.slug == "invoice-issued" && !draft {
            let number = text(&v["invoice_number"]).trim();
            check.require(
                super::stock::visible_label(number)
                    && self.issued.insert((index.id(&v["entity"]), number)),
                "an issued invoice number must be present and unique for the entity",
            );
            if !ordered {
                check.require(
                    text(&v["issued_at"]) <= text(&v["due_at"]),
                    "invoice due before issue",
                );
            }
        }
        if !ordered && !draft && !applications.is_empty() {
            if credit.is_some() {
                check_invoice_lines(v, check);
            } else {
                check_invoice_totals(v, check);
            }
        }

        let mut seen = BTreeSet::new();
        let mut open = invoice_due(v);
        for p in applications {
            let reference = &p["bank_transaction"];
            let bank_id = index.id(reference);
            let external = !ordered && text(reference).contains(':');
            let amount = decimal(&p["amount"], NANO);
            if !draft {
                // A credit may have both the original receipt and a refund
                // on a net row. Two signed refunds are not such a pair.
                let refund = credit.is_some() && amount.is_some_and(|n| n < 0);
                check.require(
                    seen.insert((bank_id, refund)),
                    "duplicate payment application to the same bank transaction",
                );
                if let Some(note) = &mut credit {
                    note.apply(amount, external, check);
                } else {
                    check.require(
                        amount.is_some_and(|n| n > 0),
                        "invoice application requires a positive amount",
                    );
                }
            }

            // An optional external reference could describe the same cash as
            // a local statement. Do not count it as a separate local payment.
            if external {
                continue;
            }
            if index.slug(reference) != "bank-transaction"
                || index.ambiguous.contains(text(reference))
            {
                check.require(
                    false,
                    "invoice payment must identify a local bank transaction",
                );
                continue;
            }
            let bank = index.get(reference);
            let account = index.get(&bank["bank_account"]);
            check.require(
                index.same(&v["entity"], &account["entity"]),
                "invoice payment and bank transaction must belong to the same entity",
            );
            if draft {
                // A draft is not settlement evidence.
                continue;
            }
            if v["currency"] != bank["currency"] || !p["fx_rate"].is_null() {
                check.require(
                    p["fx_rate"].as_f64().is_some_and(|rate| rate > 0.0),
                    "invoice application requires a positive exchange rate",
                );
            }
            let applied = self
                .by_bank
                .entry(bank_id)
                .or_default()
                .entry(id)
                .or_default();
            if credit.is_none() {
                open = open.zip(amount).and_then(|(o, n)| o.checked_sub(n));
            }
            if credit.is_some() && amount.is_some_and(|n| n > 0) {
                applied.unsigned = amount;
            } else {
                applied.amount = amount;
            }
        }
        if !draft {
            self.invoices.insert(
                id,
                Invoice {
                    record,
                    open,
                    credit,
                },
            );
        }
    }

    fn reconcile(
        &self,
        bank: &'a Value,
        index: &Index<'a>,
        register: &mut register::Register<'a>,
        check: &mut Check<'a, '_>,
    ) {
        let id = text(&bank["id"]);
        let complete = bank["reconciliation_status"] == "reconciled";
        let mut targets = BTreeSet::new();
        for target in rows(&bank["reconciled_to"]) {
            let key = index.id(target);
            check.require(
                !index.ambiguous.contains(text(target))
                    && matches!(
                        index.slug(target),
                        "invoice-issued" | "invoice-received" | "journal"
                    ),
                "bank reconciliation requires an unambiguous local invoice or journal",
            );
            check.require(
                targets.insert(key) || !self.invoices.contains_key(key),
                "duplicate invoice reconciliation target",
            );
        }
        let single_amount = (complete && targets.len() == 1)
            .then(|| decimal(&bank["amount"], NANO))
            .flatten();
        let mut unknown = !complete;
        let mut cash = Cash::default();
        let mut ordinary = None;
        let mut involved = false;
        for (&key, applied) in self.by_bank.get(id).into_iter().flatten() {
            involved = true;
            let targeted = targets.remove(key);
            check.require(
                !complete || targeted,
                "invoice payment direction, entity or reconciliation target disagrees with its bank transaction",
            );
            let Some(invoice) = self.invoices.get(key) else {
                continue;
            };
            let sale = invoice.record.slug == "invoice-issued";
            let comparable = invoice.record.value["currency"] == bank["currency"];
            if invoice.credit.is_none() {
                // Ordinary sales and purchases use opposite payment directions.
                check.require(
                    ordinary.replace(sale).is_none_or(|prior| prior == sale),
                    "invoice payment direction disagrees with its bank transaction",
                );
            }
            if let Some(n) = applied.amount {
                if comparable {
                    cash.apply(n, sale);
                } else {
                    // Preserve direction without guessing how the FX rate is quoted.
                    cash.unbounded(sale == (n > 0), true);
                }
            }
            if let (Some(note), Some(unsigned)) = (&invoice.credit, applied.unsigned) {
                note.apply_unsigned(
                    key,
                    &mut cash,
                    sale,
                    (comparable, unsigned, single_amount, applied.amount),
                    check,
                );
            }
        }

        if complete {
            let account = index.get(&bank["bank_account"]);
            let mut direction = ordinary;
            for key in targets {
                let Some(invoice) = self.invoices.get(key) else {
                    // Journal, draft or external target with no comparable allocation.
                    unknown = true;
                    continue;
                };
                involved = true;
                let v = invoice.record.value;
                check.require(
                    index.same(&v["entity"], &account["entity"]),
                    "invoice reconciliation target and bank transaction must belong to the same entity",
                );
                let comparable = v["currency"] == bank["currency"];
                let sale = invoice.record.slug == "invoice-issued";
                if rows(&v["payments"]).is_empty() {
                    // A bank-side claim is evidence even if the invoice
                    // lists no applications. It still needs a valid face.
                    check_invoice_lines(v, check);
                }
                if let Some(note) = &invoice.credit {
                    check.require(single_amount != Some(0), "a dedicated credit requires a nonzero bank movement or explicit offsetting applications");
                    note.allow_unallocated(key, &mut cash, sale, comparable, check);
                } else {
                    check.require(
                        direction.replace(sale).is_none_or(|prior| prior == sale),
                        "invoice payment direction disagrees with its bank transaction",
                    );
                    check.require(
                        invoice.open != Some(0) || rows(&v["payments"]).is_empty(),
                        "reconciliation names a paid invoice fully applied to other bank transactions",
                    );
                    check.require(
                        invoice.open.is_some_and(|open| open >= 0),
                        "invoice reconciliation needs an exact nonnegative payable amount",
                    );
                    check.require(
                        single_amount != Some(0),
                        "a standalone invoice receipt cannot be zero",
                    );
                    cash.allow(
                        key,
                        sale,
                        invoice.open.filter(|open| comparable || *open == 0),
                        None,
                    );
                }
            }
        }

        if !involved {
            return;
        }
        if unknown {
            // Partial imports leave room for more cash in the direction of
            // the applications. A credit alone could offset an unimported sale.
            let Some(sale) = ordinary else { return };
            cash.unbounded(sale, false);
        }
        if let Some(amount) = decimal(&bank["amount"], NANO) {
            register.0.push(register::Row {
                path: check.path,
                cash,
                amount,
            });
        } else {
            check.require(false, "invoice allocations need an exact bank amount");
        }
    }
}

// Bounds on a signed bank row. Exact applications are fixed. Missing payment
// details can account for at most the unspent part of each comparable invoice.
// None means an unknown bound (for example FX), never arithmetic overflow.
#[derive(Clone, Default)]
pub(super) struct Cash<'a> {
    fixed: i128,
    incoming: Capacity<'a>,
    outgoing: Capacity<'a>,
    overflow: bool,
    unsigned: Vec<UnsignedLeg<'a>>,
}

#[derive(Clone)]
struct UnsignedLeg<'a> {
    id: &'a str,
    amount: i128,
    incoming: i128,
    outgoing: i128,
}

#[derive(Clone)]
struct Capacity<'a> {
    bound: Option<i128>,
    required: bool,
    open: Vec<Available<'a>>,
}

#[derive(Clone)]
struct Available<'a> {
    id: &'a str,
    invoice: i128,
    row: i128,
}

impl Default for Capacity<'_> {
    fn default() -> Self {
        Self {
            bound: Some(0),
            required: false,
            open: Vec::new(),
        }
    }
}

impl<'a> Capacity<'a> {
    fn covers(
        &self,
        needed: i128,
        incoming: bool,
        opposite_required: bool,
        balances: &mut Balances<'a>,
    ) -> bool {
        let Some(bound) = self.bound else { return true };
        // An explicitly signed foreign leg must consume a positive
        // amount. Retain at least one unit of the validator's fixed scale
        // in the joint allocation without inventing an exchange rate.
        let Some(needed) = needed.checked_add(i128::from(opposite_required)) else {
            return false;
        };
        if needed > bound {
            return false;
        }
        if needed <= 0 {
            return true;
        }
        balances.allocate(&self.open, incoming, needed)
    }
}

impl<'a> Cash<'a> {
    pub(super) fn apply(&mut self, n: i128, sale: bool) {
        let fixed = if sale {
            self.fixed.checked_add(n)
        } else {
            self.fixed.checked_sub(n)
        };
        if let Some(value) = fixed {
            self.fixed = value;
        } else {
            self.overflow = true;
        }
    }

    pub(super) fn unbounded(&mut self, incoming: bool, required: bool) {
        let side = if incoming {
            &mut self.incoming
        } else {
            &mut self.outgoing
        };
        side.bound = None;
        side.required |= required;
    }

    pub(super) fn allow(
        &mut self,
        id: &'a str,
        incoming: bool,
        capacity: Option<i128>,
        row_limit: Option<i128>,
    ) {
        let side = if incoming {
            &mut self.incoming
        } else {
            &mut self.outgoing
        };
        if let Some((old, invoice)) = side.bound.zip(capacity) {
            let row = invoice.min(row_limit.unwrap_or(invoice));
            side.open.push(Available { id, invoice, row });
            side.bound = old.checked_add(row).filter(|_| row >= 0);
            self.overflow |= side.bound.is_none();
        } else {
            side.bound = None;
        }
    }

    pub(super) fn credit(&mut self, id: &'a str, amount: i128, incoming: i128, outgoing: i128) {
        self.unsigned.push(UnsignedLeg {
            id,
            amount,
            incoming,
            outgoing,
        });
    }

    fn permits(&self, amount: i128, balances: &mut Balances<'a>) -> bool {
        let Some(delta) = amount.checked_sub(self.fixed) else {
            return false;
        };
        !self.overflow
            && self
                .incoming
                .covers(delta, true, self.outgoing.required, balances)
            && delta.checked_neg().is_some_and(|out| {
                self.outgoing
                    .covers(out, false, self.incoming.required, balances)
            })
    }
}

pub(super) fn check_payments<'a>(
    records: &[Record<'a>],
    index: &Index<'a>,
    linked: &BTreeSet<&str>,
    errors: &mut Vec<String>,
) {
    let mut applications = Applications::default();
    for &record in records
        .iter()
        .filter(|r| matches!(r.slug, "invoice-issued" | "invoice-received"))
    {
        applications.register(
            record,
            linked.contains(text(&record.value["id"])),
            index,
            &mut Check {
                path: record.path,
                errors,
            },
        );
    }
    // A reconciled row can claim a paid invoice even when that invoice
    // explicitly names another row. Check the reverse-only claims as well.
    let mut register = register::Register::default();
    let mut unlisted = BTreeSet::new();
    for r in records.iter().filter(|r| r.slug == "bank-transaction") {
        if r.value["reconciliation_status"] == "reconciled" {
            let listed = applications.by_bank.get(text(&r.value["id"]));
            for target in rows(&r.value["reconciled_to"]) {
                let key = index.id(target);
                if listed.is_none_or(|entries| !entries.contains_key(key)) {
                    unlisted.insert(key);
                }
            }
        }
        applications.reconcile(
            r.value,
            index,
            &mut register,
            &mut Check {
                path: r.path,
                errors,
            },
        );
    }
    for (id, invoice) in applications.invoices {
        if let Some(credit) = invoice.credit {
            credit.check_status(
                text(&invoice.record.value["status"]),
                unlisted.contains(id),
                &mut Check {
                    path: invoice.record.path,
                    errors,
                },
            );
        }
    }
    register.check(errors);
}
