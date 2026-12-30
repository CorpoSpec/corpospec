//! A courier has two days to deliver fifteen van loads. Does hiring three
//! extra vans on day one clear the backlog while protecting rural service?
//! Run from the workspace with the installed CLI on PATH.
//!
//! ```sh
//! cargo run --locked -p corpospec-ontology --example dispatch | corpospec flow run -
//! ```

use corpospec_ontology::flow::{
    Amount, Calculation, Check, Event, Flow,
    Instruction::{Apply, Balance, Literal},
    Operator, Port, Rule, Scenario, Stock, Version,
};

fn main() -> serde_json::Result<()> {
    serde_json::to_writer(std::io::stdout().lock(), &dispatch())
}

fn dispatch() -> Flow {
    // Each van delivers one load per day and returns before the next shift.
    let mut stocks = vec![Stock {
        id: "vans".into(),
        unit: "vans".into(),
        opening: 6.into(),
        renew: true,
    }];
    for (route, loads) in [("city", 10), ("rural", 5)] {
        for (stage, count) in [("queue", loads), ("delivered", 0)] {
            stocks.push(Stock {
                id: format!("{route}-{stage}"),
                unit: "loads".into(),
                opening: count.into(),
                renew: false,
            });
        }
    }

    // Reserve at least one third of today's fleet for rural deliveries.
    // The limit is floor(vans * 2 / 3), including any rentals that day.
    let vans = Balance {
        balance: "vans".into(),
    };
    let city_limit = Amount::Calculation(Calculation {
        calc: vec![
            vans.clone(),
            Literal { literal: 2 },
            Apply(Operator::Mul),
            Literal { literal: 3 },
            Apply(Operator::FloorDiv),
        ],
    });
    // Each rule reads the fleet remaining after the preceding dispatch.
    let remaining = Amount::Calculation(Calculation { calc: vec![vans] });
    Flow {
        version: Version::V1,
        id: "courier-dispatch".into(),
        period_unit: "day".into(),
        stocks,
        rules: vec![
            deliver("city-first", "city", city_limit),
            deliver("rural", "rural", remaining.clone()),
            deliver("release-reserve", "city", remaining),
        ],
        scenarios: vec![scenario("regular", 0), scenario("rental", 3)],
    }
}

fn deliver(id: &str, route: &str, limit: Amount) -> Rule {
    let one = |stock| Port {
        stock,
        amount: 1.into(),
    };
    Rule {
        id: id.into(),
        limit,
        inputs: vec![one("vans".into()), one(format!("{route}-queue"))],
        outputs: vec![one(format!("{route}-delivered"))],
        ..Rule::default()
    }
}

fn scenario(id: &str, rentals: u64) -> Scenario {
    Scenario {
        id: id.into(),
        periods: 2,
        events: vec![Event {
            period: 1,
            stock: "vans".into(),
            add: rentals.into(),
        }],
        // The service agreement allows one rural load to roll into day three.
        checks: vec![Check {
            period: 2,
            stock: "rural-queue".into(),
            min: None,
            max: Some(1.into()),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_preserves_reservations_and_one_day_rental() {
        let json = serde_json::to_vec(&dispatch()).expect("serialize dispatch");
        let flow: Flow = serde_json::from_slice(&json).expect("read CLI input");
        let runs = flow.run().expect("run both scenarios");
        assert_eq!(runs.len(), 2);
        for (run, first_day, second_day) in
            [(&runs[0], (4, 2), (8, 4)), (&runs[1], (6, 3), (10, 5))]
        {
            assert!(run.passed());
            assert_eq!(run.periods.len(), 2);
            for (day, (city, rural)) in run.periods.iter().zip([first_day, second_day]) {
                assert_eq!(day.balances["city-delivered"], city);
                assert_eq!(day.balances["rural-delivered"], rural);
                assert_eq!(day.balances["vans"], 0);
            }
        }
    }

    #[test]
    fn rounds_reserve_up_and_offers_only_the_remaining_fleet() {
        let mut flow = dispatch();
        flow.scenarios = vec![scenario("one-rental", 1)];
        let runs = flow.run().expect("run fractional reserve");
        let first = &runs[0].periods[0];
        assert_eq!(first.steps[0].limit, 4);
        assert_eq!(first.steps[1].limit, 3);
        assert_eq!(first.steps[2].limit, 0);
    }

    #[test]
    fn city_takes_unused_reservations_after_rural_dispatch() {
        let mut flow = dispatch();
        let rural = flow
            .stocks
            .iter_mut()
            .find(|s| s.id == "rural-queue")
            .expect("rural route");
        rural.opening = 1.into();
        let runs = flow.run().expect("run low rural demand");
        let first = &runs[0].periods[0];
        assert_eq!(first.balances["city-delivered"], 5);
        assert_eq!(first.balances["rural-delivered"], 1);
    }
}
