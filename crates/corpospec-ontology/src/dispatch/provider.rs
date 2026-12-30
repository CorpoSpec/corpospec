//! Minimise the data that an operator adapter sends to one external account.
//! See DISPATCH.md for the HTTPS v1 contract and trust boundary.
use super::{Action, FlowError, Receipt, Status, require};
use serde::{Deserialize, Serialize};

/// The endpoint and credential identify the tenant and entity. Keep approval,
/// settlement and process evidence at the trusted operator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub id: String,
    pub operation: String,
    pub resource: String,
    pub quantity: u64,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    pub status: Status,
    pub work: Work,
    pub reference: String,
}

impl Work {
    /// This projection grants no authority. The adapter verifies its policy,
    /// the current grant and the original intent before contacting a provider.
    pub fn from_action(action: &Action) -> Result<Self, FlowError> {
        action.validate()?;
        Ok(Self {
            id: action.id.clone(),
            operation: action.operation.clone(),
            resource: action.resource.clone(),
            quantity: action.quantity,
            unit: action.unit.clone(),
        })
    }

    /// Safe only for a projection of a validated action.
    pub fn path(&self) -> Result<String, FlowError> {
        super::identifier(&self.id)?;
        Ok(format!("/corpospec/v1/actions/{}", self.id))
    }
}

impl Confirmation {
    /// Restore private context only after matching every transmitted field.
    pub fn into_receipt(self, action: &Action) -> Result<Receipt, FlowError> {
        require(self.work == Work::from_action(action)?)?;
        let receipt = Receipt {
            action: action.clone(),
            reference: self.reference,
            status: self.status,
        };
        receipt.verify(action)?;
        Ok(receipt)
    }
}

#[cfg(feature = "schema")]
pub fn schemas() -> impl Serialize {
    std::collections::BTreeMap::from([
        ("work", schemars::schema_for!(Work)),
        ("confirmation", schemars::schema_for!(Confirmation)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_a_final_exact_result_restores_local_context() {
        let action: Action =
            serde_json::from_str(include_str!("../../../../examples/flows/pick-ticket.json"))
                .expect("action");
        let work = Work::from_action(&action).expect("projection");
        assert_eq!(work.path().expect("path"), "/corpospec/v1/actions/pick-42");
        assert_eq!(
            serde_json::to_value(&work).expect("json"),
            json!({
                "id":"pick-42","operation":"create-pick-ticket","resource":"operations/orders/order-42","quantity":1,"unit":"kits"
            })
        );
        let confirmation = Confirmation {
            work,
            status: Status::Applied,
            reference: "ticket-7".into(),
        };
        assert_eq!(
            confirmation
                .clone()
                .into_receipt(&action)
                .expect("receipt")
                .action,
            action
        );
        let mut bad = confirmation.clone();
        bad.reference = "../other".into();
        assert!(bad.into_receipt(&action).is_err());
        let mut bad = confirmation.clone();
        bad.work.id = "../other".into();
        assert!(bad.work.path().is_err());
        assert!(bad.into_receipt(&action).is_err());
        let mut bad = confirmation.clone();
        bad.work.quantity = 2;
        assert!(bad.into_receipt(&action).is_err());
        let mut bad = serde_json::to_value(confirmation).expect("confirmation");
        bad["status"] = json!("accepted");
        assert!(serde_json::from_value::<Confirmation>(bad).is_err());
    }
}
