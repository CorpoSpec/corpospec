//! Unsigned credit applications are whole original charges or whole refunds.
//! A bank row may also leave a range of unallocated cash. Resolve directions
//! the evidence forces before sharing capacity across statement rows.

use super::{Available, Balances, Capacity, Cash, UnsignedLeg};

pub(super) const MAX_SIGNS: usize = 8;

impl Capacity<'_> {
    fn fits(&self, residual: i128, opposite_required: bool) -> bool {
        self.bound.is_none_or(|bound| {
            residual
                .checked_add(i128::from(opposite_required))
                .is_some_and(|n| n <= bound)
        })
    }
}

impl<'a> Cash<'a> {
    // Limit local enumeration to 256 sign patterns per row, regardless of
    // register size. Large legacy nets retain conservative necessary bounds.
    fn forced(&self, amount: i128) -> Option<(usize, usize)> {
        let residual = amount.checked_sub(self.fixed)?;
        if self.unsigned.len() > MAX_SIGNS {
            if self.incoming.bound == Some(0) && self.outgoing.bound == Some(0) {
                let mut summary = Unsigned::default();
                for leg in &self.unsigned {
                    summary.add(leg.amount);
                }
                if !summary.permits(Some(residual)) {
                    return None;
                }
            }
            return Some((0, 0));
        }

        let patterns = 1_usize << self.unsigned.len();
        let mut always_in = patterns - 1;
        let mut always_out = patterns - 1;
        let mut possible = false;
        for mask in 0..patterns {
            let Some(net) = self
                .unsigned
                .iter()
                .enumerate()
                .try_fold(residual, |net, (i, leg)| {
                    if mask & (1 << i) != 0 {
                        net.checked_sub(leg.amount)
                    } else {
                        net.checked_add(leg.amount)
                    }
                })
            else {
                continue;
            };
            if self.incoming.fits(net, self.outgoing.required)
                && net
                    .checked_neg()
                    .is_some_and(|n| self.outgoing.fits(n, self.incoming.required))
            {
                possible = true;
                always_in &= mask;
                always_out &= !mask;
            }
        }
        possible.then_some((always_in, always_out))
    }

    pub(super) fn resolve_credits(
        &mut self,
        amount: i128,
        balances: &mut Balances<'a>,
        signs: Option<usize>,
    ) -> bool {
        let Some((incoming, outgoing)) = signs
            .map(|mask| (mask, !mask))
            .or_else(|| self.forced(amount))
        else {
            return false;
        };
        for (i, leg) in std::mem::take(&mut self.unsigned).into_iter().enumerate() {
            let UnsignedLeg {
                id,
                amount,
                incoming: received,
                outgoing: sent,
            } = leg;
            if i < MAX_SIGNS && (incoming | outgoing) & (1 << i) != 0 {
                let deposit = incoming & (1 << i) != 0;
                let invoice = if deposit { received } else { sent };
                // A forced credit consumes its full amount even if another
                // application cancels that amount in the statement total.
                self.apply(amount, deposit);
                if !balances.allocate(
                    &[Available {
                        id,
                        invoice,
                        row: amount,
                    }],
                    deposit,
                    amount,
                ) {
                    return false;
                }
            } else {
                // Multiple viable directions. Keep bounds on either side,
                // without claiming a particular assignment from this net.
                self.allow(id, true, Some(received), Some(amount));
                self.allow(id, false, Some(sent), Some(amount));
            }
        }
        true
    }
}
// Necessary bounds for a fully described bank row with legacy unsigned
// applications. A nonempty smaller side must include at least the smallest
// entry, be a multiple of the common divisor and be no larger than the total
// excluding the largest entry. This is exact for one or two ambiguous legs
// without enumerating sign combinations or inferring a payment direction.
#[derive(Default)]
struct Unsigned {
    total: i128,
    largest: i128,
    smallest: i128,
    divisor: i128,
    overflow: bool,
}

impl Unsigned {
    fn add(&mut self, n: i128) {
        if let Some(total) = self.total.checked_add(n) {
            self.total = total;
        } else {
            self.overflow = true;
        }
        self.largest = self.largest.max(n);
        if self.smallest == 0 || self.smallest > n {
            self.smallest = n;
        }
        let mut b = n;
        while b != 0 {
            (self.divisor, b) = (b, self.divisor % b);
        }
    }

    fn permits(&self, residual: Option<i128>) -> bool {
        if self.divisor == 0 {
            return true;
        }
        let possible = residual.and_then(i128::checked_abs).is_some_and(|net| {
            let twice = self.total - net;
            twice >= 0
                && twice % 2 == 0
                && (twice == 0 || twice / 2 >= self.smallest)
                && (twice / 2) % self.divisor == 0
                && twice / 2 <= self.total - self.largest
        });
        !self.overflow && possible
    }
}
