//! Independent monthly accounting for the hosted subscription example.
use corpospec_ontology::flow::{Event, Flow, Run, Scenario};

const PRICE: u64 = 1_500;
const SOURCE: &str = include_str!("../../../examples/flows/subscription.json");

fn subscription() -> Flow {
    serde_json::from_str(SOURCE).expect("subscription program")
}

#[test]
fn each_prospect_invoice_and_exit_reconciles_every_month() {
    let model = subscription();
    assert_eq!(model.period_unit, "month");
    let runs = model.run().unwrap();
    assert_eq!(runs.len(), 3);
    for (run, expected) in runs.iter().zip([
        ("normal", 90, 112_500),
        ("constrained", 64, 73_500),
        ("sunset", 16, 22_500),
    ]) {
        assert_eq!(run.scenario, expected.0);
        assert!(run.passed() && !run.checks.is_empty());
        assert_eq!(run.periods.len(), 10);
        verify_months(run);
        let last = &run.periods[9].balances;
        assert_eq!((last["delivered"], last["cash"]), (expected.1, expected.2));
        if run.scenario == "sunset" {
            assert!(run.pending.is_empty());
            assert_eq!(last, &run.periods[8].balances, "closed state is stable");
        } else {
            assert_eq!(run.pending.len(), 1);
            let d = &run.pending[0];
            assert_eq!((d.stock.as_str(), d.period, d.amount), ("settling", 11, 14));
        }
    }
}

fn verify_months(run: &Run) {
    // Derive expectations from the business schedule, independently of the
    // rule order, batch counts, events and checks in the executable file.
    let mut prior_activations = 0;
    let mut service = 0;
    let mut cash = 0;
    let mut authorized = 0;
    for (i, month) in run.periods.iter().enumerate() {
        let n = i as u64 + 1;
        assert_eq!(month.period as u64, n);
        let b = &month.balances;
        let stopped = run.scenario == "sunset" && n >= 5;
        let months_open = if stopped { 4 } else { n };
        let support = if run.scenario == "constrained" {
            n.min(4)
        } else {
            0
        };
        let acquired = (3 * months_open).min(15);
        let activated = (2 * months_open - support).min(15);
        let cases = u64::from(run.scenario == "constrained" && n <= 4);
        let work = cases + activated - prior_activations;
        assert_eq!(b["team-hours"] + 4 * work, 8);
        prior_activations = activated;
        let paused = u64::from(!stopped && matches!(n, 2 | 4 | 5));
        let churn = u64::from(n >= 3);
        let retired = if stopped { 7 } else { 0 };
        let active = activated - paused - churn - retired;
        assert_eq!(b["prospects"], 15 - acquired);
        assert_eq!(b["declined-signups"], if stopped { 4 } else { 0 });
        assert_eq!(b["waiting"] + b["declined-signups"], acquired - activated);
        assert_eq!((b["active"], b["paused"]), (active, paused));
        assert_eq!((b["churned"], b["retired"]), (churn, retired));
        assert_eq!(
            b["active"] + b["paused"] + b["exiting"] + b["erased"],
            activated
        );

        // A cancellation in month 3 and seven forced departures in month 5.
        // Each export slot clears an erasure obligation one month later.
        let erased = u64::from(n >= 4) + if stopped { (2 * (n - 5)).min(7) } else { 0 };
        assert_eq!(b["erased"], erased);
        assert_eq!(b["exiting"], churn + retired - erased);
        assert_eq!(b["export-queue"], b["exiting"].saturating_sub(2));
        assert_eq!(b["closed"], u64::from(stopped && n >= 9));
        assert_eq!(b["operating"] + b["closed"], 1);

        // The month-2 rejection and one month-4 rejection recover on retry.
        // The other month-4 invoice is written off in month 5.
        let failed = match n {
            2 => 1,
            4 => 2,
            _ => 0,
        };
        let recovered = u64::from(matches!(n, 3 | 5));
        service += active;
        cash += authorized * PRICE;
        authorized = active + recovered - failed;
        assert_eq!(b["delivered"], service);
        assert_eq!(b["billed"], service * PRICE);
        assert_eq!(b["failed"], failed);
        assert_eq!(b["outstanding"], authorized + failed);
        assert_eq!(b["cash"], cash);
        assert_eq!(b["written-off"], PRICE * u64::from(n >= 5));
        assert_eq!(
            b["billed"],
            b["cash"] + b["written-off"] + PRICE * b["outstanding"]
        );
        for id in [
            "unbilled",
            "charges",
            "authorized",
            "settling",
            "erase-due",
            "support-cases",
            "pause-requests",
            "resume-requests",
            "cancel-requests",
            "declines",
            "write-offs",
        ] {
            assert_eq!(b[id], 0, "unexpected residue in {id} at month {n}");
        }
    }
}

#[test]
fn only_a_pause_can_be_reversed_and_unused_requests_expire() {
    // With just one account there is no other customer to absorb a stale request.
    let mut model = subscription();
    model
        .stocks
        .iter_mut()
        .find(|s| s.id == "prospects")
        .unwrap()
        .opening = 1.into();
    model.scenarios = vec![Scenario {
        id: "one-account".into(),
        periods: 8,
        events: [
            (1, "resume-requests"), // no paused account yet
            (2, "pause-requests"),
            (4, "resume-requests"),
            (5, "cancel-requests"),
            (6, "resume-requests"), // already cancelled
            (7, "sunset"),
            (8, "resume-requests"), // already terminated
        ]
        .into_iter()
        .map(|(period, stock)| Event {
            period,
            stock: stock.into(),
            add: 1.into(),
        })
        .collect(),
        checks: vec![],
    }];
    let run = model.run().unwrap().pop().unwrap();
    let series = |stock: &str| {
        run.periods
            .iter()
            .map(|p| p.balances[stock])
            .collect::<Vec<_>>()
    };
    assert_eq!(series("active"), [1, 0, 0, 1, 0, 0, 0, 0]);
    assert_eq!(series("paused"), [0, 1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(series("exiting"), [0, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(series("erased"), [0, 0, 0, 0, 0, 1, 1, 1]);
    assert_eq!(series("closed"), [0, 0, 0, 0, 0, 0, 1, 1]);
    assert_eq!(
        series("cash"),
        [
            0,
            PRICE,
            PRICE,
            PRICE,
            2 * PRICE,
            2 * PRICE,
            2 * PRICE,
            2 * PRICE
        ]
    );
    assert!(run.pending.is_empty());
}

#[test]
fn sunset_waits_for_both_customer_data_and_money_in_transit() {
    for (rule, delay, pending, obligation) in [
        ("export", 3, "erase-due", "exiting"),
        ("submit", 6, "settling", "outstanding"),
    ] {
        let mut model = subscription();
        model.rules.iter_mut().find(|r| r.id == rule).unwrap().delay = delay;
        let run = model.run().unwrap().pop().unwrap();
        assert_eq!(run.scenario, "sunset");
        assert!(!run.passed());
        let last = &run.periods[9].balances;
        assert_eq!(last["closed"], 0);
        assert_eq!(last[obligation], 1);
        assert!(
            run.pending
                .iter()
                .any(|d| d.stock == pending && d.period == 11 && d.amount == 1)
        );
    }
}
