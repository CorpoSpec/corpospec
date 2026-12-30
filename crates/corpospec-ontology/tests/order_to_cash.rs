//! Independent conservation checks for a make-to-order workshop. Checks include
//! work in transit at every close, including deliveries past the last day.
use corpospec_ontology::flow::Flow;
use std::collections::VecDeque;

#[test]
fn orders_cash_and_returnable_crates_reconcile_each_day() {
    let source = include_str!("../../../examples/flows/order-to-cash.json");
    let program: Flow = serde_json::from_str(source).expect("workshop program");
    let runs = program.run().expect("run workshop");
    assert_eq!(runs.len(), 4);
    for (run, (opening, crates, shipped, closing)) in runs.iter().zip([
        (3000, 2, 7, 600),
        (3000, 4, 11, 2200),
        (6000, 2, 8, 3600),
        (6000, 4, 12, 13200),
    ]) {
        assert!(run.passed());
        assert_eq!(run.periods.len(), 12);
        let mut recent = VecDeque::from([0, 0, 0]);
        let mut delivered = 0;
        for day in &run.periods {
            let b = &day.balances;
            let newly_delivered = b["delivered"] - delivered;
            delivered = b["delivered"];
            recent.pop_front();
            recent.push_back(newly_delivered);
            let across_sites = recent.iter().sum::<u64>();
            let unpaid = (recent[1] + recent[2]) * 1600;
            let in_transit = day
                .steps
                .iter()
                .filter(|s| matches!(s.rule.as_str(), "buy" | "assemble"))
                .map(|s| s.batches)
                .sum::<u64>();
            assert_eq!(b["crates"] + across_sites, crates);
            assert_eq!(
                b["orders"] + b["parts"] + b["ready"] + delivered + in_transit,
                12
            );
            assert_eq!(
                b["cash"] + unpaid + (12 - b["orders"]) * 1000,
                opening + delivered * 1600
            );
            assert_eq!(b["to-collect"] + b["to-return"], 0);
        }
        let last = &run.periods.last().expect("closing period").balances;
        assert_eq!((delivered, last["cash"]), (shipped, closing));
        let pending = |stock: &str| {
            run.pending
                .iter()
                .filter(|d| d.stock == stock)
                .map(|d| d.amount)
                .sum::<u64>()
        };
        assert_eq!(pending("crates"), recent.iter().sum::<u64>());
        assert_eq!(pending("cash"), (recent[1] + recent[2]) * 1600);
        assert_eq!(
            pending("ready")
                + pending("parts")
                + last["orders"]
                + last["ready"]
                + last["parts"]
                + delivered,
            12
        );
    }
}
