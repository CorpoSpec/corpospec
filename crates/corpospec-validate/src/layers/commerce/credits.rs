//! A negative invoice is a credit. A positive invoice marked credit_noted
//! can also retain evidence of its original payment before the refund.
use super::{Check, NANO, Value, decimal, payments::Cash};

pub(super) struct Credit {
    face: Option<i128>,
    // The full invoice cannot be overspent. An external reference, however,
    // may describe the same statement imported in this repository.
    remaining_all: Option<i128>,
    remaining_local: Option<i128>,
    original: bool,
}

impl Credit {
    pub(super) fn new(v: &Value) -> Option<Self> {
        let gross = decimal(&v["total_gross"], NANO);
        let negative =
            gross.is_some_and(|g| g < 0) && decimal(&v["total_net"], NANO).is_some_and(|n| n < 0);
        if !negative && v["status"] != "credit_noted" {
            return None;
        }
        let face = gross.and_then(i128::checked_abs);
        Some(Self {
            face,
            remaining_all: face,
            remaining_local: face,
            original: !negative,
        })
    }

    pub(super) fn apply(
        &mut self,
        amount: Option<i128>,
        external: bool,
        check: &mut Check<'_, '_>,
    ) {
        check.require(
            amount.is_some_and(|n| n != 0),
            "credit application requires a nonzero exact amount",
        );
        if let Some(refund) = amount.filter(|n| *n < 0) {
            self.remaining_all = self.remaining_all.and_then(|n| n.checked_add(refund));
            if !external {
                self.remaining_local = self.remaining_local.and_then(|n| n.checked_add(refund));
            }
            check.require(
                self.remaining_all.is_some_and(|n| n >= 0),
                "signed credit applications exceed the credit amount",
            );
        }
    }

    pub(super) fn allow_unallocated<'a>(
        &self,
        key: &'a str,
        cash: &mut Cash<'a>,
        sale: bool,
        comparable: bool,
        check: &mut Check<'_, '_>,
    ) {
        // A missing application may explain an unrecorded refund, up to the
        // outstanding credit. An exhausted credit cannot be netted again.
        if self.remaining_local != Some(0) {
            cash.allow(
                key,
                !sale,
                self.remaining_local.filter(|_| comparable),
                None,
            );
        } else {
            check.require(
                self.original,
                "reconciliation reuses a credit fully applied elsewhere",
            );
        }
        if self.original {
            cash.allow(key, sale, self.face.filter(|_| comparable), None);
        }
    }

    pub(super) fn allow_ambiguous<'a>(
        &self,
        key: &'a str,
        cash: &mut Cash<'a>,
        sale: bool,
        comparable: bool,
        unsigned: i128,
    ) {
        // Unsigned applications can describe the original charge or a refund.
        // Keep both possibilities bounded by the stated credit amount.
        cash.allow(key, sale, self.face.filter(|_| comparable), Some(unsigned));
        if self.remaining_local != Some(0) {
            cash.allow(
                key,
                !sale,
                self.remaining_local.filter(|_| comparable),
                Some(unsigned),
            );
        }
    }
}
