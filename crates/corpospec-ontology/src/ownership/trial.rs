//! Journal controls for the common-currency ownership profile.
use super::*;

#[derive(Default)]
pub(super) struct Totals {
    pub cash: i128,
    pub assets: i128,
    pub liabilities: i128,
    pub revenue: i128,
    pub expenses: i128,
}

pub(super) struct Trial<'a> {
    pub book: &'a Book,
    pub balances: BTreeMap<&'a str, Balance>,
    pub links: BTreeMap<&'a str, &'a Link>,
    pub opening_equity: i64,
    pub income: i64,
    pub totals: Totals,
    pub postings: Vec<Posting>,
    pub journals: Vec<JournalControl>,
}

pub(super) type Trials<'a> = BTreeMap<&'a str, Trial<'a>>;

pub(super) fn load<'a>(plan: &'a Ownership, docs: &mut BTreeSet<&'a str>) -> Result<Trials<'a>> {
    check(
        valid_id(&plan.id)
            && valid_currency(&plan.currency)
            && date(&plan.start).is_some()
            && date(&plan.end).is_some()
            && plan.start <= plan.end,
        "invalid plan identity, currency or period",
    )?;
    check(
        (2..=64).contains(&plan.books.len())
            && (1..=512).contains(&plan.interests.len())
            && plan.joint_ventures.len() < plan.books.len(),
        "use 2 to 64 books and 1 to 512 interests",
    )?;
    let mut trials = BTreeMap::new();
    let mut budget = 20_000usize;
    let mut ids = BTreeSet::new();
    for book in &plan.books {
        check(
            valid_entity(&book.entity)
                && !trials.contains_key(book.entity.as_str())
                && book.currency == plan.currency,
            "use distinct entities in the group currency",
        )?;
        budget = budget
            .checked_sub(book.accounts.len())
            .ok_or(Invalid("too many accounts"))?;
        for journal in &book.journals {
            check(
                journal.lines.len() >= 2,
                "each journal needs at least two lines",
            )?;
            budget = budget
                .checked_sub(journal.lines.len())
                .ok_or(Invalid("too many journal lines"))?;
        }
        let trial = post(plan, book, docs, &mut ids)?;
        trials.insert(book.entity.as_str(), trial);
    }
    check(
        trials.contains_key(plan.parent.as_str()),
        "the parent needs a book",
    )?;
    Ok(trials)
}

fn post<'a>(
    plan: &Ownership,
    book: &'a Book,
    docs: &mut BTreeSet<&'a str>,
    posting_ids: &mut BTreeSet<&'a str>,
) -> Result<Trial<'a>> {
    use Kind::*;
    document(docs, &book.opening_evidence)?;
    document(docs, &book.closing_evidence)?;
    let mut balances = BTreeMap::new();
    let mut links = BTreeMap::new();
    let mut opening = 0i128;
    let mut equity = 0i128;
    for a in &book.accounts {
        check(
            valid_id(&a.id) && !balances.contains_key(a.id.as_str()),
            "duplicate or invalid account ID",
        )?;
        exact(a.opening.into())?;
        exact(a.closing.into())?;
        opening += i128::from(a.opening);
        let valid = match a.kind {
            Equity => {
                equity -= i128::from(a.opening);
                a.opening <= 0
            }
            Investment => a.opening > 0,
            Liability | DueTo => a.opening <= 0,
            Cash | Asset | DueFrom => a.opening >= 0,
            Revenue | Expense | InternalExpense | InternalRevenue => a.opening == 0,
            Capital => return Err(Invalid("record opening ownership in equity accounts")),
        };
        check(valid, "invalid opening balance for account kind")?;
        let internal = matches!(a.kind, DueFrom | DueTo | InternalExpense | InternalRevenue);
        check(
            internal == a.elimination.is_some(),
            "dedicated links are required only for internal accounts",
        )?;
        if let Some(link) = &a.elimination {
            check(
                valid_id(&link.id) && link.counterparty != book.entity,
                "invalid or self-referencing reciprocal link",
            )?;
            links.insert(a.id.as_str(), link);
        }
        balances.insert(
            a.id.as_str(),
            Balance {
                account: a.id.clone(),
                kind: a.kind,
                opening: a.opening,
                debits: 0,
                credits: 0,
                closing: a.opening,
                reported: a.closing,
            },
        );
    }
    check(
        opening == 0 && equity > 0,
        "expected a balanced opening trial with positive net assets",
    )?;
    let mut postings = Vec::new();
    let mut controls = Vec::new();
    let mut journals = BTreeSet::new();
    let mut previous = plan.start.as_str();
    for j in &book.journals {
        document(docs, &j.evidence)?;
        check(
            valid_id(&j.id)
                && journals.insert(&j.id)
                && date(&j.date).is_some()
                && previous <= j.date.as_str()
                && j.date <= plan.end,
            "journals need unique IDs and ordered dates in the period",
        )?;
        previous = &j.date;
        let mut seen = BTreeSet::new();
        let (mut debits, mut credits) = (0i128, 0i128);
        for line in &j.lines {
            let a = balances
                .get_mut(line.account.as_str())
                .ok_or(Invalid("unknown journal account"))?;
            check(
                !matches!(a.kind, Investment | Equity)
                    && seen.insert(&line.account)
                    && line.amount != 0,
                "use distinct nonzero lines and keep equity and acquisition costs fixed",
            )?;
            let delta = i128::from(line.amount);
            exact(delta)?;
            if delta > 0 {
                debits += delta;
                a.debits = exact(i128::from(a.debits) + delta)?;
            } else {
                credits -= delta;
                a.credits = exact(i128::from(a.credits) - delta)?;
            }
            a.closing = exact(i128::from(a.closing) + delta)?;
            if let Some(id) = &line.posting {
                check(
                    a.kind == Cash && valid_id(id) && posting_ids.insert(id),
                    "posting IDs must be unique cash references",
                )?;
                postings.push(Posting {
                    id: id.clone(),
                    entity: book.entity.clone(),
                    account: a.account.clone(),
                    currency: book.currency.clone(),
                    date: j.date.clone(),
                    amount: line.amount,
                });
            } else {
                check(a.kind != Cash, "cash lines require posting IDs")?;
            }
        }
        let debits = exact(debits)?;
        let credits = exact(credits)?;
        check(debits == credits, "unbalanced journal")?;
        controls.push(JournalControl {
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
    let mut totals = Totals::default();
    for a in balances.values() {
        let v = i128::from(a.closing);
        let credit = matches!(
            a.kind,
            Equity | Liability | DueTo | Revenue | InternalRevenue
        );
        check(
            if credit { v <= 0 } else { v >= 0 },
            "abnormal closing balance",
        )?;
        match a.kind {
            Cash => {
                totals.cash += v;
                totals.assets += v;
            }
            Asset | DueFrom | Investment => totals.assets += v,
            Liability | DueTo => totals.liabilities -= v,
            Revenue | InternalRevenue => totals.revenue -= v,
            Expense | InternalExpense => totals.expenses += v,
            Equity | Capital => {}
        }
    }
    let income = totals.revenue - totals.expenses;
    check(
        totals.assets - totals.liabilities == equity + income,
        "computed entity statements do not balance",
    )?;
    Ok(Trial {
        book,
        balances,
        links,
        opening_equity: exact(equity)?,
        income: exact(income)?,
        totals,
        postings,
        journals: controls,
    })
}

pub(super) fn eliminate<'a>(
    trials: &Trials<'a>,
    docs: &mut BTreeSet<&'a str>,
    totals: &mut Totals,
    entries: &mut Vec<Elimination>,
) -> Result<()> {
    use Kind::*;
    let mut pairs = BTreeMap::new();
    for (&id, t) in trials {
        for (account, &link) in &t.links {
            let pair = pairs.entry(link.id.as_str()).or_insert_with(Vec::new);
            check(pair.len() < 2, "too many accounts on one elimination link")?;
            pair.push((id, &t.balances[account], link));
        }
    }
    for (id, pair) in pairs {
        let [a, b] = pair.as_slice() else {
            return Err(Invalid("missing reciprocal account"));
        };
        // The account with a normal credit balance receives the debit entry.
        let (&(debit, d, x), &(credit, c, y)) = if matches!(a.1.kind, DueTo | InternalRevenue) {
            (a, b)
        } else {
            (b, a)
        };
        check(
            x.counterparty == credit
                && y.counterparty == debit
                && x.evidence == y.evidence
                && d.opening == -c.opening
                && d.debits == c.credits
                && d.credits == c.debits
                && d.closing == -c.closing
                && (d.opening != 0 || d.debits != 0 || d.credits != 0),
            "reciprocal parties, evidence, opening, gross movements and closing must match",
        )?;
        document(docs, &x.evidence)?;
        let amount = i128::from(c.closing);
        match (d.kind, c.kind) {
            (DueTo, DueFrom) => {
                totals.assets -= amount;
                totals.liabilities -= amount;
            }
            (InternalRevenue, InternalExpense) => {
                totals.revenue -= amount;
                totals.expenses -= amount;
            }
            _ => return Err(Invalid("incompatible elimination account kinds")),
        }
        entries.push(Elimination::Reciprocal {
            id: id.into(),
            evidence: x.evidence.clone(),
            debit_entity: debit.into(),
            debit_account: d.account.clone(),
            credit_entity: credit.into(),
            credit_account: c.account.clone(),
            amount: c.closing,
        });
    }
    Ok(())
}
