//! Chart of Accounts — multi-jurisdiction
//!
//! One CoA per (entity, basis) tuple. Seed catalogues for SKR04 / SKR03 /
//! US-GAAP / IFRS / HGB-PKG ship in `corpospec-validate/data/coa-seeds/`.
//! Each account is cross-tagged with XBRL concepts so statement renderers
//! derive deterministically.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Accounting basis the CoA implements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CoaBasis {
    /// DATEV SKR04 (industry default for DE GmbH/UG).
    Skr04,
    /// DATEV SKR03 (legacy DE small-business default).
    Skr03,
    /// US Generally Accepted Accounting Principles.
    UsGaap,
    /// IFRS as issued by the IASB.
    Ifrs,
    /// HGB Posten-Gliederung per §§266 / §275.
    HgbPkg,
    /// UK FRS 102 chart.
    Frs102,
    /// Swiss GAAP FER.
    SwissGaapFer,
    /// Adopter-defined custom chart.
    Custom,
}

/// Top-level account classification. Contra accounts are explicit
/// variants so balance signs are unambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccountTypeEnum {
    Asset,
    Liability,
    Equity,
    Income,
    Expense,
    ContraAsset,
    ContraLiability,
    ContraEquity,
    ContraIncome,
    ContraExpense,
    /// Memo / off-balance-sheet line used for tracking only.
    Memo,
}

impl AccountTypeEnum {
    /// The natural (normal) balance side of an account of this type.
    pub fn natural_normal_balance(&self) -> NormalBalance {
        match self {
            Self::Asset
            | Self::Expense
            | Self::ContraLiability
            | Self::ContraEquity
            | Self::ContraIncome => NormalBalance::Debit,
            Self::Liability
            | Self::Equity
            | Self::Income
            | Self::ContraAsset
            | Self::ContraExpense => NormalBalance::Credit,
            Self::Memo => NormalBalance::Debit, // memo by convention; balance side is non-load-bearing
        }
    }

    /// Whether this is a "contra" type (inverts the side of its base
    /// classification).
    pub fn is_contra(&self) -> bool {
        matches!(
            self,
            Self::ContraAsset
                | Self::ContraLiability
                | Self::ContraEquity
                | Self::ContraIncome
                | Self::ContraExpense
        )
    }
}

/// Normal-balance side of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NormalBalance {
    Debit,
    Credit,
}

/// Currency scope of postings to this account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CurrencyScope {
    /// Postings only in the entity's functional currency.
    FunctionalOnly,
    /// Multi-currency postings permitted (typical for cash and FX
    /// revaluation accounts).
    Any,
}

/// Account-record lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Active,
    Archived,
}

/// One GL account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Account {
    /// Account code per the basis (e.g. SKR04 `"1200"`, US-GAAP
    /// `"1010-Cash"`).
    pub code: String,
    /// Human-readable account name.
    pub name: String,
    /// Parent account code for hierarchical CoAs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Top-level classification.
    pub account_type: AccountTypeEnum,
    /// Cash bucket for tying a closing ledger balance to the treasury snapshot.
    /// Leave unset for non-cash accounts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_classification: Option<crate::cash_position::CashClassification>,
    /// Normal-balance side.
    pub normal_balance: NormalBalance,
    /// Currency scope.
    pub currency_scope: CurrencyScope,
    /// Qualified XBRL concept name (`us-gaap:Cash`, `ifrs-full:CashAndCashEquivalents`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xbrl_concept: Option<String>,
    /// IFRS Foundation taxonomy concept reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ifrs_taxonomy_ref: Option<String>,
    /// SKR04 / SKR03 DATEV code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datev_skr_code: Option<String>,
    /// Status.
    pub status: AccountStatus,
    /// When this account was opened.
    pub opened: IsoDate,
    /// When this account was closed (rare; typically archived not closed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<IsoDate>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Account {
    /// Whether the declared `normal_balance` matches the natural side for
    /// the account_type. The validator hints when they diverge.
    pub fn has_natural_normal_balance(&self) -> bool {
        self.normal_balance == self.account_type.natural_normal_balance()
    }

    /// Whether the account is active (in-use).
    pub fn is_active(&self) -> bool {
        self.status == AccountStatus::Active && self.closed.is_none()
    }
}

/// Chart-of-Accounts record per BDR 0066 §1.
///
/// One per (entity, basis) tuple. The same entity may carry multiple CoAs
/// when running parallel books under different frameworks (e.g. HGB local
/// + IFRS for group consolidation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ChartOfAccounts {
    /// PathRef identifier, conventionally
    /// `financials/chart-of-accounts/<entity>-<basis>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The legal entity whose books this CoA serves.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Accounting basis.
    pub basis: CoaBasis,
    /// Free-form version label (e.g. `"DATEV-2024-Q4"`, `"FASB-ASC-2024"`).
    pub version: String,
    /// Functional currency of the books.
    pub currency: IsoCurrency,
    /// When this CoA version took effect.
    pub effective_from: IsoDate,
    /// When this CoA version was superseded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    /// Accounts in this chart. Order is by `code` lexicographically by
    /// convention.
    pub accounts: Vec<Account>,
}

impl ChartOfAccounts {
    /// Find an account by code. Linear scan — adopters with very large
    /// charts (>1000 accounts) should index externally.
    pub fn account(&self, code: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.code == code)
    }

    /// Count of active accounts.
    pub fn active_account_count(&self) -> usize {
        self.accounts.iter().filter(|a| a.is_active()).count()
    }

    /// Whether all account codes are unique within this chart.
    pub fn codes_are_unique(&self) -> bool {
        let mut seen = std::collections::HashSet::new();
        for a in &self.accounts {
            if !seen.insert(a.code.as_str()) {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_account(code: &str, ty: AccountTypeEnum) -> Account {
        Account {
            code: code.into(),
            cash_classification: None,
            name: format!("Account {code}"),
            parent: None,
            account_type: ty,
            normal_balance: ty.natural_normal_balance(),
            currency_scope: CurrencyScope::FunctionalOnly,
            xbrl_concept: None,
            ifrs_taxonomy_ref: None,
            datev_skr_code: Some(code.into()),
            status: AccountStatus::Active,
            opened: IsoDate("2026-05-25".into()),
            closed: None,
            note: None,
        }
    }

    fn sample_coa() -> ChartOfAccounts {
        ChartOfAccounts {
            id: PathRef("financials/chart-of-accounts/sample-entity-skr04".into()),
            entity: PathRef("entity/sample-entity".into()),
            basis: CoaBasis::Skr04,
            version: "DATEV-2024-Q4".into(),
            currency: IsoCurrency("EUR".into()),
            effective_from: IsoDate("2026-05-25".into()),
            effective_to: None,
            accounts: vec![
                sample_account("1200", AccountTypeEnum::Asset),
                sample_account("1410", AccountTypeEnum::Asset),
                sample_account("1600", AccountTypeEnum::Liability),
                sample_account("2010", AccountTypeEnum::Equity),
                sample_account("2200", AccountTypeEnum::Expense),
            ],
        }
    }

    #[test]
    fn natural_normal_balance_for_account_types() {
        assert_eq!(
            AccountTypeEnum::Asset.natural_normal_balance(),
            NormalBalance::Debit
        );
        assert_eq!(
            AccountTypeEnum::Expense.natural_normal_balance(),
            NormalBalance::Debit
        );
        assert_eq!(
            AccountTypeEnum::Liability.natural_normal_balance(),
            NormalBalance::Credit
        );
        assert_eq!(
            AccountTypeEnum::Equity.natural_normal_balance(),
            NormalBalance::Credit
        );
        assert_eq!(
            AccountTypeEnum::Income.natural_normal_balance(),
            NormalBalance::Credit
        );
        assert_eq!(
            AccountTypeEnum::ContraAsset.natural_normal_balance(),
            NormalBalance::Credit
        );
    }

    #[test]
    fn is_contra_partition() {
        assert!(AccountTypeEnum::ContraAsset.is_contra());
        assert!(AccountTypeEnum::ContraIncome.is_contra());
        assert!(!AccountTypeEnum::Asset.is_contra());
        assert!(!AccountTypeEnum::Memo.is_contra());
    }

    #[test]
    fn account_lookup_by_code() {
        let coa = sample_coa();
        assert!(coa.account("1200").is_some());
        assert!(coa.account("9999").is_none());
    }

    #[test]
    fn active_count_matches() {
        let coa = sample_coa();
        assert_eq!(coa.active_account_count(), 5);
    }

    #[test]
    fn codes_are_unique_true_for_well_formed() {
        let coa = sample_coa();
        assert!(coa.codes_are_unique());
    }

    #[test]
    fn codes_are_unique_false_for_duplicate() {
        let mut coa = sample_coa();
        coa.accounts
            .push(sample_account("1200", AccountTypeEnum::Asset));
        assert!(!coa.codes_are_unique());
    }

    #[test]
    fn account_has_natural_normal_balance() {
        let acct = sample_account("1200", AccountTypeEnum::Asset);
        assert!(acct.has_natural_normal_balance());
    }
}
