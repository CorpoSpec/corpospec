//! Safe projection: temporary ordinals, exact amounts, dates and closed sets
//! of labels only. Raw invoice, party and statement identities stay local.
use super::{NANO, Result, decimal};
use chrono::NaiveDate;
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::fmt;

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Amount(pub(super) i128);

impl Amount {
    pub(super) fn read(value: &Value) -> Result<Self> {
        decimal(value, NANO)
            .map(Self)
            .ok_or("Expected a bounded amount at up to nine decimal places.")
    }

    pub(super) fn add(&mut self, n: Self) -> Result<()> {
        self.0 = self
            .0
            .checked_add(n.0)
            .ok_or("Collection total exceeds the supported range.")?;
        Ok(())
    }

    pub(super) fn positive(self) -> bool {
        self.0 > 0
    }

    pub(super) fn magnitude(self) -> Result<Self> {
        self.0
            .checked_abs()
            .map(Self)
            .ok_or("Invalid statement amount.")
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.0.unsigned_abs();
        let scale = NANO as u128;
        if self.0 < 0 {
            out.write_str("-")?;
        }
        write!(out, "{}", n / scale)?;
        if !n.is_multiple_of(scale) {
            write!(
                out,
                ".{}",
                format!("{:09}", n % scale).trim_end_matches('0')
            )?;
        }
        Ok(())
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[derive(Debug, Serialize)]
pub struct Review {
    pub as_of: NaiveDate,
    pub basis: &'static str,
    pub books: Vec<Book>,
    pub passed: bool,
}

#[derive(Debug, Serialize, Default)]
pub struct Book {
    pub issuer: usize,
    pub currency: String,
    pub receivables: Totals,
    pub payables: Totals,
    pub inflows: Cash,
    pub outflows: Cash,
    pub drafts: usize,
    pub credits: usize,
    pub written_off: usize,
    pub invoices: Vec<Invoice>,
    pub statements: Vec<Statement>,
}

#[derive(Debug, Serialize, Default)]
pub struct Totals {
    pub count: usize,
    pub gross: Amount,
    pub withheld: Amount,
    pub payable: Amount,
    pub applied: Amount,
    pub supported: Amount,
    pub outstanding: Amount,
    pub upcoming: Amount,
    pub due_today: Amount,
    pub overdue: Amount,
    pub booked_after_due: Amount,
    pub valued_after_due: Amount,
}

#[derive(Debug, Serialize, Default)]
pub struct Cash {
    pub total: Amount,
    pub supported: Amount,
    pub outside: Amount,
    pub unresolved: Amount,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    Supplier,
    NoCustomer,
    NotListed,
    Unresolved,
    DifferentOwner,
    DifferentCurrency,
    OutsideDates,
    Aligned,
}

#[derive(Debug, Serialize)]
pub struct Invoice {
    pub number: usize,
    pub issued: bool,
    pub opened: NaiveDate,
    pub due: NaiveDate,
    pub plan: Plan,
    pub gross: Amount,
    pub withheld: Amount,
    pub payable: Amount,
    pub applied: Amount,
    pub supported: Amount,
    pub outstanding: Amount,
    pub days_past_due: i64,
    pub external_links: usize,
    pub applications: Vec<Application>,
}

#[derive(Debug, Serialize)]
pub struct Application {
    pub statement: usize,
    /// Always in invoice currency, even when the bank used a different one.
    pub amount: Amount,
}

#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Match {
    Matched,
    OutsideInvoices,
    JournalOnly,
    Unassigned,
    UnconfirmedAccount,
    NotReconciled,
    IncompleteAllocation,
    ForeignExchange,
    CreditOrWriteOff,
    CounterpartyReview,
    DraftApplication,
    AmbiguousReference,
    PossibleDuplicate,
    MissingStatement,
}

#[derive(Debug, Serialize)]
pub struct Statement {
    pub number: usize,
    pub booked: NaiveDate,
    pub valued: NaiveDate,
    pub amount: Amount,
    pub state: Match,
}

impl Statement {
    pub(super) fn supported(&self) -> bool {
        matches!(self.state, Match::Matched | Match::CounterpartyReview)
    }
}

impl Book {
    pub(super) fn bank(&mut self, row: Statement) -> Result<()> {
        let cash = if row.amount.positive() {
            &mut self.inflows
        } else {
            &mut self.outflows
        };
        let n = row.amount.magnitude()?;
        cash.total.add(n)?;
        if row.supported() {
            cash.supported.add(n)?;
        } else if matches!(row.state, Match::OutsideInvoices | Match::JournalOnly) {
            cash.outside.add(n)?;
        } else {
            cash.unresolved.add(n)?;
        }
        self.statements.push(row);
        Ok(())
    }

    pub(super) fn total(&mut self, mut invoice: Invoice, date: NaiveDate) -> Result<()> {
        let side = if invoice.issued {
            &mut self.receivables
        } else {
            &mut self.payables
        };
        side.count += 1;
        side.gross.add(invoice.gross)?;
        side.withheld.add(invoice.withheld)?;
        side.payable.add(invoice.payable)?;
        side.applied.add(invoice.applied)?;
        side.supported.add(invoice.supported)?;
        // Applications and payable amounts are nonnegative, bounded by the
        // invoice. A valid partial import can still lack bank evidence.
        if invoice.applied > invoice.payable || invoice.supported > invoice.applied {
            return Err("Invoice applications exceed the payable amount.");
        }
        let open = Amount(invoice.payable.0 - invoice.supported.0);
        invoice.outstanding = open;
        side.outstanding.add(open)?;
        match invoice.due.cmp(&date) {
            std::cmp::Ordering::Less => {
                if open.positive() {
                    invoice.days_past_due = (date - invoice.due).num_days();
                }
                side.overdue.add(open)?;
            }
            std::cmp::Ordering::Equal => side.due_today.add(open)?,
            std::cmp::Ordering::Greater => side.upcoming.add(open)?,
        }
        self.invoices.push(invoice);
        Ok(())
    }

    pub(super) fn complete(&self) -> bool {
        self.credits == 0
            && self.written_off == 0
            && self
                .invoices
                .iter()
                .all(|i| !i.outstanding.positive() && i.external_links == 0)
            && self.statements.iter().all(|s| {
                matches!(
                    s.state,
                    Match::Matched | Match::OutsideInvoices | Match::JournalOnly
                )
            })
    }
}
