//! A receipt can clear a sale and a credit together. Compare the ordinary
//! allocations against cash before credits only when the offset is explicit.
use super::{BTreeMap, BTreeSet, Check, Index, NANO, Record, Value, decimal, rows, text};

#[derive(Default)]
pub(super) struct Credits<'a> {
    invoices: BTreeMap<&'a str, &'a Value>,
    // Bank row -> credit note -> signed cash contribution, if unambiguous.
    offsets: BTreeMap<&'a str, BTreeMap<&'a str, Option<i128>>>,
}

impl<'a> Credits<'a> {
    pub(super) fn register(
        &mut self,
        r: &Record<'a>,
        index: &Index<'a>,
        check: &mut Check<'_, '_>,
    ) -> bool {
        let v = r.value;
        if v["status"] != "credit_noted"
            && !(decimal(&v["total_gross"], NANO).is_some_and(|g| g < 0)
                && decimal(&v["total_net"], NANO).is_some_and(|n| n < 0))
        {
            return false;
        }
        let id = text(&v["id"]);
        self.invoices.insert(id, v);
        let mut available = decimal(&v["total_gross"], NANO).and_then(i128::checked_abs);
        for p in rows(&v["payments"]) {
            let bank = index.id(&p["bank_transaction"]);
            let signed = decimal(&p["amount"], NANO).filter(|n| *n < 0);
            if let Some((balance, credit)) = available.zip(signed) {
                available = balance.checked_add(credit);
                check.require(
                    available.is_some_and(|n| n >= 0),
                    "signed credit applications exceed the credit amount",
                );
            }
            let cash = if r.slug == "invoice-issued" {
                signed
            } else {
                signed.and_then(i128::checked_neg)
            };
            // Multiple entries on a credit may mix the initial payment and
            // refund. An unsigned amount cannot establish which one it was.
            self.offsets
                .entry(bank)
                .or_default()
                .entry(id)
                .and_modify(|entry| *entry = None)
                .or_insert(cash);
        }
        true
    }

    pub(super) fn before_offsets(
        &self,
        bank: &'a Value,
        amount: i128,
        targets: &mut BTreeSet<&'a str>,
        index: &Index<'a>,
        errors: &mut Vec<String>,
    ) -> Option<i128> {
        let path = text(&bank["id"]);
        let offsets = self.offsets.get(path);
        let mut check = Check { path, errors };
        let mut result = Some(amount);
        if bank["reconciliation_status"] != "reconciled"
            && offsets.is_some_and(|notes| notes.keys().any(|id| !targets.contains(id)))
        {
            // A partial import may only have the invoice side of the link.
            result = None;
        }
        targets.retain(|id| {
            let Some(note) = self.invoices.get(id) else {
                return true;
            };
            let account = index.get(&bank["bank_account"]);
            check.require(
                index.same(&note["entity"], &account["entity"]),
                "credit and bank transaction must belong to the same entity",
            );
            let offset = offsets
                .and_then(|m| m.get(id))
                .copied()
                .flatten()
                .filter(|_| note["currency"] == bank["currency"]);
            if let Some((before, cash)) = result.zip(offset) {
                result = before.checked_sub(cash);
                check.require(
                    result.is_some(),
                    "credit offsets exceed the supported range",
                );
            } else {
                result = None;
            }
            false
        });
        result
    }
}
