use super::{
    Balance, Book, Calculation, Context, Error, Invalid, Kind, Quote, Treatment, date, exact,
    positive, require, untouched, valid_currency,
};

// Compare even very large FX cross rates by reducing each positive fraction.
// Each input contains at most two factors of 53 bits.
pub(super) fn ratio(n: i128, d: i128) -> (i128, i128) {
    let (mut a, mut b) = (n, d);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (n / a, d / a)
}

/// Nonnegative inputs. Keep the full product until rounding to the nearest
/// integer, with ties to even. Return the signed error over the divisor.
fn allocate(amount: i64, n: i64, d: i64) -> Result<(i64, i64), Error> {
    let scaled = i128::from(amount) * i128::from(n);
    let divisor = i128::from(d);
    let (whole, twice) = (scaled / divisor, scaled % divisor * 2);
    let up = twice > divisor || (twice == divisor && whole % 2 == 1);
    let rounded = whole + i128::from(up);
    Ok((exact(rounded)?, exact(rounded * divisor - scaled)?))
}

struct Term<'a> {
    from: &'a str,
    through: &'a str,
    total: i64,
    residual: i64,
    revenue: bool,
}

impl Context<'_> {
    fn straight_line(
        &self,
        book: &Book,
        row: &Balance,
        term: Term<'_>,
    ) -> Result<(i64, Calculation), Error> {
        let Term {
            from,
            through,
            total,
            residual,
            revenue,
        } = term;
        positive(total)?;
        require(
            (0..total).contains(&residual),
            "residual must be nonnegative and less than cost",
        )?;
        require(
            row.kind
                == if revenue {
                    Kind::Liability
                } else {
                    Kind::Asset
                },
            "use a contract liability or a dedicated asset",
        )?;
        let day = |s| date(s).ok_or(Invalid("invalid schedule date"));
        let (first, last) = (day(from)?, day(through)?);
        let (start, end) = (day(&self.book.start)?, day(&self.book.end)?);
        require(
            first <= last && first <= end && last >= start,
            "the ordered service or usage window must intersect this period",
        )?;
        let total_days = (last - first).num_days() + 1;
        let elapsed_before = (start - first).num_days().max(0);
        let elapsed_through = (end.min(last) - first).num_days() + 1;
        let basis = total - residual;
        let recognized_before = allocate(basis, elapsed_before, total_days)?.0;
        let recognized_through = allocate(basis, elapsed_through, total_days)?.0;
        let sign = if revenue { -1 } else { 1 };
        let expected = sign * (total - recognized_before);
        // A prepaid contract or already-owned asset may predate first use.
        // A current-period advance or acquisition must be funded by inception.
        let held = row.opening == expected && untouched(row);
        let new = first >= start
            && row.opening == 0
            && row.debits + row.credits == total
            && book
                .journals
                .iter()
                .filter(|j| j.date.as_str() > from)
                .all(|j| j.lines.iter().all(|l| l.account != row.id));
        require(
            (held || new) && row.closing == expected,
            "dedicated carrying amount or inception date differs from the schedule",
        )?;
        Ok((
            sign * (recognized_before - recognized_through),
            Calculation::StraightLine {
                basis,
                total_days,
                elapsed_before,
                elapsed_through,
                recognized_before,
                recognized_through,
            },
        ))
    }

    fn remeasure(
        &mut self,
        book: &Book,
        row: &Balance,
        currency: &str,
        amount: i64,
        quote: &Quote,
    ) -> Result<(i64, Calculation), Error> {
        let sign = match row.kind {
            Kind::Asset if row.closing > 0 => 1,
            Kind::Liability if row.closing < 0 => -1,
            _ => return Err(Invalid("remeasure a positive receivable or credit payable")),
        };
        self.evidence(&quote.evidence)?;
        positive(amount)?;
        positive(quote.numerator)?;
        positive(quote.denominator)?;
        require(
            valid_currency(currency) && currency != book.currency && quote.as_of == self.book.end,
            "use a foreign denomination and close-date quote",
        )?;
        // Compare all quotes in reporting currency, including those supplied
        // in the raw consolidation. Native rates always come from that book.
        let &(n, d) = self
            .quotes
            .get(&book.currency)
            .ok_or(Invalid("missing native closing rate"))?;
        let implied = ratio(
            n * i128::from(quote.numerator),
            d * i128::from(quote.denominator),
        );
        require(
            self.quotes.entry(currency.into()).or_insert(implied) == &implied,
            "inconsistent closing exchange rates",
        )?;
        let (value, rounding_numerator) = allocate(amount, quote.numerator, quote.denominator)?;
        require(value != 0, "foreign principal disappears after rounding")?;
        Ok((
            sign * value - row.closing,
            Calculation::Remeasure { rounding_numerator },
        ))
    }

    pub(super) fn calculate(
        &mut self,
        index: usize,
        rule: &Treatment,
        row: &Balance,
        carrying: i64,
    ) -> Result<(i64, Calculation), Error> {
        use Treatment::*;
        let book = &self.book.books[index];
        match rule {
            DeferredRevenue {
                total,
                service_start,
                service_end,
            } => self.straight_line(
                book,
                row,
                Term {
                    from: service_start,
                    through: service_end,
                    total: *total,
                    residual: 0,
                    revenue: true,
                },
            ),
            Depreciation {
                cost,
                residual,
                in_service,
                through,
            } => self.straight_line(
                book,
                row,
                Term {
                    from: in_service,
                    through,
                    total: *cost,
                    residual: *residual,
                    revenue: false,
                },
            ),
            Amortization {
                cost,
                in_service,
                through,
            } => self.straight_line(
                book,
                row,
                Term {
                    from: in_service,
                    through,
                    total: *cost,
                    residual: 0,
                    revenue: false,
                },
            ),
            Impairment { recoverable } => {
                exact((*recoverable).into())?;
                require(
                    row.kind == Kind::Asset && carrying >= 0 && *recoverable >= 0,
                    "supply a nonnegative asset carrying value and recoverable amount",
                )?;
                let loss = (carrying - recoverable).max(0);
                Ok((-loss, Calculation::WriteDown { loss }))
            }
            Accrual { amount } => {
                positive(*amount)?;
                require(
                    row.kind == Kind::Liability && row.opening == 0 && untouched(row),
                    "accrue to an unused liability",
                )?;
                Ok((-amount, Calculation::Accrue))
            }
            Reversal {
                amount,
                accrued_on,
                prior_evidence,
            } => {
                positive(*amount)?;
                self.evidence(prior_evidence)?;
                require(
                    row.kind == Kind::Liability
                        && untouched(row)
                        && row.opening == -amount
                        && date(accrued_on).and_then(|d| d.succ_opt()) == date(&self.book.start),
                    "reverse the previous day's full accrued liability",
                )?;
                Ok((*amount, Calculation::Reverse))
            }
            Remeasurement {
                currency,
                foreign_amount,
                quote,
            } => self.remeasure(book, row, currency, *foreign_amount, quote),
            InventoryDeferral { .. } | InventoryRelease { .. } => {
                Err(Invalid("expected an inventory calculation"))
            }
        }
    }
}
