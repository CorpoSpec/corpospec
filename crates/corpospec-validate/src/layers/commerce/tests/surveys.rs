use super::*;

const SURVEY: &str = "people/engagement/pulse";

fn review(survey: &Value, reading: &Value, calculation: &Value) -> Vec<String> {
    let entity = json!({"id":"entity/office"});
    let definition =
        json!({"id":"metrics/definitions/rate","unit":"percentage","calculation":calculation});
    let records = [
        Record {
            slug: "entity",
            path: "entity/company.yaml",
            value: &entity,
        },
        Record {
            slug: "metric",
            path: "metrics/definitions/rate.yaml",
            value: &definition,
        },
        Record {
            slug: "engagement-survey",
            path: "people/engagement/pulse.yaml",
            value: survey,
        },
        Record {
            slug: "metric-observation",
            path: "metrics/observations/pulse.yaml",
            value: reading,
        },
    ];
    let mut errors = vec![];
    check_observations(&records, &Index::new(&records), &mut errors);
    errors
}

#[test]
fn survey_response_rates_require_one_closed_sufficiently_large_survey() {
    let survey = json!({"id":"people/engagement/january","entity":"entity/office","status":"analysed",
        "open_at":"2026-01-26","close_at":"2026-01-30","retention_until":"2028-01-30",
        "population_size":38,"response_count":30,"anonymity_floor":5,"cohort_results":[]});
    let reading = json!({"id":"metrics/observations/pulse","entity":"entity/company","metric":"metrics/definitions/rate",
        "start":"2026-01-26","end":"2026-01-30","recorded_on":"2026-01-31","evidence":[SURVEY],
        "calculation":"survey_response_rate","value":{"unit":"percentage","units":7895,"scale":2}});
    let calc = &reading["calculation"];
    assert_eq!(review(&survey, &reading, calc), Vec::<String>::new());
    for (key, bad) in [
        ("open_at", json!("2026-01-25")),
        ("close_at", json!("2026-01-31")),
        ("status", json!("open")),
        ("status", json!("draft")),
        ("entity", json!("entity/other")),
        ("anonymity_floor", json!(31)),
        ("retention_until", json!("2026-01-30")),
        ("population_size", json!(0)),
        ("population_size", json!(29)),
        ("response_count", json!(29)),
        (
            "cohort_results",
            json!([{"cohort":"onsite","size":7,"response_count":3,"question_rollups":[]}]),
        ),
        (
            "cohort_results",
            // The aggregate still rounds to 78.95%, but 15 outside responses
            // cannot come from the remaining 14 invitees.
            json!([{"cohort":"onsite","size":24,"response_count":15,"question_rollups":[]}]),
        ),
    ] {
        let mut v = survey.clone();
        v[key] = bad;
        assert!(!review(&v, &reading, calc).is_empty(), "{key}");
    }
    for (key, bad) in [
        ("recorded_on", json!("2026-01-29")),
        ("dimensions", json!([{"name":"cohort","value":"floor"}])),
        ("calculation", Value::Null),
        ("evidence", json!([])),
        ("evidence", json!([SURVEY, "people/engagement/january"])),
        ("evidence", json!(["metrics/definitions/rate"])),
        ("value", json!({"unit":"percentage","units":7894,"scale":2})),
        ("value", json!({"unit":"percentage","units":79,"scale":2})),
    ] {
        let mut v = reading.clone();
        v[key] = bad;
        assert!(!review(&survey, &v, &v["calculation"]).is_empty(), "{key}");
    }
    let mut tie = survey;
    tie["response_count"] = json!(5);
    tie["population_size"] = json!(40);
    tie["status"] = json!("closed");
    let mut integer = reading;
    integer["value"] = json!({"unit":"percentage","units":13,"scale":0});
    assert!(review(&tie, &integer, &integer["calculation"]).is_empty());
}
