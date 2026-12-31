//! Resolve corrections before applying any unit movements. Share registers
//! have an as-of date but no generation date. The effective date determines
//! when a corrected event disappears from a register's unit basis.
use super::{Holders, InvalidData, Result, date, whole};
use corpospec_types::{
    common::PathRef,
    equity_transaction::{EquityTransaction as Tx, EquityTxStatus, EquityTxType},
};
use std::collections::BTreeMap;

pub(super) struct Events<'a> {
    by_id: BTreeMap<&'a str, &'a Tx>,
    // Original ID -> first date on which the original has no effect.
    reversed_on: BTreeMap<&'a str, &'a str>,
}

impl<'a> Events<'a> {
    pub(super) fn new(records: &'a [Tx], holders: &Holders<'_>) -> Result<Self> {
        let mut by_id = BTreeMap::new();
        for tx in records {
            if by_id.insert(tx.id.0.as_str(), tx).is_some() {
                return Err(InvalidData("Duplicate equity transaction."));
            }
            if !tx.is_immutable() {
                continue;
            }
            date(&tx.effective_date.0)?;
            date(&tx.tx_date.0)?;
            if !tx.required_fields_satisfied() {
                return Err(InvalidData(
                    "Posted equity transaction lacks required references or quantity.",
                ));
            }
        }
        let mut reversed_on = BTreeMap::new();
        for undo in records.iter().filter(|tx| tx.is_immutable()) {
            let Some(id) = &undo.reversal_of else {
                continue;
            };
            let original = by_id
                .get(id.0.as_str())
                .ok_or(InvalidData("Missing original equity transaction."))?;
            validate_pair(original, undo, holders)?;
            if reversed_on
                .insert(id.0.as_str(), undo.effective_date.0.as_str())
                .is_some()
            {
                return Err(InvalidData(
                    "Multiple corrections for one equity transaction.",
                ));
            }
        }
        if records.iter().any(|tx| {
            tx.status == EquityTxStatus::Reversed && !reversed_on.contains_key(tx.id.0.as_str())
        }) {
            return Err(InvalidData(
                "A reversed equity transaction requires one posted correction.",
            ));
        }
        Ok(Self { by_id, reversed_on })
    }

    pub(super) fn acquisition(&self, id: &str, day: &str) -> Result<&'a Tx> {
        self.by_id
            .get(id)
            .copied()
            .filter(|tx| self.active(tx, Some(day)))
            .ok_or(InvalidData(
                "The register needs an acquisition effective on its date.",
            ))
    }

    pub(super) fn changes(&self) -> impl Iterator<Item = &'a Tx> + Clone + '_ {
        self.by_id.values().copied().filter(|tx| {
            tx.is_immutable() && tx.reversal_of.is_none() && tx.tx_type.affects_share_registry()
        })
    }

    // None selects current holdings, including every posted correction.
    pub(super) fn active(&self, tx: &Tx, cutoff: Option<&str>) -> bool {
        if !tx.is_immutable() || tx.reversal_of.is_some() {
            return false;
        }
        let until = self.reversed_on.get(tx.id.0.as_str());
        match cutoff {
            None => until.is_none(),
            Some(day) => tx.effective_date.0.as_str() <= day && until.is_none_or(|end| day < *end),
        }
    }
}

// Keep the event taxonomy aligned with validate's layers/capital.rs. The
// standalone bridge receives typed, canonical references without a file index.
fn validate_pair(original: &Tx, undo: &Tx, holders: &Holders<'_>) -> Result<()> {
    use EquityTxType::*;
    let offsets = original.tx_type == undo.tx_type
        || matches!(
            (original.tx_type, undo.tx_type),
            (StockIssuance, StockCancellation)
                | (StockCancellation | StockRepurchase, StockIssuance)
                | (OptionGrant, OptionCancellation)
                | (WarrantIssuance, WarrantCancellation)
                | (ConvertibleIssuance, ConvertibleCancellation)
                | (PlanPoolIncrease, PlanPoolDecrease)
                | (PlanPoolDecrease, PlanPoolIncrease)
        );
    if undo.status != EquityTxStatus::Posted
        || original.status != EquityTxStatus::Reversed
        || original.reversal_of.is_some()
        || !offsets
        || original.entity != undo.entity
        || original.tx_date.0 > undo.tx_date.0
        || original.effective_date.0 > undo.effective_date.0
        || original.stock_class_ref != undo.stock_class_ref
        || original.instrument_ref != undo.instrument_ref
        || original.option_plan_ref != undo.option_plan_ref
        || original.quantity != undo.quantity
    {
        return Err(InvalidData(
            "Match the posted correction to one reversed original, its issuer, dates, terms and quantity.",
        ));
    }
    if let Some(n) = original.quantity {
        if !n.is_finite() || n <= 0. {
            return Err(InvalidData(
                "Use a positive quantity for the reversed event.",
            ));
        }
        if original.tx_type.affects_share_registry() {
            whole(n)?;
        }
    }
    let party = |id: &PathRef| {
        holders
            .get(id.0.as_str())
            .filter(|h| h.entity.is_none_or(|id| id == original.entity.0))
            .map(|h| h.party)
            .ok_or(InvalidData("Check the corrected holder and issuer."))
    };
    if original.stakeholder_ref.as_ref().map(party).transpose()?
        != undo.stakeholder_ref.as_ref().map(party).transpose()?
    {
        return Err(InvalidData("Correct the original holder's transaction."));
    }
    if original.tx_type == StockTransfer {
        let endpoint = |id: &Option<PathRef>| {
            id.as_ref()
                .ok_or(InvalidData("Missing transfer party."))
                .and_then(party)
        };
        let from = endpoint(&original.from_stakeholder)?;
        let to = endpoint(&original.to_stakeholder)?;
        if from == to
            || from != endpoint(&undo.to_stakeholder)?
            || to != endpoint(&undo.from_stakeholder)?
        {
            return Err(InvalidData(
                "A transfer correction must return units to the original holder.",
            ));
        }
    }
    Ok(())
}
