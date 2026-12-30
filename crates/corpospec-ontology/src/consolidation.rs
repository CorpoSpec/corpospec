//! Double-entry group close for a parent and wholly owned subsidiaries.
//! Signed amounts are debits minus credits in native minor units unless
//! explicitly translated. See CONSOLIDATION.md for the accounting scope.

use crate::{
    close::{Posting, date, valid_currency, valid_entity, valid_id},
    flow::{MAX_AMOUNT, engine::path_ref},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid consolidation: {0}")]
    Invalid(&'static str),
    #[error("consolidation amount exceeds the exact integer range")]
    Overflow,
}
use Error::{Invalid, Overflow};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.consolidation/v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Consolidation {
    pub version: Version,
    pub id: String,
    pub parent: String,
    pub reporting_currency: String,
    pub start: String,
    pub end: String,
    pub rates: Vec<Rate>,
    pub books: Vec<Book>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub currency: String,
    pub basis: Basis,
    pub date: String,
    pub numerator: u64,
    pub denominator: u64,
    pub evidence: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Historical,
    Opening,
    Average,
    Closing,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub entity: String,
    pub currency: String,
    pub opening_evidence: String,
    pub closing_evidence: String,
    pub accounts: Vec<Account>,
    pub journals: Vec<Journal>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub id: String,
    pub kind: Kind,
    pub opening: i64,
    /// Independently observed trial balance before income is swept to equity.
    pub closing: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elimination: Option<Link>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Cash,
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
    DueFrom,
    DueTo,
    InternalRevenue,
    InternalExpense,
    Investment,
    Capital,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub id: String,
    pub counterparty: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Journal {
    pub id: String,
    pub date: String,
    pub evidence: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub account: String,
    pub amount: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posting: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: Version,
    pub id: String,
    pub parent: String,
    pub reporting_currency: String,
    pub start: String,
    pub end: String,
    pub rates: Vec<Rate>,
    pub entities: Vec<Entity>,
    pub journals: Vec<JournalControl>,
    pub eliminations: Vec<Elimination>,
    pub statements: Statements,
    pub differences: Vec<Difference>,
    pub postings: Vec<Posting>,
    pub passed: bool,
}

#[derive(Debug, Serialize)]
pub struct JournalControl {
    pub entity: String,
    pub id: String,
    pub date: String,
    pub evidence: String,
    pub debits: i64,
    pub credits: i64,
    pub postings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Entity {
    pub entity: String,
    pub currency: String,
    pub opening_evidence: String,
    pub closing_evidence: String,
    pub balances: Vec<Balance>,
    pub native: Statements,
    /// Reporting currency before eliminations.
    pub translated: Statements,
}

#[derive(Debug, Serialize)]
pub struct Balance {
    pub id: String,
    pub kind: Kind,
    pub opening: i64,
    pub debits: i64,
    pub credits: i64,
    /// Computed from the opening plus dated journal lines.
    pub closing: i64,
    pub reported: i64,
    pub basis: Basis,
    pub translated: i64,
    /// Rounded minus exact, expressed over the basis rate's denominator.
    pub rounding_numerator: i64,
    pub closing_rounding_numerator: i64,
    pub translation_adjustment: i64,
    pub link: Option<Link>,
    pub elimination: i64,
    pub consolidated: i64,
}

#[derive(Debug, Serialize)]
pub struct Elimination {
    pub id: String,
    pub evidence: String,
    pub debit_entity: String,
    pub debit_account: String,
    pub credit_entity: String,
    pub credit_account: String,
    /// Absolute reporting amount eliminated from each side.
    pub amount: i64,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Difference {
    TrialBalance {
        entity: String,
        account: String,
        computed: i64,
        reported: i64,
    },
    MissingReciprocal {
        id: String,
    },
    IncompatibleReciprocal {
        id: String,
    },
    OpeningMismatch {
        id: String,
    },
    ClosingMismatch {
        id: String,
    },
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TrialBalance {
                entity,
                account,
                computed,
                reported,
            } => write!(
                f,
                "{entity} / {account} · computed {computed}, reported {reported}"
            ),
            Self::MissingReciprocal { id } => write!(f, "{id} · missing reciprocal entry"),
            Self::IncompatibleReciprocal { id } => {
                write!(f, "{id} · incompatible reciprocal entries")
            }
            Self::OpeningMismatch { id } => write!(f, "{id} · opening balances disagree"),
            Self::ClosingMismatch { id } => write!(f, "{id} · closing balances disagree"),
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Statements {
    pub cash: i64,
    pub assets: i64,
    pub liabilities: i64,
    pub capital_and_reserves: i64,
    pub translation_reserve: i64,
    pub rounding_reserve: i64,
    pub revenue: i64,
    pub expenses: i64,
    pub net_income: i64,
    pub equity: i64,
    pub difference: i64,
}

fn require(condition: bool, reason: &'static str) -> Result<(), Error> {
    condition.then_some(()).ok_or(Invalid(reason))
}
fn evidence(value: &str) -> Result<(), Error> {
    path_ref(value).map_err(|_| Invalid("expected a local evidence PathRef"))
}
fn exact(value: i128) -> Result<i64, Error> {
    if value.unsigned_abs() > u128::from(MAX_AMOUNT) {
        return Err(Overflow);
    }
    Ok(value as i64)
}
fn add(total: &mut i64, amount: i64) -> Result<(), Error> {
    *total = exact(i128::from(*total) + i128::from(amount))?;
    Ok(())
}

impl Statements {
    fn record(&mut self, kind: Kind, amount: i64) -> Result<(), Error> {
        use Kind::*;
        if kind == Cash {
            add(&mut self.cash, amount)?;
        }
        match kind {
            Cash | Asset | DueFrom | Investment => add(&mut self.assets, amount),
            Liability | DueTo => add(&mut self.liabilities, -amount),
            Equity | Capital => add(&mut self.capital_and_reserves, -amount),
            Revenue | InternalRevenue => add(&mut self.revenue, -amount),
            Expense | InternalExpense => add(&mut self.expenses, amount),
        }
    }

    fn finish(&mut self) -> Result<(), Error> {
        self.net_income = exact(i128::from(self.revenue) - i128::from(self.expenses))?;
        self.equity = exact(
            i128::from(self.capital_and_reserves)
                + i128::from(self.net_income)
                + i128::from(self.translation_reserve)
                + i128::from(self.rounding_reserve),
        )?;
        self.difference = exact(
            i128::from(self.assets) - i128::from(self.liabilities) - i128::from(self.equity),
        )?;
        require(
            self.difference == 0,
            "statement does not balance after explicit adjustments",
        )
    }
}

impl Kind {
    fn basis(self) -> Basis {
        use Kind::*;
        match self {
            Equity | Capital | Investment => Basis::Historical,
            Revenue | Expense | InternalRevenue | InternalExpense => Basis::Average,
            _ => Basis::Closing,
        }
    }
    fn reciprocal(self) -> Option<Self> {
        use Kind::*;
        match self {
            Investment => Some(Capital),
            Capital => Some(Investment),
            DueFrom => Some(DueTo),
            DueTo => Some(DueFrom),
            InternalRevenue => Some(InternalExpense),
            InternalExpense => Some(InternalRevenue),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Ratio {
    n: i128,
    d: i128,
}
#[derive(Clone, Copy)]
struct Conversion {
    amount: i64,
    error: i64,
    d: i128,
}

impl Ratio {
    const ONE: Self = Self { n: 1, d: 1 };

    /// Inputs fit in 53 bits, so signed products fit in 106 bits.
    fn apply(self, native: i64) -> Result<Conversion, Error> {
        let scaled = i128::from(native) * self.n;
        let whole = scaled / self.d;
        let twice = (scaled % self.d).abs() * 2;
        let up = twice > self.d || (twice == self.d && whole % 2 != 0);
        let rounded = if up { whole + scaled.signum() } else { whole };
        Ok(Conversion {
            amount: exact(rounded)?,
            error: exact(rounded * self.d - scaled)?,
            d: self.d,
        })
    }
}

impl Conversion {
    /// Compare complete fractions without a three-factor cross product.
    fn offsets(self, other: Self) -> bool {
        self.amount == -other.amount
            && i128::from(self.error) * other.d == -i128::from(other.error) * self.d
    }
}
type Rates<'a> = BTreeMap<(&'a str, Basis), Ratio>;

#[derive(Default)]
struct Activity {
    debits: i64,
    credits: i64,
}

#[derive(Default)]
struct Run<'a> {
    postings: Vec<Posting>,
    posting_ids: BTreeSet<&'a str>,
    journals: Vec<JournalControl>,
    differences: Vec<Difference>,
    pairs: BTreeMap<&'a str, Vec<Leg>>,
}

struct Leg {
    book: usize,
    account: usize,
    opening: Conversion,
    closing: Conversion,
}

impl Consolidation {
    fn validate(&self) -> Result<Rates<'_>, Error> {
        require(
            valid_id(&self.id) && valid_currency(&self.reporting_currency),
            "check consolidation ID and reporting currency",
        )?;
        require(
            date(&self.start).is_some() && date(&self.end).is_some() && self.start <= self.end,
            "expected an inclusive ordered date range",
        )?;
        require(
            (2..=64).contains(&self.books.len()) && self.rates.len() <= 252,
            "use 2 to 64 books and at most 252 rates",
        )?;
        let mut owners = BTreeSet::new();
        let mut currencies = BTreeSet::new();
        let mut budget = 20000usize;
        for book in &self.books {
            require(
                valid_entity(&book.entity)
                    && owners.insert(book.entity.as_str())
                    && valid_currency(&book.currency),
                "check unique entities and currencies",
            )?;
            if self.parent == book.entity {
                require(
                    self.reporting_currency == book.currency,
                    "parent must keep its books in the reporting currency",
                )?;
            } else if self.reporting_currency != book.currency {
                currencies.insert(book.currency.as_str());
            }
            require(
                !book.accounts.is_empty(),
                "a book needs an opening and closing trial balance",
            )?;
            budget = budget
                .checked_sub(book.accounts.len())
                .ok_or(Invalid("too many accounts"))?;
            for journal in &book.journals {
                require(
                    journal.lines.len() >= 2,
                    "a journal needs at least two lines",
                )?;
                budget = budget
                    .checked_sub(journal.lines.len())
                    .ok_or(Invalid("too many journal lines"))?;
            }
        }
        require(owners.contains(self.parent.as_str()), "unknown parent")?;
        let mut investments = BTreeSet::new();
        for book in &self.books {
            let parent = self.parent == book.entity;
            let mut capital = 0;
            for a in &book.accounts {
                exact(i128::from(a.opening))?;
                exact(i128::from(a.closing))?;
                require(
                    a.kind.basis() != Basis::Average || a.opening == 0,
                    "income and expense accounts must open at zero",
                )?;
                require(
                    a.kind.reciprocal().is_some() == a.elimination.is_some(),
                    "every internal account needs a dedicated reciprocal link",
                )?;
                let Some(link) = &a.elimination else { continue };
                require(
                    valid_id(&link.id)
                        && link.counterparty != book.entity
                        && owners.contains(link.counterparty.as_str()),
                    "unknown or self-referencing elimination",
                )?;
                evidence(&link.evidence)?;
                match a.kind {
                    Kind::Investment => require(
                        parent && a.opening > 0 && investments.insert(link.counterparty.as_str()),
                        "one positive parent investment per subsidiary",
                    )?,
                    Kind::Capital => {
                        require(
                            !parent && a.opening < 0 && link.counterparty == self.parent,
                            "subsidiary capital must reference its parent",
                        )?;
                        capital += 1;
                    }
                    Kind::DueFrom => {
                        require(a.opening >= 0, "opening receivable has a credit balance")?
                    }
                    Kind::DueTo => require(a.opening <= 0, "opening payable has a debit balance")?,
                    _ => {}
                }
            }
            require(
                parent || capital == 1,
                "one opening capital account per subsidiary",
            )?;
        }
        require(
            investments.len() + 1 == self.books.len(),
            "missing parent investment",
        )?;
        let mut rates = BTreeMap::new();
        for r in &self.rates {
            let valid_day = match r.basis {
                Basis::Historical => r.date <= self.start,
                Basis::Opening => r.date == self.start,
                Basis::Average | Basis::Closing => r.date == self.end,
            };
            require(
                currencies.contains(r.currency.as_str()) && valid_day && date(&r.date).is_some(),
                "check quote currency, basis and date",
            )?;
            require(
                (1..=MAX_AMOUNT).contains(&r.numerator)
                    && (1..=MAX_AMOUNT).contains(&r.denominator),
                "rates must be positive exact ratios",
            )?;
            evidence(&r.evidence)?;
            let ratio = Ratio {
                n: r.numerator.into(),
                d: r.denominator.into(),
            };
            require(
                rates
                    .insert((r.currency.as_str(), r.basis), ratio)
                    .is_none(),
                "duplicate rate basis for currency",
            )?;
        }
        require(
            rates.len() == currencies.len() * 4,
            "provide historical, opening, average and closing rates for every foreign currency",
        )?;
        // The parent denomination is the only one with a built-in identity rate.
        for basis in [
            Basis::Opening,
            Basis::Historical,
            Basis::Average,
            Basis::Closing,
        ] {
            rates.insert((self.reporting_currency.as_str(), basis), Ratio::ONE);
        }
        Ok(rates)
    }

    pub fn run(&self) -> Result<Report, Error> {
        let rates = self.validate()?;
        let mut run = Run::default();
        let mut entities = Vec::new();
        for (index, book) in self.books.iter().enumerate() {
            let activity = run.post(self, book)?;
            entities.push(run.translate(book, index, activity, &rates)?);
        }
        let mut eliminations = Vec::new();
        for (id, legs) in run.pairs {
            match self.eliminate(&mut entities, id, &legs) {
                Ok(pair) => eliminations.push(pair),
                Err(issue) => run.differences.push(issue),
            }
        }
        let mut statements = Statements::default();
        for e in &entities {
            for row in &e.balances {
                statements.record(row.kind, row.consolidated)?;
            }
            add(
                &mut statements.translation_reserve,
                e.translated.translation_reserve,
            )?;
            add(
                &mut statements.rounding_reserve,
                e.translated.rounding_reserve,
            )?;
        }
        statements.finish()?;
        Ok(Report {
            version: self.version,
            id: self.id.clone(),
            parent: self.parent.clone(),
            reporting_currency: self.reporting_currency.clone(),
            start: self.start.clone(),
            end: self.end.clone(),
            rates: self.rates.clone(),
            entities,
            journals: run.journals,
            eliminations,
            statements,
            passed: run.differences.is_empty(),
            differences: run.differences,
            postings: run.postings,
        })
    }

    fn eliminate(
        &self,
        entities: &mut [Entity],
        id: &str,
        legs: &[Leg],
    ) -> Result<Elimination, Difference> {
        let id = id.to_owned();
        let [a, b] = legs else {
            return Err(Difference::MissingReciprocal { id });
        };
        let (a, b) = if matches!(
            self.books[a.book].accounts[a.account].kind,
            Kind::Investment | Kind::DueFrom | Kind::InternalExpense
        ) {
            (a, b)
        } else {
            (b, a)
        };
        let (debit, credit) = (&self.books[a.book], &self.books[b.book]);
        let (left, right) = (&debit.accounts[a.account], &credit.accounts[b.account]);
        let (Some(x), Some(y)) = (&left.elimination, &right.elimination) else {
            return Err(Difference::IncompatibleReciprocal { id });
        };
        if left.kind.reciprocal() != Some(right.kind)
            || x.counterparty != credit.entity
            || y.counterparty != debit.entity
            || x.evidence != y.evidence
        {
            return Err(Difference::IncompatibleReciprocal { id });
        }
        if !a.opening.offsets(b.opening) {
            return Err(Difference::OpeningMismatch { id });
        }
        if !a.closing.offsets(b.closing) {
            return Err(Difference::ClosingMismatch { id });
        }
        for leg in legs {
            let balance = &mut entities[leg.book].balances[leg.account];
            balance.elimination = -balance.translated;
            balance.consolidated = 0;
        }
        Ok(Elimination {
            id,
            evidence: x.evidence.clone(),
            debit_entity: debit.entity.clone(),
            debit_account: left.id.clone(),
            credit_entity: credit.entity.clone(),
            credit_account: right.id.clone(),
            amount: a.closing.amount,
        })
    }
}

impl<'a> Run<'a> {
    fn post(&mut self, plan: &Consolidation, book: &'a Book) -> Result<Vec<Activity>, Error> {
        let mut balances = BTreeMap::new();
        let mut opening = 0i128;
        for (index, account) in book.accounts.iter().enumerate() {
            require(
                valid_id(&account.id) && balances.insert(account.id.as_str(), index).is_none(),
                "account IDs must be unique within a book",
            )?;
            opening += i128::from(account.opening);
        }
        require(opening == 0, "opening trial balance does not balance")?;
        evidence(&book.opening_evidence)?;
        evidence(&book.closing_evidence)?;
        let mut documents = BTreeSet::from([
            book.opening_evidence.as_str(),
            book.closing_evidence.as_str(),
        ]);
        require(
            documents.len() == 2,
            "use separate opening and closing evidence",
        )?;
        let mut journal_ids = BTreeSet::new();
        let mut activity: Vec<_> = book.accounts.iter().map(|_| Activity::default()).collect();
        let mut previous = plan.start.as_str();
        for j in &book.journals {
            require(
                valid_id(&j.id) && journal_ids.insert(&j.id),
                "journal IDs must be unique within a book",
            )?;
            evidence(&j.evidence)?;
            require(
                documents.insert(&j.evidence),
                "journal evidence has already been used in this book",
            )?;
            require(
                date(&j.date).is_some() && previous <= j.date.as_str() && j.date <= plan.end,
                "journals must be ordered within the close period",
            )?;
            previous = &j.date;
            let mut seen = BTreeSet::new();
            let mut debits = 0;
            let mut credits = 0;
            for line in &j.lines {
                let &index = balances
                    .get(line.account.as_str())
                    .ok_or(Invalid("journal references an undeclared account"))?;
                require(
                    seen.insert(index),
                    "combine lines for the same account within a journal",
                )?;
                let kind = book.accounts[index].kind;
                require(
                    kind.basis() != Basis::Historical
                        || (kind == Kind::Equity && book.entity == plan.parent),
                    "ownership and subsidiary equity must remain fixed during the period",
                )?;
                require(line.amount != 0, "omit zero-value journal lines")?;
                exact(i128::from(line.amount))?;
                let entry = &mut activity[index];
                if line.amount > 0 {
                    add(&mut debits, line.amount)?;
                    add(&mut entry.debits, line.amount)?;
                } else {
                    add(&mut credits, -line.amount)?;
                    add(&mut entry.credits, -line.amount)?;
                }
                if let Some(id) = &line.posting {
                    require(
                        kind == Kind::Cash && valid_id(id) && self.posting_ids.insert(id),
                        "posting IDs must be unique and identify cash lines",
                    )?;
                    self.postings.push(Posting {
                        id: id.clone(),
                        entity: book.entity.clone(),
                        account: line.account.clone(),
                        date: j.date.clone(),
                        currency: book.currency.clone(),
                        amount: line.amount,
                    });
                } else {
                    require(
                        kind != Kind::Cash,
                        "each cash line needs an external posting ID",
                    )?;
                }
            }
            require(debits == credits, "each journal must balance independently")?;
            self.journals.push(JournalControl {
                entity: book.entity.clone(),
                id: j.id.clone(),
                date: j.date.clone(),
                evidence: j.evidence.clone(),
                debits,
                credits,
                postings: j
                    .lines
                    .iter()
                    .filter_map(|line| line.posting.clone())
                    .collect(),
            });
        }
        Ok(activity)
    }

    fn translate(
        &mut self,
        book: &'a Book,
        index: usize,
        activity: Vec<Activity>,
        rates: &Rates<'_>,
    ) -> Result<Entity, Error> {
        // Validation supplies all four rates for each foreign currency.
        let rate = |basis| {
            rates
                .get(&(book.currency.as_str(), basis))
                .copied()
                .ok_or(Invalid("missing currency rate"))
        };
        let spot = rate(Basis::Closing)?;
        let mut native = Statements::default();
        let mut translated = Statements::default();
        let mut balances = Vec::new();
        let mut rounding = 0i128;
        for (i, (account, activity)) in book.accounts.iter().zip(activity).enumerate() {
            let closing = exact(
                i128::from(account.opening) + i128::from(activity.debits)
                    - i128::from(activity.credits),
            )?;
            if closing != account.closing {
                self.differences.push(Difference::TrialBalance {
                    entity: book.entity.clone(),
                    account: account.id.clone(),
                    computed: closing,
                    reported: account.closing,
                });
            }
            let basis = account.kind.basis();
            let amount = rate(basis)?.apply(closing)?;
            require(
                amount.amount != 0 || closing == 0,
                "nonzero account disappears in reporting currency",
            )?;
            if let Some(link) = &account.elimination {
                let debit = matches!(
                    account.kind,
                    Kind::DueFrom | Kind::Investment | Kind::InternalExpense
                );
                require(
                    if debit { closing >= 0 } else { closing <= 0 },
                    "internal accounts must close on their normal side",
                )?;
                require(
                    closing != 0 || account.opening != 0,
                    "an elimination must carry a balance",
                )?;
                let pair = self.pairs.entry(&link.id).or_default();
                require(
                    pair.len() < 2,
                    "elimination ID used by more than two accounts",
                )?;
                let opening_rate = if basis == Basis::Closing {
                    rate(Basis::Opening)?
                } else {
                    rate(basis)?
                };
                pair.push(Leg {
                    book: index,
                    account: i,
                    opening: opening_rate.apply(account.opening)?,
                    closing: amount,
                });
            }
            native.record(account.kind, closing)?;
            translated.record(account.kind, amount.amount)?;

            // Remeasure only historical and average balances at the closing
            // rate. Their explicit deltas form the translation reserve. The
            // all-spot rounding residue is measured separately, never inferred
            // from a difference between the two sides of the balance sheet.
            let at_spot = spot.apply(closing)?;
            add(
                &mut translated.translation_reserve,
                amount.amount - at_spot.amount,
            )?;
            rounding += i128::from(at_spot.error);
            balances.push(Balance {
                id: account.id.clone(),
                kind: account.kind,
                opening: account.opening,
                debits: activity.debits,
                credits: activity.credits,
                closing,
                reported: account.closing,
                basis,
                translated: amount.amount,
                rounding_numerator: amount.error,
                closing_rounding_numerator: at_spot.error,
                translation_adjustment: amount.amount - at_spot.amount,
                link: account.elimination.clone(),
                elimination: 0,
                consolidated: amount.amount,
            });
        }
        native.finish()?;
        require(
            rounding % spot.d == 0,
            "inconsistent foreign currency rounding",
        )?;
        translated.rounding_reserve = exact(rounding / spot.d)?;
        translated.finish()?;
        Ok(Entity {
            entity: book.entity.clone(),
            currency: book.currency.clone(),
            opening_evidence: book.opening_evidence.clone(),
            closing_evidence: book.closing_evidence.clone(),
            balances,
            native,
            translated,
        })
    }
}
