#![cfg(feature = "evidence")]

use corpospec_ontology::{
    close::{Error, Report, evaluate},
    consolidation::Consolidation,
    evidence::{Bundle, Policy},
    expansion::Expansion,
    financing::{Event, Financing},
};

struct Case {
    financing: Financing,
    expansion: Expansion,
    book: Consolidation,
    policy: Policy,
    bundle: Bundle,
}
fn sample() -> Case {
    macro_rules! read {
        ($name:literal) => {
            serde_json::from_str(include_str!(concat!(
                "../../../examples/flows/close/",
                $name,
                ".json"
            )))
            .unwrap()
        };
    }
    Case {
        financing: read!("financing"),
        expansion: read!("expansion"),
        book: read!("consolidation"),
        policy: read!("trust"),
        bundle: read!("observations"),
    }
}
impl Case {
    fn run(&self) -> Result<Report, Error> {
        evaluate(
            &self.financing,
            &self.expansion,
            &self.book,
            &self.policy,
            &self.bundle,
            "2026-04-02",
        )
    }
}

#[test]
fn signed_q1_cash_matches_both_programs_and_the_actual_journals() {
    let mut case = sample();
    case.book.books.reverse();
    case.bundle.envelopes.reverse();
    let report = case.run().unwrap();
    assert!(report.passed, "{:?}", report.differences);
    assert_eq!(report.evidence.checks.len(), 17);
    assert!(
        report
            .evidence
            .checks
            .iter()
            .all(|c| c.confirmed_by.len() == 2)
    );
    assert_eq!(report.financing.closing_cash, 188555822);
    assert_eq!(report.consolidation.statements.cash, 190419222);
}

#[test]
fn offsetting_cost_changes_do_not_pass_an_event_level_check() {
    let mut case = sample();
    case.expansion.policy.processor_bps = 100;
    case.expansion.periods[0].fixed_cost += 11000;
    let report = case.run().unwrap();
    assert!(
        report.expansion.passed
            && report.financing.passed
            && report.consolidation.passed
            && report.evidence.passed
    );
    assert!(!report.passed);
    assert_eq!(report.differences.len(), 2);
    assert!(
        report
            .differences
            .iter()
            .any(|d| d.contains("eu-q1-processor"))
    );
    assert!(report.differences.iter().any(|d| d.contains("eu-q1-cost")));
}

#[test]
fn matching_events_do_not_prove_opening_and_closing_balances() {
    for index in 0..=1 {
        let mut case = sample();
        let other = if index == 0 { 3 } else { 1 };
        let accounts = &mut case.book.books[index].accounts;
        accounts[0].opening += 1;
        accounts[0].closing += 1;
        accounts[other].opening -= 1;
        accounts[other].closing -= 1;
        let result = case.run().unwrap();
        assert!(!result.passed && result.evidence.passed);
        assert!(result.differences.iter().any(|s| s.contains("opening")));
        assert!(result.differences.iter().any(|s| s.contains("closing")));
    }
}

#[test]
fn dates_event_ids_and_confirmation_quorum_are_in_scope() {
    let mut case = sample();
    case.book.books[0].journals[0].date = "2026-01-02".into();
    case.book.books[0].journals[1].date = "2026-01-02".into();
    let result = case.run().unwrap();
    assert!(!result.passed && !result.evidence.passed);
    assert!(
        result
            .differences
            .iter()
            .any(|s| s.contains("finance-term-draw"))
    );
    let mut case = sample();
    case.book.books[0].journals[0].lines[0].posting = Some("other".into());
    let result = case.run().unwrap();
    assert!(!result.passed);
    assert!(result.differences.iter().any(|s| s.contains("other")));
    assert!(
        result
            .differences
            .iter()
            .any(|s| s.contains("finance-term-draw"))
    );
    let mut case = sample();
    case.bundle.envelopes.pop();
    let result = case.run().unwrap();
    assert!(!result.passed && !result.evidence.passed);
}

#[test]
fn a_failed_standalone_control_cannot_be_overridden_by_signatures() {
    let mut case = sample();
    case.financing.covenants.minimum_cash = 500000000;
    let result = case.run().unwrap();
    assert!(!result.passed && !result.financing.passed && result.evidence.passed);
    let mut case = sample();
    case.expansion.selected = "slow".into();
    let result = case.run().unwrap();
    assert!(!result.passed && !result.expansion.passed);
    let mut case = sample();
    case.book.books[1].accounts[4].closing = 1;
    let result = case.run().unwrap();
    assert!(!result.passed && !result.consolidation.passed && result.evidence.passed);
}

#[test]
fn mismatched_scope_and_colliding_projection_ids_are_rejected() {
    let mut case = sample();
    case.expansion.reviewed_on = "2026-04-03".into();
    assert!(case.run().is_err());
    let mut case = sample();
    case.book.start = "2025-12-31".into();
    assert!(case.run().is_err());
    let mut case = sample();
    case.policy.entities.push("entity/extra".into());
    assert!(case.run().is_err());
    let mut case = sample();
    case.expansion.parent.account = "other".into();
    assert!(case.run().is_err());
    let mut case = sample();
    case.expansion.periods[0].from = "2026-01-02".into();
    assert!(case.run().is_err());
    let mut case = sample();
    if let Event::Draw { id, .. } = &mut case.financing.events[0] {
        *id = "term-fx".into();
    }
    case.expansion.id = "finance".into();
    case.expansion.periods[0].id = "term".into();
    for s in &mut case.expansion.scenarios {
        s.orders[0].period = "term".into();
    }
    for postings in [
        case.expansion.run().unwrap().postings,
        case.financing.run().unwrap().postings,
    ] {
        assert!(postings.iter().any(|p| p.id == "finance-term-fx-fee"));
    }
    assert!(case.run().is_err());
}

// Keep all signed cash events and native trials balanced. The linked close
// has additional information unavailable to the standalone ledger.
fn accounting_hold(case: &Case, message: &str) {
    let report = case.run().unwrap();
    assert!(report.financing.passed && report.expansion.passed);
    assert!(report.consolidation.passed && report.evidence.passed);
    assert!(
        !report.passed && report.differences.iter().any(|d| d.contains(message)),
        "Expected {message} in {:?}",
        report.differences
    );
}

#[test]
fn loan_proceeds_cannot_be_reported_as_revenue_or_eliminated_as_an_internal_loan() {
    use corpospec_ontology::consolidation::{Account, Journal, Kind, Line, Link};
    let mut case = sample();
    case.book.books[0].accounts[4].kind = Kind::Revenue;
    accounting_hold(&case, "term");

    let mut case = sample();
    let [parent, local] = case.book.books.as_mut_slice() else {
        unreachable!()
    };
    let link = Link {
        id: "wrong-loan".into(),
        counterparty: local.entity.clone(),
        evidence: "agreements/unrelated".into(),
    };
    parent.accounts.push(Account {
        id: "internal-lender".into(),
        kind: Kind::DueTo,
        opening: 0,
        closing: -22_000_000,
        elimination: Some(link.clone()),
    });
    parent.accounts[4].closing += 22_000_000;
    parent.journals[0].lines[1].amount += 22_000_000;
    parent.journals[0].lines.push(Line {
        account: "internal-lender".into(),
        amount: -22_000_000,
        posting: None,
    });
    local.accounts.push(Account {
        id: "loan-out".into(),
        kind: Kind::DueFrom,
        opening: 0,
        closing: 20_000_000,
        elimination: Some(Link {
            counterparty: parent.entity.clone(),
            ..link
        }),
    });
    local.accounts[3].closing -= 20_000_000;
    local.journals.push(Journal {
        id: "wrong-loan".into(),
        date: "2026-03-31".into(),
        evidence: "journals/unrelated".into(),
        lines: vec![
            Line {
                account: "loan-out".into(),
                amount: 20_000_000,
                posting: None,
            },
            Line {
                account: "subscriptions".into(),
                amount: -20_000_000,
                posting: None,
            },
        ],
    });
    let provisional = case.book.run().unwrap();
    assert_eq!(provisional.statements.liabilities, 500_000);
    assert_eq!(provisional.statements.net_income, 21_819_222);
    accounting_hold(&case, "term");
}

#[test]
fn reversing_unplanned_principal_entries_and_misclassified_fees_are_visible() {
    let mut case = sample();
    let parent = &mut case.book.books[0];
    for (name, amount) in [("reclass", 5000), ("undo", -5000)] {
        let mut j = parent.journals[2].clone();
        j.id = name.into();
        j.evidence = format!("journals/{name}");
        j.date = "2026-03-31".into();
        j.lines[0].posting = None;
        j.lines[0].account = "term-debt".into();
        j.lines[0].amount = amount;
        j.lines[1].amount = -amount;
        parent.journals.push(j);
    }
    accounting_hold(&case, "term");

    let mut case = sample();
    let parent = &mut case.book.books[0];
    parent.journals[5].lines[1].account = "origination-fee".into();
    parent.accounts[3].closing -= 3_000_000;
    parent.accounts[5].closing += 3_000_000;
    accounting_hold(&case, "finance-seed-fee");
}

#[test]
fn local_receipts_must_recognize_the_projected_tax_and_clear_its_liability() {
    let mut case = sample();
    let local = &mut case.book.books[1];
    local.journals[0].lines[1].amount -= 10_000;
    local.journals[0].lines[2].amount += 10_000;
    local.accounts[3].closing -= 10_000;
    local.accounts[4].closing += 10_000;
    accounting_hold(&case, "eu-q1-sales");

    let mut case = sample();
    let local = &mut case.book.books[1];
    let mut other = local.accounts[4].clone();
    other.id = "unrelated".into();
    other.closing = 100_000;
    local.journals[1].lines[1].account = other.id.clone();
    local.accounts[4].closing = -100_000;
    local.accounts.push(other);
    accounting_hold(&case, "eu-q1-tax");
}

#[test]
fn transfers_require_a_reciprocal_settlement_and_direct_costs_are_expenses() {
    use corpospec_ontology::consolidation::Kind;
    let mut case = sample();
    for (book, kind) in [(0, Kind::Asset), (1, Kind::Liability)] {
        let row = &mut case.book.books[book].accounts[2];
        row.kind = kind;
        row.elimination = None;
    }
    accounting_hold(&case, "eu-q1-remit");
    let mut case = sample();
    case.book.books[1].accounts[6].kind = Kind::Asset;
    accounting_hold(&case, "eu-q1-cost");
}

#[test]
fn conversion_needs_an_exact_dated_noncash_debit_and_equity_credit() {
    use corpospec_ontology::{
        consolidation::{Journal, Line},
        evidence::Statement,
    };
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use std::fmt::Write as _;
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut s, n| {
            write!(s, "{n:02x}").unwrap();
            s
        })
    }

    let mut case = sample();
    if let Event::Draw {
        conversion_price, ..
    } = &mut case.financing.events[0]
    {
        *conversion_price = Some(50);
    }
    case.financing.events.push(Event::Convert {
        id: "exchange".into(),
        date: "2026-03-01".into(),
        loan: "term".into(),
    });
    let parent = &mut case.book.books[0];
    parent.journals.splice(
        8..10,
        [Journal {
            id: "exchange".into(),
            date: "2026-03-01".into(),
            evidence: "journals/exchange".into(),
            lines: vec![
                Line {
                    account: "term-debt".into(),
                    amount: 25_000_000,
                    posting: None,
                },
                Line {
                    account: "paid-in-capital".into(),
                    amount: -25_000_000,
                    posting: None,
                },
            ],
        }],
    );
    parent.accounts[0].closing += 2_701_712;
    parent.accounts[3].closing -= 25_000_000;
    parent.accounts[4].closing = 0;
    parent.accounts[6].closing -= 201_712;
    // The test scenario has no March loan cash payments. Create independent
    // ephemeral test authorities to confirm the other 15 frozen movements.
    for (authority, envelope) in case
        .policy
        .authorities
        .iter_mut()
        .zip(&mut case.bundle.envelopes)
    {
        let secret = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(secret.as_ref()).unwrap();
        authority.public_key_hex = hex(key.public_key().as_ref());
        let mut signed: Statement = serde_json::from_str(&envelope.payload).unwrap();
        signed
            .observations
            .retain(|row| !row.event.id().ends_with("-202603"));
        envelope.payload = serde_json::to_string(&signed).unwrap();
        envelope.signature_hex = hex(key.sign(envelope.payload.as_bytes()).as_ref());
    }
    let report = case.run().unwrap();
    assert!(report.passed, "{:?}", report.differences);
    assert_eq!(report.consolidation.statements.liabilities, 0);
    case.book.books[0].journals[8].date = "2026-03-02".into();
    accounting_hold(&case, "term");
}

#[test]
fn contra_liabilities_cannot_hide_debt_even_when_the_loan_account_matches() {
    use corpospec_ontology::consolidation::{Account, Kind};
    let mut case = sample();
    let parent = &mut case.book.books[0];
    parent.accounts.push(Account {
        id: "contra".into(),
        kind: Kind::Liability,
        opening: 22_500_000,
        closing: 22_500_000,
        elimination: None,
    });
    parent.accounts[3].opening -= 22_500_000;
    parent.accounts[3].closing -= 22_500_000;
    accounting_hold(&case, "liabilities");
}

#[test]
fn equity_proceeds_can_be_allocated_between_multiple_credit_accounts() {
    use corpospec_ontology::consolidation::{Account, Kind, Line};
    let mut case = sample();
    let parent = &mut case.book.books[0];
    parent.accounts.push(Account {
        id: "premium".into(),
        kind: Kind::Equity,
        opening: 0,
        closing: -100_000_000,
        elimination: None,
    });
    parent.accounts[3].closing += 100_000_000;
    let lines = &mut parent.journals[4].lines;
    lines[1].amount += 100_000_000;
    lines.push(Line {
        account: "premium".into(),
        amount: -100_000_000,
        posting: None,
    });
    lines.reverse();
    let result = case.run().unwrap();
    assert!(result.passed, "{:?}", result.differences);
}
