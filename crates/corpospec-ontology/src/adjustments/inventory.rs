//! Consolidation-only reserves for dedicated, uniform-cost internal lots.
use super::{
    Balance, Book, Calculation, Context, Error, Invalid, Kind, Rule, Treatment, exact, positive,
    require, row, untouched,
};
use std::collections::BTreeMap;

fn value(units: i64, per_unit: i64) -> Result<i64, Error> {
    exact(i128::from(units) * i128::from(per_unit))
}

// Closing stock reclassification and later releases must be evidenced by
// the actual gross stock and cost journals, not just offsetting net totals.
fn paired(book: &Book, inventory: &str, expense: &str) -> bool {
    book.journals.iter().all(|j| {
        let stock = j.lines.iter().any(|l| l.account == inventory);
        let cost = j.lines.iter().any(|l| l.account == expense);
        (!stock && !cost) || (stock && cost && j.lines.len() == 2)
    })
}

// Gross lines for dedicated one-sided accounts. The source book bounds
// each debit and credit total independently and validates every date.
fn gross<'a>(book: &'a Book, account: &str) -> BTreeMap<&'a str, i128> {
    let mut totals = BTreeMap::new();
    for journal in &book.journals {
        for line in &journal.lines {
            if line.account == account {
                *totals.entry(journal.date.as_str()).or_default() += i128::from(line.amount).abs();
            }
        }
    }
    totals
}

impl Context<'_> {
    pub(super) fn inventory(
        &mut self,
        index: usize,
        rule: &Rule,
        reserve: &Balance,
        expense: &Balance,
    ) -> Result<(i64, Calculation), Error> {
        let buyer = &self.prior.entities[index];
        let book = &self.book.books[index];
        require(
            buyer.currency == self.book.reporting_currency
                && reserve.kind == Kind::Asset
                && untouched(reserve),
            "use a dedicated inventory allowance in reporting currency",
        )?;
        let (stock_id, price, cost, open_units, end_units) = match &rule.treatment {
            Treatment::InventoryDeferral {
                inventory,
                units,
                remaining_units,
                link,
                seller_cost,
                seller_inventory,
            } => {
                positive(*units)?;
                require(
                    (0..=*units).contains(remaining_units) && self.links.insert(link.clone()),
                    "use one deferral per transfer and a valid remaining quantity",
                )?;
                let pair = self
                    .prior
                    .eliminations
                    .iter()
                    .find(|pair| pair.id == *link && pair.debit_entity == buyer.entity)
                    .ok_or(Invalid("match this buyer to an eliminated internal sale"))?;
                let purchase = row(buyer, &pair.debit_account)?;
                let seller_index = self
                    .prior
                    .entities
                    .iter()
                    .position(|e| e.entity == pair.credit_entity)
                    .ok_or(Invalid("unknown seller"))?;
                let seller = &self.prior.entities[seller_index];
                let source = row(seller, seller_inventory)?;
                self.reserve(&seller.entity, seller_inventory)?;
                require(
                    source.kind == Kind::Asset
                        && source.closing >= 0
                        && paired(
                            &self.book.books[seller_index],
                            seller_inventory,
                            seller_cost,
                        ),
                    "relieve seller inventory against its dedicated cost account",
                )?;
                let sale = row(seller, &pair.credit_account)?;
                let production = row(seller, seller_cost)?;
                self.reserve(&seller.entity, seller_cost)?;
                require(
                    purchase.kind == Kind::InternalExpense
                        && purchase.credits == 0
                        && sale.kind == Kind::InternalRevenue
                        && sale.debits == 0
                        && seller.currency == buyer.currency
                        && production.kind == Kind::Expense
                        && production.credits == 0
                        && pair.amount % units == 0
                        && production.closing % units == 0,
                    "use a same-currency dedicated sale and production cost with whole unit prices",
                )?;
                let price = pair.amount / units;
                let cost = production.closing / units;
                positive(price)?;
                positive(cost)?;
                let seller_book = &self.book.books[seller_index];
                let received = gross(book, &purchase.id);
                let shipped = gross(seller_book, seller_cost);
                // For each date, match both sides at transfer price and
                // the same whole quantity at the seller's production cost.
                require(
                    received == gross(seller_book, &sale.id)
                        && shipped.len() == received.len()
                        && received.iter().all(|(date, amount)| {
                            let price = i128::from(price);
                            amount % price == 0
                                && shipped.get(date) == Some(&(amount / price * i128::from(cost)))
                        }),
                    "match buyer receipts, seller invoices and cost relief by day and quantity",
                )?;
                if let Some((&first, _)) = gross(book, inventory).first_key_value() {
                    require(
                        received
                            .last_key_value()
                            .is_some_and(|(&last, _)| last <= first),
                        "capitalize closing stock only after the last lot receipt",
                    )?;
                }
                (inventory, price, cost, 0, *remaining_units)
            }
            Treatment::InventoryRelease {
                inventory,
                opening_units,
                remaining_units,
                price_per_unit,
                cost_per_unit,
                prior_evidence,
            } => {
                positive(*opening_units)?;
                self.evidence(prior_evidence)?;
                require(
                    (0..=*opening_units).contains(remaining_units),
                    "check the remaining quantity",
                )?;
                (
                    inventory,
                    *price_per_unit,
                    *cost_per_unit,
                    *opening_units,
                    *remaining_units,
                )
            }
            _ => return Err(Invalid("expected an inventory treatment")),
        };
        positive(price)?;
        positive(cost)?;
        require(
            cost < price,
            "the internal lot must carry a positive margin",
        )?;
        let margin = price - cost;
        let stock = row(buyer, stock_id)?;
        self.reserve(&buyer.entity, stock_id)?;
        let opening_deferred = value(open_units, margin)?;
        let closing_deferred = value(end_units, margin)?;
        require(
            stock.kind == Kind::Asset
                && stock.opening == value(open_units, price)?
                && stock.closing == value(end_units, price)?
                && reserve.opening == -opening_deferred
                && (stock.debits == 0 || stock.credits == 0)
                && paired(book, stock_id, &expense.id),
            "inventory quantity, cost reclassification or opening allowance differs",
        )?;
        Ok((
            opening_deferred - closing_deferred,
            Calculation::InventoryMargin {
                price_per_unit: price,
                cost_per_unit: cost,
                margin_per_unit: margin,
                opening_deferred,
                closing_deferred,
            },
        ))
    }
}
