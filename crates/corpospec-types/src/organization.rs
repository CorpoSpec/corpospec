//! Dated ownership and work, delegated authority, payroll, and contractual payments.
//! See ORGANIZATION.md for cross-record constraints and examples.

use serde::{Deserialize, Serialize};

use crate::common::{IsoCurrency, IsoDate, PathRef};
use crate::foundation::Money;
use crate::leave::LeaveType;

/// One holder's aggregate direct rights in the subject entity over an inclusive interval.
/// The register can cover a subset of holders. Voting and economic rights may differ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OwnershipLink {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub holder: PathRef,
    #[cfg_attr(feature = "schema", schemars(range(max = 10000)))]
    pub economic_bps: u16,
    #[cfg_attr(feature = "schema", schemars(range(max = 10000)))]
    pub voting_bps: u16,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_through: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["resolution","equity-transaction","share-register","bdr"])))]
    pub basis: Option<PathRef>,
}

/// A dated allocation of one person's normal capacity within this organisation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkAssignment {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: PathRef,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 10000)))]
    pub allocation_bps: u16,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_through: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub manager: Option<PathRef>,
}

/// Leave entitlement. Omit annual_minutes for flexible leave without an accrual balance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, rename = "WorkLeavePolicy")
)]
pub struct LeavePolicy {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub leave_type: LeaveType,
    #[cfg_attr(feature = "schema", schemars(range(max = 10000)))]
    pub paid_bps: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 4294967295u32)))]
    pub annual_minutes: Option<u32>,
    pub approval_required: bool,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_through: Option<IsoDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PayrollBatchStatus {
    Draft,
    Approved,
    Paid,
}

/// Control totals for a pay run without disclosing employee pay lines.
/// Approved and paid batches require authorization of the total employer cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PayrollBatch {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub pay_date: IsoDate,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 4294967295u32)))]
    pub recipient_count: u32,
    pub gross: Money,
    pub deductions: Money,
    pub net: Money,
    pub employer_contributions: Money,
    pub employer_cost: Money,
    pub status: PayrollBatchStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["approval-decision"])))]
    pub approval: Option<PathRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum DelegatedAction {
    Payroll,
    Disbursement,
}

/// An individual spending mandate. The limit applies to one decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Delegation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub grantor: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub delegate: PathRef,
    pub action: DelegatedAction,
    /// Optional restrictions on disbursements, in addition to the per-decision limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["cash-account"])))]
    pub account: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["agreement-obligation"])))]
    pub obligation: Option<PathRef>,
    pub limit: Money,
    pub effective_from: IsoDate,
    pub effective_through: IsoDate,
    /// First day without authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_on: Option<IsoDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ApprovalOutcome {
    Approved,
    Rejected,
}

/// Historical decision about a specific batch or outflow. No instruction to execute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ApprovalDecision {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["delegation"])))]
    pub delegation: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub requested_by: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub decided_by: PathRef,
    pub decided_on: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["payroll-batch","settlement"])))]
    pub subject: PathRef,
    pub amount: Money,
    pub outcome: ApprovalOutcome,
}

/// An independently addressable cash account with no routing credentials.
/// When registry is set, the name must select exactly one entry there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CashAccount {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bank-account"])))]
    pub registry: Option<PathRef>,
    /// Key of the referenced registry account. Legacy imports can omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 128)))]
    pub account_key: Option<String>,
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 160)))]
    pub name: String,
    pub currency: IsoCurrency,
    #[cfg_attr(feature = "schema", schemars(range(max = 9)))]
    pub scale: u8,
    pub opened: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<IsoDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum SettlementDirection {
    Inflow,
    Outflow,
}

/// One observed movement, identified by an opaque statement reference per account.
/// Amounts are positive in the account unit. Direction carries the sign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Settlement {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["cash-account"])))]
    pub account: PathRef,
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 128)))]
    pub statement_reference: String,
    /// Optional one-to-one link to a signed movement in the bank subledger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bank-transaction"])))]
    pub bank_transaction: Option<PathRef>,
    pub value_date: IsoDate,
    pub direction: SettlementDirection,
    pub amount: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["approval-decision"])))]
    pub approval: Option<PathRef>,
    /// Charge the entire outflow to this contractual spending limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["agreement-obligation"])))]
    pub obligation: Option<PathRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ObligationStatus {
    Open,
    Satisfied,
    Waived,
}

/// A dated deliverable or spending restriction under an existing agreement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgreementObligation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub agreement: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 1000)))]
    pub requirement: String,
    pub effective_from: IsoDate,
    pub due_on: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spending_limit: Option<Money>,
    pub status: ObligationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued","invoice-received","resolution","bdr","regulatory-filing","audit-evidence"])))]
    pub evidence: Vec<PathRef>,
}
