//! Reconcile explicitly declared monthly revenue components. Do not infer
//! contributors from filenames or include every stream in a company.

use super::{Check, Index, Record, SCALE, add, amount, list, require, text};
use chrono::{Datelike, Months, NaiveDate};
use corpospec_types::foundation::{MAX_EXACT, MAX_SCALE, Money};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

fn month_start(raw: &str) -> Check<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|date| date.day() == 1 && raw.len() == 10 && raw == date.to_string())
        .ok_or("revenue breakdown needs the first calendar day of each month")
}

fn declared(value: &Value, currency: &str) -> Check<i128> {
    let bad = "revenue breakdown needs exact scaled amounts in the statement currency";
    let money = Money::deserialize(value).map_err(|_| bad)?;
    require(
        value.is_object()
            && money.minor.unsigned_abs() <= MAX_EXACT as u64
            && money.scale <= MAX_SCALE
            && money.currency.0 == currency,
        bad,
    )?;
    Ok(i128::from(money.minor) * (SCALE / 10_i128.pow(u32::from(money.scale))))
}

fn check_owner(index: &Index<'_>, stream: &Value, owner: &Value, credits: &[Record<'_>]) -> Check {
    let check = |source: &Value| {
        require(
            std::ptr::eq(index.target(source, "entity_id", "entity")?, owner),
            "revenue breakdown references a stream belonging to another entity",
        )
    };
    if !stream["channel"].is_null() {
        check(index.target(stream, "channel", "channel")?)?;
    }
    if !stream["digital_product"].is_null() {
        let product = index.target(stream, "digital_product", "digital-product")?;
        check(product)?;
        let declarations = list(product, "associated_revenue_streams");
        require(
            declarations.is_empty()
                || declarations.iter().any(|reference| {
                    reference
                        .as_str()
                        .and_then(|id| index.lookup(id, "revenue-stream").ok())
                        .is_some_and(|resolved| std::ptr::eq(resolved, stream))
                }),
            "product and revenue stream links disagree",
        )?;
    }
    // The channel earns the sponsorship. Its sponsor is the counterparty.
    if !stream["sponsorship"].is_null() {
        let deal = index.target(stream, "sponsorship", "sponsorship")?;
        check(index.target(deal, "channel", "channel")?)?;
        require(
            deal["associated_revenue_stream"].is_null()
                || std::ptr::eq(
                    index.target(deal, "associated_revenue_stream", "revenue-stream")?,
                    stream,
                ),
            "sponsorship and revenue stream links disagree",
        )?;
    }
    // Both product and sponsorship links may be declared on just one side.
    for credit in credits {
        let field = if credit.slug == "sponsorship" {
            "sponsorship"
        } else {
            "digital_product"
        };
        require(
            stream[field].is_null()
                || std::ptr::eq(index.target(stream, field, credit.slug)?, credit.value),
            "revenue breakdown and credited source disagree",
        )?;
        check(if credit.slug == "sponsorship" {
            index.target(credit.value, "channel", "channel")?
        } else {
            credit.value
        })?;
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Streams<'a> {
    // Read each referenced history once, even across many monthly statements.
    history: BTreeMap<&'a str, BTreeMap<&'a str, &'a Value>>,
    owners: BTreeMap<(&'a str, &'a str), &'a Value>,
    credits: BTreeMap<&'a str, Vec<Record<'a>>>,
}

impl<'a> Streams<'a> {
    pub(super) fn new(index: &Index<'a>, records: &[Record<'a>]) -> Self {
        let mut streams = Self::default();
        for &r in records {
            let sources = match r.slug {
                "digital-product" => list(r.value, "associated_revenue_streams"),
                "sponsorship" => std::slice::from_ref(&r.value["associated_revenue_stream"]),
                _ => continue,
            };
            for name in sources.iter().filter_map(Value::as_str) {
                if let Ok(stream) = index.lookup(name, "revenue-stream") {
                    streams
                        .credits
                        .entry(text(stream, "id"))
                        .or_default()
                        .push(r);
                }
            }
        }
        streams
    }

    fn observation(&mut self, stream: &'a Value, month: &str) -> Check<&'a Value> {
        let rows = match self.history.entry(text(stream, "id")) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let mut history = BTreeMap::new();
                for row in list(stream, "monthly_amounts") {
                    let day = text(row, "month");
                    month_start(day)?;
                    require(
                        history.insert(day, &row["amount"]).is_none(),
                        "duplicate month in a revenue breakdown source stream",
                    )?;
                }
                entry.insert(history)
            }
        };
        rows.get(month)
            .copied()
            .ok_or("revenue breakdown stream lacks the statement month")
    }

    pub(super) fn check(&mut self, index: &Index<'a>, model: &'a Value) -> Check {
        if model["revenue_breakdown"].is_null() {
            return Ok(());
        }
        let lines = list(model, "revenue_breakdown");
        require(
            !lines.is_empty(),
            "revenue breakdown requires at least one stream",
        )?;
        let period = &model["period"];
        let month = text(period, "start");
        let last = month_start(month)?
            .checked_add_months(Months::new(1))
            .and_then(|next| next.pred_opt());
        require(
            period["type"] == "duration"
                && last.is_some_and(|date| text(period, "end") == date.to_string()),
            "revenue breakdown requires one complete calendar month",
        )?;
        let owner = index.target(model, "entity", "entity")?;
        let currency = text(model, "currency");
        let mut seen = BTreeSet::new();
        let mut total = 0;
        for line in lines {
            let stream = index.target(line, "stream", "revenue-stream")?;
            let id = text(stream, "id");
            index.lookup(id, "revenue-stream")?;
            require(
                seen.insert(id),
                "include each revenue stream only once per breakdown",
            )?;
            let credits = self.credits.get(id).map(Vec::as_slice).unwrap_or_default();
            check_owner(index, stream, owner, credits)?;
            // Unlinked merchandise has no independent owner field. Multiple
            // disclosures by one entity may coexist, but two entities cannot
            // both claim the same stream's full monthly amount.
            let claimant = self.owners.entry((id, month)).or_insert(owner);
            require(
                std::ptr::eq(*claimant, owner),
                "one stream month cannot be claimed by multiple entities",
            )?;
            let source = self.observation(stream, month)?;
            require(
                stream["currency"] == currency && source["currency"] == currency,
                "revenue breakdown stream and observation must use the statement currency",
            )?;
            let line_amount = declared(&line["amount"], currency)?;
            require(
                line_amount == amount(&source["amount"])?,
                "revenue breakdown line must equal the stream's full monthly amount",
            )?;
            total = add(total, line_amount)?;
        }
        require(
            total >= 0 && total == amount(&model["income_statement"]["revenue"])?,
            "revenue breakdown must equal income_statement.revenue",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Record, validate};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    type Books = BTreeMap<&'static str, Value>;
    const MODEL: &str = "financials/actuals/2028-02.yaml";
    const PRODUCT: &str = "creator/digital-products/course.yaml";
    const CHANNEL: &str = "creator/channels/main.yaml";
    const SPONSORSHIP: &str = "creator/sponsorships/offer.yaml";
    const ADS: &str = "creator/revenue-streams/ad.yaml";
    const SHOP: &str = "creator/revenue-streams/shop.yaml";

    fn month() -> Books {
        Books::from([
            ("entity/company.yaml", json!({"id":"entity/owner"})),
            ("entity/company-other.yaml", json!({"id":"entity/other"})),
            (
                CHANNEL,
                json!({"id":"creator/channels/main","entity_id":"entity/owner"}),
            ),
            (
                PRODUCT,
                json!({"id":"creator/digital-products/course","entity_id":"entity/company"}),
            ),
            (
                SPONSORSHIP,
                json!({"id":"creator/sponsorships/offer","channel":"creator/channels/main"}),
            ),
            (
                ADS,
                json!({
                    "id":"creator/revenue-streams/ad-sales", "currency":"USD",
                    "channel":"creator/channels/main",
                    "monthly_amounts":[
                        {"month":"2028-01-01","amount":{"amount":100,"currency":"USD"}},
                        {"month":"2028-02-01","amount":{"amount":0.1,"currency":"USD"}},
                        {"month":"2028-03-01","amount":{"amount":50,"currency":"USD"}}
                    ]
                }),
            ),
            (
                SHOP,
                json!({
                    "id":"creator/revenue-streams/shop", "currency":"USD",
                    "monthly_amounts":[{"month":"2028-02-01","amount":{"amount":0.2,"currency":"USD"}}]
                }),
            ),
            (
                MODEL,
                json!({
                    "id":"financials/actuals/2028-02","entity":"entity/company","currency":"USD",
                    "period":{"type":"duration","start":"2028-02-01","end":"2028-02-29"},
                    "income_statement":{"revenue":0.3},
                    "revenue_breakdown":[
                        {"stream":"creator/revenue-streams/ad","amount":{"minor":10,"currency":"USD","scale":2}},
                        {"stream":"creator/revenue-streams/shop","amount":{"minor":2,"currency":"USD","scale":1}}
                    ]
                }),
            ),
        ])
    }

    fn errors(books: &Books) -> Vec<String> {
        let records = books
            .iter()
            .map(|(path, value)| Record {
                slug: crate::schemas::schema_for_path(path).unwrap(),
                path,
                value,
            })
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    fn change(books: &mut Books, file: &str, pointer: &str, value: Value) {
        *books.get_mut(file).unwrap().pointer_mut(pointer).unwrap() = value;
    }

    #[test]
    fn exact_decimal_sum_accepts_aliases_other_months_and_ownerless_merchandise() {
        let mut books = month();
        assert_eq!(errors(&books), Vec::<String>::new());
        for (minor, observed, total) in [(0, 0.0, 0.1), (-1, -0.1, 0.0)] {
            change(
                &mut books,
                SHOP,
                "/monthly_amounts/0/amount/amount",
                json!(observed),
            );
            change(
                &mut books,
                MODEL,
                "/revenue_breakdown/1/amount/minor",
                json!(minor),
            );
            change(&mut books, MODEL, "/income_statement/revenue", json!(total));
            assert_eq!(errors(&books), Vec::<String>::new());
        }
        let model = books.get_mut(MODEL).unwrap().as_object_mut().unwrap();
        model.remove("revenue_breakdown");
        model.remove("income_statement");
        model.insert(
            "period".into(),
            json!({"type":"instant","start":"2028-02-15"}),
        );
        assert_eq!(errors(&books), Vec::<String>::new());
    }

    #[test]
    fn requires_a_complete_calendar_month_and_a_single_observation_for_each_stream() {
        for (file, pointer, value) in [
            (MODEL, "/period/type", json!("instant")),
            (MODEL, "/period/start", json!("2028-02-02")),
            (MODEL, "/period/end", json!("2028-02-28")),
            (MODEL, "/period/end", json!("2028-03-01")),
            (MODEL, "/period/end", Value::Null),
            (MODEL, "/income_statement", Value::Null),
            (MODEL, "/revenue_breakdown", json!([])),
            (
                MODEL,
                "/revenue_breakdown/0/stream",
                json!("creator/revenue-streams/missing"),
            ),
            (
                MODEL,
                "/revenue_breakdown/0/stream",
                json!("creator/channels/main"),
            ),
            (ADS, "/monthly_amounts/1/month", json!("2027-02-01")),
            (ADS, "/monthly_amounts/1/month", json!("2028-02-02")),
            (ADS, "/monthly_amounts", json!([])),
        ] {
            let mut books = month();
            change(&mut books, file, pointer, value);
            assert!(!errors(&books).is_empty(), "accepted {file} {pointer}");
        }
        let mut books = month();
        let rows = books.get_mut(ADS).unwrap()["monthly_amounts"]
            .as_array_mut()
            .unwrap();
        rows.push(rows[1].clone());
        assert!(!errors(&books).is_empty());
    }

    #[test]
    fn aliases_cannot_double_count_even_if_the_declared_total_matches() {
        let mut books = month();
        let model = books.get_mut(MODEL).unwrap();
        let mut extra = model["revenue_breakdown"][0].clone();
        extra["stream"] = json!("creator/revenue-streams/ad-sales");
        model["revenue_breakdown"]
            .as_array_mut()
            .unwrap()
            .push(extra);
        model["income_statement"]["revenue"] = json!(0.4);
        assert!(errors(&books).iter().any(|e| e.contains("once")));
    }

    #[test]
    fn rejects_wrong_currencies_bad_scales_and_compensating_differences() {
        for (file, pointer, value) in [
            (MODEL, "/currency", json!("EUR")),
            (ADS, "/currency", json!("EUR")),
            (ADS, "/monthly_amounts/1/amount/currency", json!("EUR")),
            (MODEL, "/revenue_breakdown/0/amount/currency", json!("EUR")),
            (MODEL, "/revenue_breakdown/0/amount/scale", json!(10)),
            (MODEL, "/revenue_breakdown/0/amount/minor", json!(10.0)),
            (MODEL, "/income_statement/revenue", json!(0.300000001)),
            (ADS, "/monthly_amounts/1/amount/amount", json!(0.1000000001)),
        ] {
            let mut books = month();
            change(&mut books, file, pointer, value);
            assert!(!errors(&books).is_empty(), "accepted {file} {pointer}");
        }
        let mut books = month();
        change(
            &mut books,
            ADS,
            "/monthly_amounts/1/amount/amount",
            json!(0.11),
        );
        change(
            &mut books,
            SHOP,
            "/monthly_amounts/0/amount/amount",
            json!(0.19),
        );
        assert!(!errors(&books).is_empty());
    }

    #[test]
    fn checks_all_owner_links_including_sponsorship_channel() {
        for (key, target, owner) in [
            (
                "digital_product",
                "creator/digital-products/course",
                PRODUCT,
            ),
            ("channel", "creator/channels/main", CHANNEL),
            ("sponsorship", "creator/sponsorships/offer", CHANNEL),
        ] {
            let mut books = month();
            books
                .get_mut(ADS)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove("channel");
            books.get_mut(SHOP).unwrap()[key] = json!(target);
            assert_eq!(errors(&books), Vec::<String>::new());
            change(&mut books, owner, "/entity_id", json!("entity/other"));
            assert!(!errors(&books).is_empty(), "accepted a foreign {key}");
        }
    }

    #[test]
    fn matching_owner_cannot_hide_crossed_stream_links() {
        for (field, source, inverse, other) in [
            (
                "sponsorship",
                SPONSORSHIP,
                "associated_revenue_stream",
                "creator/sponsorships/other.yaml",
            ),
            (
                "digital_product",
                PRODUCT,
                "associated_revenue_streams",
                "creator/digital-products/other.yaml",
            ),
        ] {
            let mut books = month();
            books.get_mut(ADS).unwrap()[field] = json!(source.trim_end_matches(".yaml"));
            let reference = |s: &str| {
                if field == "sponsorship" {
                    json!(s)
                } else {
                    json!([s])
                }
            };
            books.get_mut(source).unwrap()[inverse] = reference("creator/revenue-streams/ad");
            assert!(errors(&books).is_empty());
            books.get_mut(source).unwrap()[inverse] = reference("creator/revenue-streams/shop");
            assert!(!errors(&books).is_empty());
            books.get_mut(source).unwrap()[inverse] = Value::Null;
            let mut other_doc = books[source].clone();
            other_doc["id"] = json!(other.trim_end_matches(".yaml"));
            other_doc[inverse] = reference("creator/revenue-streams/ad-sales");
            books.insert(other, other_doc);
            assert!(!errors(&books).is_empty());
        }
    }

    #[test]
    fn one_sided_product_and_sponsorship_credits_carry_owner_constraints() {
        let mut books = month();
        books.get_mut(PRODUCT).unwrap()["associated_revenue_streams"] =
            json!(["creator/revenue-streams/ad-sales"]);
        books.get_mut(SPONSORSHIP).unwrap()["associated_revenue_stream"] =
            json!("creator/revenue-streams/shop");
        books
            .get_mut(ADS)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("channel");
        assert_eq!(errors(&books), Vec::<String>::new());
        for owner in [PRODUCT, CHANNEL] {
            let mut changed = books.clone();
            change(&mut changed, owner, "/entity_id", json!("entity/other"));
            assert!(
                !errors(&changed).is_empty(),
                "accepted a foreign credit from {owner}"
            );
        }
    }

    #[test]
    fn two_entities_cannot_claim_the_same_unlinked_stream_month() {
        let mut books = month();
        let mut forecast = books[MODEL].clone();
        forecast["id"] = json!("financials/forecasts/2028-02");
        forecast["entity"] = json!("entity/owner");
        forecast["income_statement"]["revenue"] = json!(0.2);
        forecast["revenue_breakdown"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        let key = "financials/forecasts/2028-02.yaml";
        books.insert(key, forecast);
        assert_eq!(errors(&books), Vec::<String>::new());
        change(&mut books, key, "/entity", json!("entity/other"));
        assert!(
            errors(&books)
                .iter()
                .any(|e| e.contains("multiple entities"))
        );
    }
}
