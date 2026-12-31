//! A negative invoice is a credit. A positive invoice marked credit_noted
//! can also retain evidence of its original payment before the refund.
use super::{
    BTreeMap, BTreeSet, Check, Index, NANO, Value, decimal, net_of_withholding, payments::Cash,
    rows, text,
};

pub(super) struct Credit {
    face: Option<i128>,
    original: bool,
    local: Option<Limits>,
    // External links are still declarations against the face. They might
    // also describe the same statement imported locally, so do not allocate
    // them a second time against a specific local bank row.
    refunds_left: Option<i128>,
    unsigned: Option<i128>,
}

struct Limits {
    charge: i128,
    refund: i128,
    forced_charge: BTreeMap<i128, bool>,
}

// An original payment paired with a signed refund is a charge. An isolated
// application has the direction of its dedicated receipt or payout. A grouped
// settlement by itself says nothing about the direction of a particular leg.
fn charge(sale: bool, single: Option<i128>, paired: bool) -> Option<bool> {
    if paired {
        Some(true)
    } else {
        single.filter(|n| *n != 0).map(|n| (n > 0) == sale)
    }
}

impl Limits {
    fn reserve(&mut self, original: bool, n: i128) -> Option<()> {
        let room = if original {
            &mut self.charge
        } else {
            &mut self.refund
        };
        *room = room.checked_sub(n).filter(|left| *left >= 0)?;
        Some(())
    }

    // Reserve all unambiguous amounts before reconciling any bank row.
    // Otherwise an earlier reverse-only claim could spend a later refund.
    fn local<'a>(v: &'a Value, index: &Index<'a>, sale: bool, face: i128) -> Option<Self> {
        let mut limits = Self {
            charge: face,
            refund: face,
            forced_charge: BTreeMap::new(),
        };
        let mut signed = BTreeSet::new();
        let mut unsigned = Vec::new();
        for p in rows(&v["payments"]) {
            let bank = &p["bank_transaction"];
            if text(bank).contains(':') {
                continue;
            }
            let n = decimal(&p["amount"], NANO)?;
            if n < 0 {
                limits.reserve(false, n.checked_abs()?)?;
                signed.insert(index.id(bank));
            } else {
                unsigned.push((bank, n));
            }
        }
        let mut unknown = Vec::new();
        for (reference, n) in unsigned {
            let bank = index.get(reference);
            let single = if bank["reconciliation_status"] == "reconciled"
                && rows(&bank["reconciled_to"]).len() == 1
            {
                decimal(&bank["amount"], NANO)
            } else {
                None
            };
            if let Some(original) = charge(sale, single, signed.contains(index.id(reference))) {
                limits.reserve(original, n)?;
            } else {
                unknown.push(n);
            }
        }
        // A whole application larger than one remaining leg can only fit
        // the other. Process largest first so order in the file is immaterial.
        // Leave genuine ambiguity to the bounds check; do not guess a split.
        unknown.sort_unstable();
        for n in unknown.into_iter().rev() {
            if n <= limits.refund && n <= limits.charge {
                break;
            }
            let original = n > limits.refund;
            limits.reserve(original, n)?;
            limits.forced_charge.insert(n, original);
        }
        Some(limits)
    }
}

impl Credit {
    pub(super) fn new<'a>(v: &'a Value, index: &Index<'a>, sale: bool) -> Option<Self> {
        let gross = decimal(&v["total_gross"], NANO);
        let negative =
            gross.is_some_and(|g| g < 0) && decimal(&v["total_net"], NANO).is_some_and(|n| n < 0);
        if !negative && v["status"] != "credit_noted" {
            return None;
        }
        let face = gross
            .and_then(i128::checked_abs)
            .and_then(|n| net_of_withholding(v, n));
        Some(Self {
            face,
            original: !negative,
            local: face.and_then(|n| Limits::local(v, index, sale, n)),
            refunds_left: face,
            unsigned: Some(0),
        })
    }

    pub(super) fn apply(
        &mut self,
        amount: Option<i128>,
        external: bool,
        check: &mut Check<'_, '_>,
    ) {
        let Some(n) = amount.filter(|n| *n != 0) else {
            check.require(false, "credit application requires a nonzero exact amount");
            return;
        };
        let Some(face) = self.face else {
            check.require(false, "invalid credit amount or withholding");
            return;
        };
        if n < 0 {
            self.refunds_left = self.refunds_left.and_then(|r| r.checked_add(n));
        } else {
            self.unsigned = self.unsigned.and_then(|total| total.checked_add(n));
        }
        // One charge and one refund at most, each capped at the amount
        // exchanged in cash. Subtraction avoids doubling a large face.
        check.require(
            (external || self.local.is_some())
                && n <= face
                && self
                    .unsigned
                    .zip(self.refunds_left)
                    .is_some_and(|(total, left)| left >= 0 && total - face <= left),
            "applications exceed the credit amount or the original payment",
        );
    }

    pub(super) fn allow_unallocated<'a>(
        &self,
        key: &'a str,
        cash: &mut Cash<'a>,
        sale: bool,
        comparable: bool,
        check: &mut Check<'_, '_>,
    ) {
        let Some(room) = &self.local else {
            check.require(false, "invalid credit amount or withholding");
            return;
        };
        check.require(
            room.refund > 0 || (self.original && room.charge > 0),
            "reconciliation reuses a credit fully applied elsewhere",
        );
        if room.refund > 0 {
            cash.allow(key, !sale, comparable.then_some(room.refund), None);
        }
        if self.original && room.charge > 0 {
            cash.allow(key, sale, comparable.then_some(room.charge), None);
        }
    }

    pub(super) fn apply_unsigned<'a>(
        &self,
        key: &'a str,
        cash: &mut Cash<'a>,
        sale: bool,
        (comparable, n, single, signed): (bool, i128, Option<i128>, Option<i128>),
        check: &mut Check<'_, '_>,
        tally: &mut Unsigned,
    ) {
        let Some(room) = &self.local else { return };
        check.require(
            signed.is_some() || single != Some(0),
            "a dedicated credit payment requires a nonzero bank transaction",
        );
        let original =
            charge(sale, single, signed.is_some()).or_else(|| room.forced_charge.get(&n).copied());
        if let Some(original) = original {
            if comparable {
                cash.apply(if original { n } else { -n }, sale);
            } else {
                cash.unbounded(sale == original, true);
            }
        } else {
            if comparable {
                tally.add(n);
            }
            cash.allow(key, sale, comparable.then_some(room.charge), Some(n));
            cash.allow(key, !sale, comparable.then_some(room.refund), Some(n));
        }
    }
}

// Necessary bounds for a fully described bank row with legacy unsigned
// applications. A nonempty smaller side must include at least the smallest
// entry, be a multiple of the common divisor and be no larger than the total
// excluding the largest entry. This is exact for one or two ambiguous legs
// without enumerating sign combinations or inferring a payment direction.
#[derive(Default)]
pub(super) struct Unsigned {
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

    pub(super) fn check(&self, residual: Option<i128>, check: &mut Check<'_, '_>) {
        if self.divisor == 0 {
            return;
        }
        let possible = residual.and_then(i128::checked_abs).is_some_and(|net| {
            let twice = self.total - net;
            twice >= 0
                && twice % 2 == 0
                && (twice == 0 || twice / 2 >= self.smallest)
                && (twice / 2) % self.divisor == 0
                && twice / 2 <= self.total - self.largest
        });
        check.require(
            !self.overflow && possible,
            "invoice allocations disagree with unsigned credit amounts",
        );
    }
}
