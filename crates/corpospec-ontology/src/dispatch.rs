//! Operator-approved actions. The host owns the trust store, clock, journal
//! and provider connection. A grant is trusted only by virtue of its source.
pub mod provider;

use crate::flow::{
    FlowError, MAX_AMOUNT,
    engine::{identifier, path_ref},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Version {
    #[serde(rename = "corpospec.action/v1")]
    V1,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub version: Version,
    pub id: String,
    pub entity: String,
    pub adapter: String,
    pub operation: String,
    pub resource: String,
    pub unit: String,
    pub quantity: u64,
    pub process: String,
    pub revision: String,
    pub end: String,
    pub evidence: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_settlement"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Settlement"))]
    pub settlement: Option<Settlement>,
}

// Omitting the condition is explicit. Never interpret a null record as a waiver.
fn present_settlement<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<Settlement>, D::Error> {
    Settlement::deserialize(input).map(Some)
}

/// Require a specific, independently reconciled movement before release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Settlement {
    pub group: String,
    pub scenario: String,
    pub stock: String,
    pub account: String,
    pub unit: String,
    pub line: String,
    pub period: u32,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub action: Action,
    pub approved_by: String,
    pub valid_from: u64,
    pub expires_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Apply,
    Lookup,
}

/// Lookup is read-only. Receivers must deduplicate by entity and action ID
/// and reject a different request for a previously seen key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub method: Method,
    pub grant: Grant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Applied,
}

/// Only completed operations have receipts. A timeout, rejection, or unknown
/// status must never be reported as a successful mutation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub status: Status,
    pub action: Action,
    pub reference: String,
}

fn require(condition: bool) -> Result<(), FlowError> {
    if condition {
        Ok(())
    } else {
        Err(FlowError::Invalid(
            "check action scope, authority, validity window and receipt".into(),
        ))
    }
}

impl Action {
    /// Check all identifiers before using an action ID or adapter as a path component.
    pub fn validate(&self) -> Result<(), FlowError> {
        for id in [&self.id, &self.adapter, &self.operation, &self.unit] {
            identifier(id)?;
        }
        for path in [&self.entity, &self.process, &self.resource, &self.evidence] {
            path_ref(path)?;
        }
        if let Some(s) = &self.settlement {
            for id in [&s.group, &s.scenario, &s.stock, &s.line, &s.unit] {
                identifier(id)?;
            }
            path_ref(&s.account)?;
            require(
                (1..=3660).contains(&s.period)
                    && (1..=MAX_AMOUNT).contains(&s.amount.unsigned_abs()),
            )?;
        }
        require(
            self.id
                .bytes()
                .chain(self.adapter.bytes())
                .all(|b| !b.is_ascii_uppercase())
                && self.entity.starts_with("entity/")
                && self.process.starts_with("operations/processes/")
                && (1..=MAX_AMOUNT).contains(&self.quantity)
                && (1..=64).contains(&self.end.len())
                && self
                    .end
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
                && self.revision.len() <= 64
                && self.revision.split('.').count() == 3
                && self.revision.split('.').all(|s| {
                    !s.is_empty()
                        && (s.len() == 1 || !s.starts_with('0'))
                        && s.bytes().all(|b| b.is_ascii_digit())
                }),
        )
    }
}

impl Settlement {
    /// Bind the native obligation to its actual account. Other accounts and
    /// currencies must also reconcile, including the converted gross totals.
    pub fn verify_portfolio(
        &self,
        entity: &str,
        group: &crate::group::Group,
        portfolio: &crate::portfolio::Portfolio,
    ) -> Result<(), crate::reconcile::Error> {
        require(
            portfolio.entity == entity
                && portfolio.flow == self.group
                && portfolio.scenario == self.scenario
                && portfolio.stock == self.stock
                && portfolio.accounts.iter().any(|a| {
                    a.account == self.account
                        && a.unit == self.unit
                        && a.expected.iter().any(|e| {
                            e.id == self.line && e.period == self.period && e.amount == self.amount
                        })
                }),
        )?;
        require(portfolio.reconcile_group(group)?.passed())?;
        Ok(())
    }

    /// Require every line and every period of the selected ledger to reconcile,
    /// then bind the approved action to one specific posting within that ledger.
    pub fn verify(
        &self,
        entity: &str,
        group: &crate::group::Group,
        ledger: &crate::reconcile::Ledger,
    ) -> Result<(), crate::reconcile::Error> {
        require(
            ledger.entity == entity
                && ledger.flow == self.group
                && ledger.scenario == self.scenario
                && ledger.stock == self.stock
                && ledger.account == self.account
                && ledger.unit == self.unit
                && ledger.expected.iter().any(|e| {
                    e.id == self.line && e.period == self.period && e.amount == self.amount
                }),
        )?;
        require(group.reconcile(ledger)?.passed())?;
        Ok(())
    }
}

impl Grant {
    /// Check an exact, separately supplied grant at the host's current Unix time.
    /// The caller must also verify the process outcome against trusted evidence.
    pub fn authorize(&self, action: &Action, now: u64) -> Result<(), FlowError> {
        action.validate()?;
        path_ref(&self.approved_by)?;
        require(
            &self.action == action
                && self.approved_by.starts_with("people/team/")
                && self.valid_from <= now
                && now < self.expires_at
                && self.expires_at <= MAX_AMOUNT,
        )
    }
}

impl Receipt {
    pub fn verify(&self, action: &Action) -> Result<(), FlowError> {
        action.validate()?;
        identifier(&self.reference)?;
        require(&self.action == action)
    }
}

/// Structural contracts for producers, operators and adapter authors.
#[cfg(feature = "schema")]
pub fn schemas() -> impl Serialize {
    std::collections::BTreeMap::from([
        ("action", schemars::schema_for!(Action)),
        ("grant", schemars::schema_for!(Grant)),
        ("request", schemars::schema_for!(Request)),
        ("receipt", schemars::schema_for!(Receipt)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_current_exact_grant_and_scoped_receipt_match() {
        let action: Action =
            serde_json::from_str(include_str!("../../../examples/flows/pick-ticket.json"))
                .expect("action");
        let grant = Grant {
            action: action.clone(),
            approved_by: "people/team/owner".into(),
            valid_from: 30,
            expires_at: 90,
        };
        let receipt = Receipt {
            action: action.clone(),
            reference: "job-1".into(),
            status: Status::Applied,
        };
        assert!(grant.authorize(&action, 30).is_ok());
        assert!(grant.authorize(&action, 29).is_err());
        assert!(grant.authorize(&action, 90).is_err());
        assert!(receipt.verify(&action).is_ok());
        for field in [
            "entity",
            "adapter",
            "operation",
            "resource",
            "evidence",
            "revision",
            "end",
            "unit",
            "id",
        ] {
            let mut other = serde_json::to_value(&action).expect("json");
            other[field] = "other".into();
            let other: Action = serde_json::from_value(other).expect("action");
            assert!(grant.authorize(&other, 40).is_err());
            assert!(receipt.verify(&other).is_err());
        }
        let mut bad = action;
        let mut record = serde_json::to_value(&bad).expect("record");
        record["settlement"] = serde_json::Value::Null;
        assert!(serde_json::from_value::<Action>(record.clone()).is_err());
        record.as_object_mut().expect("action").remove("settlement");
        assert!(
            serde_json::from_value::<Action>(record)
                .expect("no condition")
                .settlement
                .is_none()
        );
        bad.id = "../escape".into();
        assert!(bad.validate().is_err());
        bad.id = "ok".into();
        bad.quantity = 0;
        assert!(bad.validate().is_err());
        bad.quantity = MAX_AMOUNT + 1;
        assert!(bad.validate().is_err());
    }
}
