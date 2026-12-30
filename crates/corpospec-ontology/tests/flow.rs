use corpospec_ontology::flow::{Flow, MAX_AMOUNT, Version};
use serde_json::{Value, json};

fn line() -> Value {
    json!({
        "version": "corpospec.flow/v1",
        "id": "repair",
        "period_unit": "day",
        "stocks": [
            {"id":"queue","unit":"jobs","opening":7},
            {"id":"hours","unit":"h","opening":5,"renew":true},
            {"id":"ready","unit":"jobs","opening":0},
            {"id":"cash","unit":"EUR","opening":0}
        ],
        "rules":[
            {"id":"fix","limit":10,"inputs":[{"stock":"queue","amount":1},{"stock":"hours","amount":2}],
                "outputs":[{"stock":"ready","amount":1}],"delay":1},
            {"id":"collect","limit":10,"inputs":[{"stock":"ready","amount":1}],
                "outputs":[{"stock":"cash","amount":125}],
                "conditions":[{"stock":"cash","max":400}]}
        ],
        "scenarios":[
            {"id":"standard","periods":3,"checks":[{"period":3,"stock":"cash","min":500,"max":500}]},
            {"id":"overtime","periods":3,"events":[{"period":1,"stock":"hours","add":3}],
                "checks":[{"period":3,"stock":"cash","min":501}]}
        ]
    })
}

fn parse(value: Value) -> Flow {
    serde_json::from_value(value).expect("well-shaped program")
}

#[test]
fn pipeline_resets_capacity_tracks_in_flight_work_and_tests_policy_before_dispatch() {
    let model = parse(line());
    assert_eq!(model.version, Version::V1);
    let runs = model.run().expect("runs");
    assert_eq!(model.run().expect("replay"), runs);
    assert_eq!(runs[0].periods[0].balances["cash"], 0);
    assert_eq!(runs[0].periods[1].balances["cash"], 250);
    assert_eq!(runs[0].periods[2].balances["cash"], 500);
    assert_eq!(runs[0].periods[0].steps[0].batches, 2);
    assert_eq!(runs[0].periods[0].steps[0].shortages, ["hours"]);
    assert_eq!(runs[0].pending[0].period, 4);
    assert_eq!(runs[0].pending[0].amount, 2);
    assert!(runs[0].passed());
    assert_eq!(runs[1].periods[0].balances["hours"], 0);
    assert_eq!(runs[1].periods[1].balances["hours"], 1);
    assert_eq!(runs[1].periods[2].steps[1].unmet, ["cash"]);
    assert_eq!(runs[1].periods[2].balances["ready"], 2);
    assert!(!runs[1].passed());
}

#[test]
fn same_period_priority_prevents_double_spend_and_preserves_partial_batches() {
    let mut value = line();
    value["rules"][0]["delay"] = json!(0);
    let mut competing = value["rules"][0].clone();
    competing["id"] = json!("rework");
    value["rules"]
        .as_array_mut()
        .expect("rules")
        .insert(1, competing);
    let runs = parse(value).run().expect("runs");
    let day = &runs[0].periods[0];
    assert_eq!(day.steps[1].batches, 0);
    assert_eq!(day.balances["hours"], 1);
    assert_eq!(day.balances["queue"], 5);
    assert_eq!(day.balances["cash"], 250);
    assert!(runs[0].pending.is_empty());
}

#[test]
fn strict_wire_contract_rejects_typos_and_unsupported_versions() {
    for (field, bad) in [
        ("/version", json!("corpospec.flow/v2")),
        ("/stocks/0/opening", json!(-1)),
        ("/stocks/0/opening", json!(1.25)),
        (
            "/stocks/0/opening",
            json!({"document":"a/b","pointer":"/x","guess":1}),
        ),
    ] {
        let mut v = line();
        *v.pointer_mut(field).expect("field") = bad;
        assert!(serde_json::from_value::<Flow>(v).is_err());
    }
    let mut v = line();
    v["rules"][0]["command"] = json!("no");
    assert!(serde_json::from_value::<Flow>(v).is_err());
}

#[test]
fn invalid_topology_bounds_or_overflow_fail_the_whole_run() {
    for (field, bad) in [
        ("/stocks/1/id", json!("queue")),
        ("/stocks/1/unit", json!("")),
        ("/scenarios/1/id", json!("standard")),
        ("/rules/0/id", json!("collect")),
        ("/rules/0/inputs/1/stock", json!("queue")),
        ("/rules/0/outputs/0/stock", json!("missing")),
        ("/rules/0/inputs/1/amount", json!(0)),
        ("/rules/0/outputs/0/amount", json!(MAX_AMOUNT)),
        ("/scenarios/0/periods", json!(0)),
        ("/scenarios/0/periods", json!(u32::MAX)),
        ("/scenarios/0/checks/0/min", json!(501)),
        ("/scenarios/1/events/0/period", json!(4)),
        ("/scenarios/1/events/0/add", json!(MAX_AMOUNT)),
        ("/scenarios/1/events/0/stock", json!("absent")),
        ("/rules/0/delay", json!(u32::MAX)),
        ("/stocks/0/opening", json!(MAX_AMOUNT + 1)),
        ("/rules/1/conditions/0", json!({"stock":"hours"})),
        ("/rules", json!([])),
    ] {
        let mut v = line();
        *v.pointer_mut(field).expect("field") = bad;
        assert!(parse(v).run().is_err(), "accepted {field}");
    }
}

#[test]
fn facts_resolve_once_per_distinct_key_and_run_never_substitutes_a_default() {
    let mut v = line();
    let fact = json!({"document":"metrics/snapshots/capacity","pointer":"/value"});
    v["stocks"][1]["opening"] = fact.clone();
    v["scenarios"][1]["events"][0]["add"] = fact;
    let flow = parse(v);
    assert!(flow.run().is_err());
    let mut calls = 0;
    let runs = flow
        .run_with(|key| {
            calls += 1;
            assert_eq!(key.pointer, "/value");
            Ok(0)
        })
        .expect("zero capacity");
    assert_eq!(calls, 1);
    assert_eq!(runs[1].periods[2].balances["queue"], 7);
}

#[test]
fn arithmetic_combines_live_balances_with_snapshot_facts_and_rejects_bad_code() {
    let mut v = line();
    v["stocks"][1]["opening"] =
        json!({"calc":[{"literal":7},{"literal":2},"ceil_div",{"literal":2},"mul"]});
    v["rules"][0]["limit"] = json!({"calc":[{"balance":"queue"},{"literal":2},"floor_div"]});
    v["rules"][1]["outputs"][0]["amount"] = json!({"calc":[{"fact":{"document":"pricing/catalog","pointer":"/price"}},{"literal":4},"exact_div"]});
    let run = parse(v).run_with(|_| Ok(500)).expect("checked program");
    assert_eq!(run[0].periods[0].steps[0].batches, 3);
    assert_eq!(run[0].periods[1].steps[0].batches, 2);
    assert_eq!(run[0].periods[1].balances["cash"], 375);
    for code in [
        json!([]),
        json!(["mul"]),
        json!([{"literal":1},{"literal":2}]),
        json!([{"literal":3},{"literal":2},"exact_div"]),
        json!([{"literal":3},{"literal":0},"ceil_div"]),
        json!([{"literal":3},{"literal":4},"sub"]),
        json!([{"literal":MAX_AMOUNT},{"literal":1},"add"]),
        json!([{"literal":MAX_AMOUNT},{"literal":MAX_AMOUNT},"mul"]),
        json!([{"balance":"absent"}]),
    ] {
        let mut bad = line();
        bad["rules"][0]["limit"] = json!({"calc":code});
        assert!(parse(bad).run().is_err(), "accepted {code}");
    }
    let mut bad = line();
    bad["stocks"][0]["opening"] = json!({"calc":[{"balance":"queue"}]});
    assert!(parse(bad).run().is_err());
}

#[test]
fn preconditions_protect_live_calculations_but_cannot_hide_malformed_code() {
    let mut v = line();
    v["rules"][0]["conditions"] = json!([{"stock":"ready","min":1}]);
    v["rules"][0]["limit"] = json!({"calc":[{"literal":2},{"balance":"ready"},"floor_div"]});
    let runs = parse(v.clone()).run().expect("held rule");
    let step = &runs[0].periods[0].steps[0];
    assert_eq!(step.unmet, ["ready"]);
    assert_eq!(step.limit, 0);
    v["rules"][0]["limit"] = json!({"calc":[{"balance":"ready"},"floor_div"]});
    assert!(parse(v).run().is_err());
}

#[test]
fn budget_accounts_for_work_across_scenarios() {
    let mut v = line();
    v["scenarios"] = json!(
        (0..10)
            .map(|id| json!({"id":id.to_string(),"periods":3660}))
            .collect::<Vec<_>>()
    );
    assert!(matches!(
        parse(v).run(),
        Err(corpospec_ontology::flow::FlowError::Budget)
    ));
}

#[test]
fn stock_references_and_pointer_errors_never_echo_control_characters() {
    for invalid in [
        json!({"document":"other:project/data","pointer":"/x"}),
        json!({"document":"a/b","pointer":"/~3"}),
        json!({"document":"a/b","pointer":"/x\nSECRET"}),
    ] {
        let mut v = line();
        v["stocks"][0]["opening"] = invalid;
        let error = parse(v)
            .run_with(|_| panic!("invalid source reached the resolver"))
            .expect_err("invalid fact");
        assert!(!error.to_string().contains("SECRET"));
    }
    let mut v = line();
    v["rules"][0]["inputs"][0]["stock"] = json!("bad\nSECRET");
    let error = parse(v).run().expect_err("invalid name");
    assert!(!error.to_string().contains("SECRET"));
}
