//! Single-account funding and contractual debt service. See FINANCING.md.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::{
    close::{Posting, date, valid_currency, valid_entity, valid_id},
    flow::MAX_AMOUNT,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid financing plan: {0}")]
    Invalid(&'static str),
    #[error("financing amount exceeds the exact integer range")]
    Overflow,
}

use Error::Invalid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.financing/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Financing {
    pub version: Version,
    pub entity: String,
    pub account: String,
    pub currency: String,
    pub start: String,
    pub end: String,
    pub opening_cash: u64,
    pub authorized_shares: u64,
    pub holders: Vec<Holding>,
    /// Runway denominator only. Operating activity belongs in a separate program.
    pub monthly_burn: u64,
    pub covenants: Covenants,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Holding {
    pub holder: String,
    pub shares: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Covenants {
    pub minimum_cash: u64,
    pub minimum_runway_months: u32,
    pub maximum_principal: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Issue {
        id: String,
        date: String,
        investor: String,
        shares: u64,
        price_per_share: u64,
        fee: u64,
    },
    Draw {
        id: String,
        date: String,
        lender: String,
        amount: u64,
        annual_bps: u32,
        term_months: u32,
        fee: u64,
        /// Optional contractual price per share for a full principal conversion.
        #[serde(skip_serializing_if = "Option::is_none")]
        conversion_price: Option<u64>,
    },
    Convert {
        id: String,
        date: String,
        loan: String,
    },
}

impl Event {
    fn key(&self) -> (&str, &str) {
        match self {
            Self::Issue { id, date, .. }
            | Self::Draw { id, date, .. }
            | Self::Convert { id, date, .. } => (id, date),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: Version,
    pub entity: String,
    pub account: String,
    pub currency: String,
    pub opening_cash: u64,
    pub closing_cash: u64,
    pub principal: u64,
    pub authorized_shares: u64,
    pub opening_shares: u64,
    pub closing_shares: u64,
    pub ownership: Vec<Ownership>,
    pub issuances: Vec<Issuance>,
    pub loans: Vec<LoanBalance>,
    pub monthly_burn: u64,
    pub covenants: Covenants,
    pub months: Vec<Month>,
    pub passed: bool,
    pub postings: Vec<Posting>,
}

#[derive(Debug, Serialize)]
pub struct Ownership {
    pub holder: String,
    pub opening_shares: u64,
    pub closing_shares: u64,
    pub opening_bps: u32,
    pub closing_bps: u32,
    pub change_bps: i32,
}

#[derive(Debug, Serialize)]
pub struct Issuance {
    pub id: String,
    pub date: String,
    pub holder: String,
    pub shares: u64,
    pub price_per_share: u64,
    pub pre_money: u64,
    pub post_money: u64,
    /// Present only on noncash conversions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LoanBalance {
    pub id: String,
    pub lender: String,
    pub date: String,
    pub term_months: u32,
    pub annual_bps: u32,
    pub original_principal: u64,
    pub principal_repaid: u64,
    pub principal_converted: u64,
    pub principal: u64,
    pub principal_arrears: u64,
    pub interest_paid: u64,
    pub interest_arrears: u64,
}

#[derive(Debug, Serialize)]
pub struct Month {
    pub date: String,
    pub opening_cash: u64,
    pub closing_cash: u64,
    pub principal: u64,
    pub peak_principal: u64,
    pub principal_arrears: u64,
    pub interest_arrears: u64,
    pub payments: Vec<Payment>,
    pub runway_months: u64,
    pub cash_ok: bool,
    pub runway_ok: bool,
    pub debt_ok: bool,
    pub passed: bool,
}

#[derive(Debug, Serialize)]
pub struct Payment {
    pub loan: String,
    pub days: u32,
    pub opening_principal: u64,
    pub interest_accrued: u64,
    pub interest_due: u64,
    pub interest_paid: u64,
    pub principal_due: u64,
    pub principal_paid: u64,
    pub closing_principal: u64,
}

fn bounded(n: u128) -> Result<u64, Error> {
    if n > u128::from(MAX_AMOUNT) {
        Err(Error::Overflow)
    } else {
        Ok(n as u64)
    }
}

fn add(a: u64, b: u64) -> Result<u64, Error> {
    bounded(u128::from(a) + u128::from(b))
}

fn product(a: u64, b: u64) -> Result<u64, Error> {
    bounded(u128::from(a) * u128::from(b))
}

// Round once per loan per month. All denominators are positive, remainders fit u64.
fn nearest_even(n: u128, divisor: u128) -> u128 {
    let q = n / divisor;
    let twice_remainder = (n % divisor) * 2;
    q + u128::from(twice_remainder > divisor || (twice_remainder == divisor && q % 2 == 1))
}

fn ownership_bps(shares: u64, total: u64) -> u32 {
    if total == 0 {
        return 0;
    }
    nearest_even(u128::from(shares) * 10_000, u128::from(total)) as u32
}

fn next_month(first: NaiveDate) -> Result<NaiveDate, Error> {
    first
        .checked_add_months(Months::new(1))
        .ok_or(Invalid("date out of range"))
}

impl Financing {
    fn validate(&self) -> Result<(NaiveDate, NaiveDate), Error> {
        if !valid_entity(&self.entity)
            || !valid_currency(&self.currency)
            || !valid_id(&self.account)
        {
            return Err(Invalid(
                "expected an entity, an account ID and a currency code",
            ));
        }
        let start = date(&self.start).ok_or(Invalid("invalid start date"))?;
        let end = date(&self.end).ok_or(Invalid("invalid end date"))?;
        if start.day() != 1
            || start > end
            || !end.succ_opt().is_some_and(|day| day.day() == 1)
            || start
                .checked_add_months(Months::new(120))
                .is_none_or(|limit| end >= limit)
        {
            return Err(Invalid("use 1 to 120 complete calendar months"));
        }
        if self.events.len() > 256 || self.holders.len() > 256 {
            return Err(Invalid("at most 256 events and 256 opening holders"));
        }
        for amount in [
            self.opening_cash,
            self.authorized_shares,
            self.monthly_burn,
            self.covenants.minimum_cash,
            self.covenants.maximum_principal,
        ] {
            bounded(amount.into())?;
        }
        if self.monthly_burn == 0 {
            return Err(Invalid("monthly burn must be positive"));
        }
        let mut previous = start;
        let mut seen = BTreeSet::new();
        for event in &self.events {
            let (id, day) = event.key();
            // Reserve room for the posting prefix, suffix and month.
            if id.len() > 103 || !valid_id(id) || !seen.insert(id) {
                return Err(Invalid(
                    "event IDs must be valid, unique and at most 103 bytes",
                ));
            }
            let day = date(day).ok_or(Invalid("invalid event date"))?;
            if day < previous || day > end {
                return Err(Invalid("events must be in date order and within the plan"));
            }
            previous = day;
        }
        Ok((start, end))
    }

    /// Reject malformed plans. A valid plan with missed payments or failed
    /// covenants returns its full cash history with passed set to false.
    pub fn run(&self) -> Result<Report, Error> {
        let (mut first, end) = self.validate()?;
        let mut book = Book::default();
        for holding in &self.holders {
            if !valid_id(&holding.holder)
                || holding.shares == 0
                || book
                    .holdings
                    .insert(&holding.holder, (holding.shares, holding.shares))
                    .is_some()
            {
                return Err(Invalid(
                    "opening holders need distinct IDs and positive shares",
                ));
            }
            book.shares = add(book.shares, holding.shares)?;
        }
        if book.shares > self.authorized_shares {
            return Err(Invalid("opening shares exceed authorization"));
        }
        let opening_shares = book.shares;
        book.cash = self.opening_cash;
        let mut months = Vec::new();
        let mut events = self.events.iter().peekable();
        while first <= end {
            let next = next_month(first)?;
            let last = next.pred_opt().ok_or(Invalid("invalid month end"))?;
            let opening_cash = book.cash;
            let mut peak = book.principal;
            let through = last.to_string();
            while let Some(event) = events.next_if(|e| e.key().1 <= through.as_str()) {
                book.apply(self, event)?;
                peak = peak.max(book.principal);
            }
            months.push(book.settle(self, first, last, opening_cash, peak)?);
            first = next;
        }
        let ownership = book
            .holdings
            .into_iter()
            .map(|(holder, (opening, closing))| {
                let opening_bps = ownership_bps(opening, opening_shares);
                let closing_bps = ownership_bps(closing, book.shares);
                Ownership {
                    holder: holder.to_string(),
                    opening_shares: opening,
                    closing_shares: closing,
                    opening_bps,
                    closing_bps,
                    change_bps: closing_bps as i32 - opening_bps as i32,
                }
            })
            .collect();
        Ok(Report {
            version: self.version,
            entity: self.entity.clone(),
            account: self.account.clone(),
            currency: self.currency.clone(),
            opening_cash: self.opening_cash,
            closing_cash: book.cash,
            principal: book.principal,
            authorized_shares: self.authorized_shares,
            opening_shares,
            closing_shares: book.shares,
            ownership,
            issuances: book.issuances,
            loans: book.loans.into_iter().map(Loan::balance).collect(),
            monthly_burn: self.monthly_burn,
            covenants: self.covenants.clone(),
            passed: months.iter().all(|m| m.passed),
            months,
            postings: book.postings,
        })
    }
}

#[derive(Default)]
struct Book<'a> {
    cash: u64,
    shares: u64,
    holdings: BTreeMap<&'a str, (u64, u64)>,
    principal: u64,
    loans: Vec<Loan<'a>>,
    issuances: Vec<Issuance>,
    postings: Vec<Posting>,
}

impl<'a> Book<'a> {
    fn post(&mut self, plan: &Financing, day: &str, id: String, amount: i64) -> Result<(), Error> {
        if amount == 0 {
            return Ok(());
        }
        if self.postings.len() == 10_000 {
            return Err(Invalid("at most 10000 financing postings"));
        }
        let balance = self
            .cash
            .checked_add_signed(amount)
            .ok_or(Error::Overflow)?;
        self.cash = bounded(balance.into())?;
        self.postings.push(Posting {
            id,
            entity: plan.entity.clone(),
            account: plan.account.clone(),
            currency: plan.currency.clone(),
            date: day.to_owned(),
            amount,
        });
        Ok(())
    }

    fn issue(
        &mut self,
        plan: &Financing,
        event: &Event,
        holder: &'a str,
        shares: u64,
        price: u64,
    ) -> Result<u64, Error> {
        if !valid_id(holder) || shares == 0 || price == 0 {
            return Err(Invalid(
                "issuance needs a holder, positive shares and a positive price",
            ));
        }
        let before = self.shares;
        self.shares = add(before, shares)?;
        if self.shares > plan.authorized_shares {
            return Err(Invalid("issue exceeds authorized shares"));
        }
        let (_, total) = self.holdings.entry(holder).or_default();
        *total = add(*total, shares)?;
        let (id, day) = event.key();
        let pre_money = product(before, price)?;
        let post_money = product(self.shares, price)?;
        self.issuances.push(Issuance {
            id: id.to_owned(),
            date: day.to_owned(),
            holder: holder.to_owned(),
            shares,
            price_per_share: price,
            pre_money,
            post_money,
            loan: match event {
                Event::Convert { loan, .. } => Some(loan.clone()),
                _ => None,
            },
        });
        Ok(post_money - pre_money)
    }

    fn apply(&mut self, plan: &Financing, event: &'a Event) -> Result<(), Error> {
        let (id, day) = event.key();
        let on = date(day).ok_or(Invalid("invalid event date"))?;
        let (kind, gross, fee) = match event {
            Event::Issue {
                investor,
                shares,
                price_per_share,
                fee,
                ..
            } => {
                let gross = self.issue(plan, event, investor, *shares, *price_per_share)?;
                ("issue", gross, *fee)
            }
            Event::Draw {
                lender,
                amount,
                annual_bps,
                term_months,
                fee,
                conversion_price,
                ..
            } => {
                if !valid_id(lender)
                    || *amount == 0
                    || *annual_bps > 10_000
                    || !(1..=600).contains(term_months)
                    || conversion_price.is_some_and(|p| p == 0 || p > MAX_AMOUNT)
                {
                    return Err(Invalid(
                        "invalid loan lender, principal, rate, term or conversion price",
                    ));
                }
                self.principal = add(self.principal, *amount)?;
                self.loans.push(Loan {
                    id,
                    lender,
                    drawn: on,
                    original: *amount,
                    principal: *amount,
                    annual_bps: *annual_bps,
                    term: *term_months,
                    conversion_price: *conversion_price,
                    elapsed: 0,
                    converted: 0,
                    interest_paid: 0,
                    interest_arrears: 0,
                    principal_arrears: 0,
                });
                ("draw", *amount, *fee)
            }
            Event::Convert { loan, .. } => {
                let debt = self
                    .loans
                    .iter_mut()
                    .find(|d| d.id == loan)
                    .ok_or(Invalid("conversion requires a prior draw"))?;
                let price = debt
                    .conversion_price
                    .ok_or(Invalid("loan has no conversion right"))?;
                if on.day() != 1
                    || on <= debt.drawn
                    || debt.principal == 0
                    || debt.interest_arrears != 0
                    || debt.principal_arrears != 0
                    || debt.principal % price != 0
                {
                    return Err(Invalid(
                        "convert a current loan into whole shares at a later month start",
                    ));
                }
                let shares = debt.principal / price;
                let lender = debt.lender;
                self.principal -= debt.principal;
                debt.converted = debt.principal;
                debt.principal = 0;
                self.issue(plan, event, lender, shares, price)?;
                return Ok(());
            }
        };
        if fee >= gross {
            return Err(Invalid("fee must be less than gross proceeds"));
        }
        self.post(plan, day, format!("finance-{id}-{kind}"), gross as i64)?;
        self.post(plan, day, format!("finance-{id}-fee"), -(fee as i64))
    }

    fn settle(
        &mut self,
        plan: &Financing,
        first: NaiveDate,
        last: NaiveDate,
        opening_cash: u64,
        peak_principal: u64,
    ) -> Result<Month, Error> {
        let day = last.to_string();
        let period = last.format("%Y%m");
        let mut payments = Vec::new();
        let mut interest_arrears = 0;
        let mut principal_arrears = 0;
        for index in 0..self.loans.len() {
            let loan = &mut self.loans[index];
            if loan.principal == 0 {
                continue;
            }
            let payment = loan.service(first, last, self.cash)?;
            interest_arrears = add(interest_arrears, loan.interest_arrears)?;
            principal_arrears = add(principal_arrears, loan.principal_arrears)?;
            self.principal -= payment.principal_paid;
            let id = loan.id;
            self.post(
                plan,
                &day,
                format!("finance-{id}-interest-{period}"),
                -(payment.interest_paid as i64),
            )?;
            self.post(
                plan,
                &day,
                format!("finance-{id}-principal-{period}"),
                -(payment.principal_paid as i64),
            )?;
            payments.push(payment);
        }
        let runway_months = self.cash / plan.monthly_burn;
        let cash_ok = self.cash >= plan.covenants.minimum_cash;
        let runway_ok = runway_months >= plan.covenants.minimum_runway_months.into();
        let debt_ok = peak_principal <= plan.covenants.maximum_principal;
        Ok(Month {
            date: day,
            opening_cash,
            closing_cash: self.cash,
            principal: self.principal,
            peak_principal,
            interest_arrears,
            principal_arrears,
            payments,
            runway_months,
            cash_ok,
            runway_ok,
            debt_ok,
            passed: cash_ok
                && runway_ok
                && debt_ok
                && interest_arrears == 0
                && principal_arrears == 0,
        })
    }
}

struct Loan<'a> {
    id: &'a str,
    lender: &'a str,
    drawn: NaiveDate,
    original: u64,
    principal: u64,
    annual_bps: u32,
    term: u32,
    conversion_price: Option<u64>,
    elapsed: u32,
    converted: u64,
    interest_paid: u64,
    interest_arrears: u64,
    principal_arrears: u64,
}

impl Loan<'_> {
    fn balance(self) -> LoanBalance {
        LoanBalance {
            id: self.id.to_owned(),
            lender: self.lender.to_owned(),
            date: self.drawn.to_string(),
            term_months: self.term,
            annual_bps: self.annual_bps,
            original_principal: self.original,
            principal_repaid: self.original - self.principal - self.converted,
            principal_converted: self.converted,
            principal: self.principal,
            principal_arrears: self.principal_arrears,
            interest_paid: self.interest_paid,
            interest_arrears: self.interest_arrears,
        }
    }

    fn service(&mut self, first: NaiveDate, last: NaiveDate, cash: u64) -> Result<Payment, Error> {
        self.elapsed += 1;
        let opening_principal = self.principal;
        let days = (last - first.max(self.drawn)).num_days() as u32 + 1;
        let numerator = u128::from(self.principal) * u128::from(self.annual_bps) * u128::from(days);
        let interest_accrued = bounded(nearest_even(numerator, 365 * 10_000))?;
        let interest_due = add(self.interest_arrears, interest_accrued)?;
        let interest_paid = cash.min(interest_due);
        self.interest_arrears = interest_due - interest_paid;
        self.interest_paid = add(self.interest_paid, interest_paid)?;

        // Compute cumulative principal due from the original amount. Subtract
        // actual payments so missed instalments survive maturity without duplication.
        let scheduled = bounded(
            u128::from(self.original) * u128::from(self.elapsed.min(self.term))
                / u128::from(self.term),
        )?;
        let principal_due = scheduled - (self.original - self.principal);
        let principal_paid = (cash - interest_paid).min(principal_due);
        self.principal_arrears = principal_due - principal_paid;
        self.principal -= principal_paid;
        Ok(Payment {
            loan: self.id.to_owned(),
            days,
            opening_principal,
            interest_accrued,
            interest_due,
            interest_paid,
            principal_due,
            principal_paid,
            closing_principal: self.principal,
        })
    }
}

#[cfg(test)]
mod tests;
