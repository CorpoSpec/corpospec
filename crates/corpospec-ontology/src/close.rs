//! Shared execution boundaries for dated, native-currency cash movements.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Posting {
    pub id: String,
    pub entity: String,
    pub account: String,
    pub date: String,
    pub currency: String,
    /// Signed, nonzero amount in the account's native minor units.
    pub amount: i64,
}

pub fn date(s: &str) -> Option<chrono::NaiveDate> {
    if s.len() != 10 || s.starts_with("0000") {
        return None;
    }
    let d = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?;
    (d.to_string() == s).then_some(d)
}

pub fn valid_id(s: &str) -> bool {
    s.len() <= 128
        && s.split(['-', '_']).all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

pub fn valid_currency(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase())
}

pub fn valid_entity(s: &str) -> bool {
    s.strip_prefix("entity/").is_some_and(valid_id)
}

#[cfg(feature = "evidence")]
pub use linked::{Error, Report, evaluate};

#[cfg(feature = "evidence")]
mod linked {
    use super::{Posting, date};
    use crate::{
        consolidation::{self, Balance, Consolidation, Kind},
        evidence::{self, Bundle, Event, EventVersion, Expected, Policy},
        expansion::{self, Expansion, Location},
        financing::{self, Financing},
        flow::MAX_AMOUNT,
    };
    use serde::Serialize;
    use std::collections::{BTreeMap, BTreeSet};

    #[derive(Debug, thiserror::Error)]
    pub enum Error {
        #[error(transparent)]
        Financing(#[from] financing::Error),
        #[error(transparent)]
        Expansion(#[from] expansion::Error),
        #[error(transparent)]
        Consolidation(#[from] consolidation::Error),
        #[error(transparent)]
        Evidence(#[from] evidence::Error),
        #[error("invalid operating close: {0}")]
        Invalid(&'static str),
    }

    #[derive(Debug, Serialize)]
    pub struct Report {
        pub passed: bool,
        pub financing: financing::Report,
        pub expansion: expansion::Report,
        pub consolidation: consolidation::Report,
        pub evidence: evidence::Report,
        pub differences: Vec<String>,
    }

    /// Check the selected expansion scenario and the parent's financing
    /// program against one closed two-entity ledger. Signed sources attest
    /// to the ledger's actual cash movements independently of forecasts.
    pub fn evaluate(
        financing: &Financing,
        expansion: &Expansion,
        book: &Consolidation,
        policy: &Policy,
        bundle: &Bundle,
        as_of: &str,
    ) -> Result<Report, Error> {
        if date(as_of).is_none()
            || expansion.reviewed_on.as_str() > as_of
            || financing.start != book.start
            || financing.end != book.end
            || !expansion
                .periods
                .first()
                .is_some_and(|p| p.from == book.start)
            || !expansion
                .periods
                .last()
                .is_some_and(|p| p.through == book.end)
        {
            return Err(Error::Invalid(
                "align reporting windows and the review date",
            ));
        }
        let parent = &expansion.parent;
        let local = &expansion.local;
        if book.books.len() != 2
            || policy.entities.len() != 2
            || !policy.entities.contains(&parent.entity)
            || !policy.entities.contains(&local.entity)
            || parent.entity != book.parent
            || parent.currency != book.reporting_currency
            || financing.entity != parent.entity
            || financing.account != parent.account
            || financing.currency != parent.currency
        {
            return Err(Error::Invalid(
                "use the same parent, subsidiary, financing account and reporting currency",
            ));
        }
        let financing = financing.run()?;
        let expansion = expansion.run()?;
        let consolidation = book.run()?;
        let parent_cash = bank(&consolidation, parent)?;
        let local_cash = bank(&consolidation, local)?;
        let selected = expansion
            .scenarios
            .iter()
            .find(|s| s.id == expansion.selected)
            .ok_or(Error::Invalid("missing selected scenario"))?;
        let projected = index(financing.postings.iter().chain(&expansion.postings))?;
        let actual = index(consolidation.postings.iter())?;
        let expected = Expected {
            version: EventVersion::V1,
            book: book.id.clone(),
            start: book.start.clone(),
            end: book.end.clone(),
            events: consolidation
                .postings
                .iter()
                .cloned()
                .map(|posting| Event::Cash { posting })
                .collect(),
        };
        let evidence = policy.verify(&expected, bundle, as_of)?;
        let mut differences = Vec::new();
        for (passed, reason) in [
            (financing.passed, "Financing controls failed."),
            (
                expansion.passed,
                "The selected expansion scenario is on hold.",
            ),
            (
                consolidation.passed,
                "The consolidated book has unresolved differences.",
            ),
            (evidence.passed, "Cash evidence failed verification."),
        ] {
            if !passed {
                differences.push(reason.to_owned());
            }
        }
        for (id, event) in &projected {
            match actual.get(id) {
                Some(recorded) if event != recorded => {
                    differences.push(format!("Cash movement differs for {id}."))
                }
                None => differences.push(format!("Missing cash movement {id}.")),
                _ => {}
            }
        }
        for id in actual.keys().filter(|id| !projected.contains_key(*id)) {
            differences.push(format!("Unexpected cash movement {id}."));
        }
        // Only classify cash after its amount, date, account and owner match.
        // Independent source signatures attest cash, not the offsetting entries.
        if projected == actual {
            let (mut funding, mut trading) = Offsets::collect(book, &consolidation, &financing)?;
            funding.financing(&financing, &mut differences);
            if expansion.passed {
                trading.expansion(&expansion.id, selected, &mut differences);
            }
            for id in funding.cash.keys().chain(trading.cash.keys()) {
                differences.push(format!("Unclassified cash journal for {id}."));
            }
        }
        // A separate debit balance must not conceal correctly booked principal.
        // The parent and group share the reporting currency.
        let external: i128 = consolidation
            .entities
            .iter()
            .filter(|entity| entity.entity == book.parent)
            .flat_map(|entity| &entity.balances)
            .filter(|row| row.kind == Kind::Liability)
            .map(|row| -i128::from(row.closing))
            .sum();
        if financing.principal > 0
            && (external < i128::from(financing.principal)
                || consolidation.statements.liabilities < financing.principal as i64)
        {
            differences.push(
                "Parent or group liabilities fall below outstanding loan principal.".to_owned(),
            );
        }
        // Verify both endpoints independently. A common shift of opening and
        // closing cash would preserve all event IDs, amounts and net movement.
        for (location, row, opening, closing) in [
            (
                parent,
                parent_cash,
                financing.opening_cash,
                i128::from(financing.closing_cash) + i128::from(selected.receipts),
            ),
            (
                local,
                local_cash,
                expansion.policy.opening_cash,
                i128::from(selected.closing_cash),
            ),
        ] {
            let entity = &location.entity;
            if i128::from(row.opening) != i128::from(opening) {
                differences.push(format!("The opening cash balance differs for {entity}."));
            }
            // Both upstream programs bound event counts and amounts. Sum in
            // i128 so offsetting cash flows cannot overflow an i64 accumulator.
            let roll_forward = projected
                .values()
                .filter(|p| p.entity == *entity)
                .fold(i128::from(opening), |sum, p| sum + i128::from(p.amount));
            if roll_forward.unsigned_abs() > u128::from(MAX_AMOUNT)
                || closing.unsigned_abs() > u128::from(MAX_AMOUNT)
            {
                return Err(Error::Invalid(
                    "projected cash exceeds the exact integer range",
                ));
            }
            if roll_forward != closing
                || i128::from(row.closing) != closing
                || i128::from(row.reported) != closing
            {
                differences.push(format!("The closing cash balance differs for {entity}."));
            }
        }
        Ok(Report {
            passed: differences.is_empty(),
            financing,
            expansion,
            consolidation,
            evidence,
            differences,
        })
    }

    /// One cash account per entity and a single line per journal account
    /// let us attribute every offset in a cash journal to exactly one posting.
    #[derive(Default)]
    struct Offsets<'a> {
        cash: BTreeMap<&'a str, Vec<(&'a Balance, i64)>>,
        // Parent liability account, date and noncash principal moved to equity.
        conversions: BTreeSet<(&'a str, &'a str, i64)>,
    }

    impl<'a> Offsets<'a> {
        fn collect(
            book: &'a Consolidation,
            report: &'a consolidation::Report,
            plan: &financing::Report,
        ) -> Result<(Self, Self), Error> {
            // Partition by actual program output. A zero fee has no funding
            // posting and cannot claim a similarly named expansion FX fee.
            let ids: BTreeSet<_> = plan.postings.iter().map(|p| p.id.as_str()).collect();
            let mut funding = Self::default();
            let mut trading = Self::default();
            for (ledger, entity) in book.books.iter().zip(&report.entities) {
                let accounts: BTreeMap<_, _> =
                    entity.balances.iter().map(|b| (b.id.as_str(), b)).collect();
                for journal in &ledger.journals {
                    let mut lines = Vec::new();
                    let mut posting = None;
                    for line in &journal.lines {
                        if let Some(id) = line.posting.as_deref() {
                            posting = Some(id);
                        } else {
                            let account = *accounts
                                .get(line.account.as_str())
                                .ok_or(Error::Invalid("unknown offset account"))?;
                            lines.push((account, line.amount));
                        }
                    }
                    if let Some(id) = posting {
                        let output = if ids.contains(id) {
                            &mut funding
                        } else {
                            &mut trading
                        };
                        output.cash.insert(id, lines);
                    } else if ledger.entity == book.parent && lines.len() == 2 {
                        let (debit, credit) = if lines[0].1 > 0 {
                            (lines[0], lines[1])
                        } else {
                            (lines[1], lines[0])
                        };
                        if debit.0.kind == Kind::Liability && credit.0.kind == Kind::Equity {
                            funding
                                .conversions
                                .insert((&debit.0.id, &journal.date, debit.1));
                        }
                    }
                }
            }
            Ok((funding, trading))
        }

        fn single(&mut self, id: &str, kind: Kind) -> Option<&'a Balance> {
            let lines = self.cash.remove(id)?;
            let [(account, _)] = lines.as_slice() else {
                return None;
            };
            (account.kind == kind).then_some(*account)
        }

        // Consolidation already checks that each journal sums to zero.
        // Multiple expense or equity offsets must all have the expected sign.
        fn classify(&mut self, id: String, kind: Kind, debit: bool, differences: &mut Vec<String>) {
            if let Some(lines) = self.cash.remove(id.as_str())
                && !lines
                    .iter()
                    .all(|(a, v)| a.kind == kind && (*v > 0) == debit)
            {
                differences.push(format!("Wrong journal offset for {id}."));
            }
        }

        fn financing(&mut self, plan: &financing::Report, differences: &mut Vec<String>) {
            let mut debt = BTreeMap::new();
            for loan in &plan.loans {
                let id = &loan.id;
                self.classify(
                    format!("finance-{id}-fee"),
                    Kind::Expense,
                    true,
                    differences,
                );
                let Some(row) = self.single(&format!("finance-{id}-draw"), Kind::Liability) else {
                    differences.push(format!("Expected one external liability for loan {id}."));
                    continue;
                };
                debt.insert(id.as_str(), row.id.as_str());
                // Checking gross movements as well as closing debt prevents
                // offsetting or unrelated entries in the loan account.
                if row.opening != 0
                    || row.credits != loan.original_principal as i64
                    || row.debits != (loan.principal_repaid + loan.principal_converted) as i64
                    || row.closing != -(loan.principal as i64)
                {
                    differences.push(format!(
                        "Principal balance or movements differ for loan {id}."
                    ));
                }
            }
            for issue in &plan.issuances {
                if let Some(loan) = &issue.loan {
                    let value = (issue.post_money - issue.pre_money) as i64;
                    if !debt.get(loan.as_str()).is_some_and(|account| {
                        self.conversions
                            .contains(&(*account, issue.date.as_str(), value))
                    }) {
                        differences.push(format!(
                            "Missing dated debt-to-equity entry for loan {loan}."
                        ));
                    }
                } else {
                    self.classify(
                        format!("finance-{}-issue", issue.id),
                        Kind::Equity,
                        false,
                        differences,
                    );
                    self.classify(
                        format!("finance-{}-fee", issue.id),
                        Kind::Equity,
                        true,
                        differences,
                    );
                }
            }
            for month in &plan.months {
                let period = month.date[..7].replace('-', "");
                for payment in &month.payments {
                    let loan = &payment.loan;
                    self.classify(
                        format!("finance-{loan}-interest-{period}"),
                        Kind::Expense,
                        true,
                        differences,
                    );
                    if payment.principal_paid != 0 {
                        let id = format!("finance-{loan}-principal-{period}");
                        let account = self.single(&id, Kind::Liability);
                        if !account.is_some_and(|row| {
                            debt.get(loan.as_str()).copied() == Some(row.id.as_str())
                        }) {
                            differences.push(format!("Wrong principal account for {id}."));
                        }
                    }
                }
            }
        }

        fn expansion(
            &mut self,
            program: &str,
            selected: &expansion::Outcome,
            differences: &mut Vec<String>,
        ) {
            for line in &selected.periods {
                let prefix = format!("{program}-{}", line.period);
                for leg in ["cost", "processor", "fx-fee"] {
                    self.classify(format!("{prefix}-{leg}"), Kind::Expense, true, differences);
                }
                if let Some(offsets) = self.cash.remove(format!("{prefix}-sales").as_str()) {
                    let mut tax = None;
                    let valid = offsets.iter().all(|(row, amount)| match row.kind {
                        Kind::Revenue => *amount < 0,
                        Kind::Liability if line.tax > 0 && *amount == -(line.tax as i64) => {
                            tax.replace(&row.id).is_none()
                        }
                        _ => false,
                    });
                    if !valid || (line.tax > 0 && tax.is_none()) {
                        differences.push(format!("Wrong revenue or tax split for {prefix}-sales."));
                    }
                    if line.tax > 0
                        && !self
                            .single(&format!("{prefix}-tax"), Kind::Liability)
                            .is_some_and(|row| Some(&row.id) == tax)
                    {
                        differences.push(format!("Wrong sales tax account for {prefix}-tax."));
                    }
                }
                if line.remitted > 0 {
                    let due_to = self
                        .single(&format!("{prefix}-remit"), Kind::DueTo)
                        .and_then(|row| row.link.as_ref());
                    let due_from = self
                        .single(&format!("{prefix}-receipt"), Kind::DueFrom)
                        .and_then(|row| row.link.as_ref());
                    if !matches!((due_to,due_from), (Some(a),Some(b)) if a.id == b.id) {
                        differences.push(format!(
                            "Expected reciprocal settlement for {prefix}-remit."
                        ));
                    }
                }
            }
        }
    }

    fn bank<'a>(
        book: &'a consolidation::Report,
        location: &Location,
    ) -> Result<&'a Balance, Error> {
        let entity = book
            .entities
            .iter()
            .find(|e| e.entity == location.entity && e.currency == location.currency)
            .ok_or(Error::Invalid(
                "cash owner or native currency differs from the expansion program",
            ))?;
        let mut accounts = entity.balances.iter().filter(|b| b.kind == Kind::Cash);
        let account = accounts
            .next()
            .ok_or(Error::Invalid("missing cash account"))?;
        if account.id != location.account || accounts.next().is_some() {
            return Err(Error::Invalid("use one matching cash account per entity"));
        }
        Ok(account)
    }

    fn index<'a>(
        events: impl Iterator<Item = &'a Posting>,
    ) -> Result<BTreeMap<&'a str, &'a Posting>, Error> {
        let mut result = BTreeMap::new();
        for event in events {
            if result.insert(event.id.as_str(), event).is_some() {
                return Err(Error::Invalid(
                    "cash event IDs must be unique across both programs and within the book",
                ));
            }
        }
        Ok(result)
    }
}
