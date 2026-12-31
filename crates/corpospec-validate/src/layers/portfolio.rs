//! Commercial and product evidence across a portfolio. Resolve relationships
//! by registered identity, including paths that differ from the declared id.
use super::{commerce::decimal, foundation::Record, organization::Index};
use chrono::NaiveDate;
use corpospec_types::product_identifier::{IdentifierKind, ProductIdentifier};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Check = Result<(), &'static str>;

fn require(ok: bool, why: &'static str) -> Check {
    if ok { Ok(()) } else { Err(why) }
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn populated(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.chars().any(char::is_control)
}
fn dated(v: &Value, start: &str, end: &str) -> bool {
    v[start]
        .as_str()
        .zip(v[end].as_str())
        .is_none_or(|(first, last)| first <= last)
}
fn unique(values: &[Value]) -> bool {
    let mut keys = BTreeSet::new();
    values
        .iter()
        .all(|v| v.as_str().is_some_and(|s| populated(s) && keys.insert(s)))
}

fn server<'a>(v: &'a Value, index: &Index<'a>) -> Check {
    let mut names = BTreeSet::new();
    let audit = &v["audit_logging"];
    require(
        populated(text(v, "name"))
            && populated(text(v, "version"))
            && populated(text(&v["deployment"], "protocol")),
        "supply the server name, version and transport",
    )?;
    require(
        unique(list(audit, "fields_logged")),
        "list each audit field once",
    )?;
    for key in ["port", "metrics_port"] {
        let parent = if key == "port" {
            &v["deployment"]
        } else {
            &v["observability"]
        };
        require(parent[key] != 0, "use a positive port number")?;
    }
    let limits = &v["rate_limits"];
    require(
        limits["default_rpm"] != 0 && limits["burst_multiplier"] != 0,
        "use positive rate limits",
    )?;
    for reference in list(v, "tools") {
        let t = index
            .by_ref(reference, "mcp-tool")
            .ok_or("register each listed tool locally")?;
        require(
            index.canonical(t, "server") == text(v, "id"),
            "listed tool belongs to a different server",
        )?;
        require(
            v["status"] != "production" || t["status"] != "removed",
            "remove archived tools from the production server's registration",
        )?;
        require(
            names.insert(text(t, "name")),
            "expose each tool name only once per server",
        )?;
        require(
            audit["all_tool_calls"] != true || t["audit_logged"] == true,
            "tool logging contradicts the server audit policy",
        )?;
    }
    Ok(())
}

// Before 0.20 a tool's server could only be an opaque artefact. Keep that
// interpretation for old inventories without any registered servers.
fn legacy_tools(records: &[Record<'_>]) -> bool {
    !records.iter().any(|r| r.slug == "mcp-server")
        && records
            .iter()
            .find(|r| r.slug == "manifest")
            .is_some_and(|r| {
                text(r.value, "corpospec_version")
                    .trim_start_matches('v')
                    .strip_prefix("0.")
                    .and_then(|s| s.split_once('.'))
                    .and_then(|(minor, _)| minor.parse::<u32>().ok())
                    .is_some_and(|minor| minor < 20)
            })
}

fn tool<'a>(v: &'a Value, index: &Index<'a>, legacy: bool) -> Check {
    if let Some(parent) = index.target(v, "server", "mcp-server") {
        require(
            v["status"] == "removed"
                || list(parent, "tools")
                    .iter()
                    .any(|reference| index.identity(reference) == text(v, "id")),
            "server does not list this tool",
        )?;
    } else {
        // Mixed entity and artefact references still use Layer 3's canonical
        // PathRef shape. An explicit evidence pointer is not a registration.
        require(
            legacy || text(v, "server").starts_with("evidence/"),
            "link a registered MCP server or use an external reference under evidence/",
        )?;
    }
    let effects = list(v, "side_effects");
    require(
        populated(text(v, "name")) && v["max_runtime_seconds"].as_i64().is_some_and(|n| n > 0),
        "provide a tool name and positive runtime limit",
    )?;
    require(
        !effects.is_empty() && unique(effects) && unique(list(v, "required_permissions")),
        "declare side effects and avoid duplicate effects or permissions",
    )?;
    require(
        !effects.iter().any(|e| e == "read_only")
            || !effects.iter().any(|e| {
                matches!(
                    e.as_str(),
                    Some(
                        "mutating" | "mutating_idempotent" | "irreversible" | "sends_communication"
                    )
                )
            }),
        "a read-only tool cannot also perform writes",
    )?;
    require(
        v["min_confidence"]
            .as_f64()
            .is_none_or(|c| (0.0..=1.0).contains(&c))
            && (v["human_in_loop"] != "conditional_approve" || v["min_confidence"].is_number()),
        "conditional approval needs a confidence threshold from zero to one",
    )?;
    require(
        dated(v, "created_at", "deprecated_on"),
        "deprecation precedes tool creation",
    )?;
    require(
        !matches!(text(v, "risk_tier"), "high" | "unacceptable") || v["audit_logged"] == true,
        "this risk tier requires invocation logging",
    )
}

fn health<'a>(v: &'a Value, index: &Index<'a>) -> Check {
    const SCALE: i128 = 1_000_000_000;
    let score = |n: &Value| {
        decimal(n, SCALE)
            .filter(|x| (0..=100 * SCALE).contains(x))
            .ok_or("scores must be between zero and 100 with at most nine decimal places")
    };
    let mut weights = 0;
    let mut composite = 0;
    let mut seen = BTreeSet::new();
    for row in list(v, "components") {
        let key = text(row, "key");
        require(
            populated(key) && seen.insert(key),
            "provide distinct health component keys",
        )?;
        let w = decimal(&row["weight"], SCALE)
            .filter(|w| (0..=SCALE).contains(w))
            .ok_or("component weight outside zero to one")?;
        weights += w;
        require(weights <= SCALE, "component weights exceed one")?;
        composite += w * score(&row["score"])?;
    }
    require(
        weights == SCALE && composite == score(&v["composite_score"])? * SCALE,
        "component weights must sum to one and reproduce the composite score",
    )?;
    let date = |field| {
        text(v, field)
            .parse::<NaiveDate>()
            .map_err(|_| "invalid health snapshot date")
    };
    let captured = date("captured_at")?;
    require(
        v["days_to_renewal"] == (date("renewal_date")? - captured).num_days(),
        "renewal interval disagrees with the dates",
    )?;
    let mut previous = BTreeSet::new();
    for reference in list(v, "trend_snapshots") {
        let before = index
            .by_ref(reference, "customer-health")
            .ok_or("missing prior health snapshot")?;
        require(
            index.canonical(before, "customer") == index.canonical(v, "customer")
                && text(before, "captured_at") < text(v, "captured_at")
                && previous.insert(index.identity(reference)),
            "trend requires distinct earlier snapshots for this customer",
        )?;
    }
    Ok(())
}

fn lead<'a>(v: &'a Value, index: &Index<'a>) -> Check {
    require(
        dated(v, "created_at", "last_contacted_at")
            && v["qualification_score"]
                .as_f64()
                .is_none_or(|n| (0.0..=100.0).contains(&n)),
        "check lead chronology and qualification score",
    )?;
    require(
        (v["stage"] == "disqualified") == v["disqualification_reason"].is_string(),
        "record the reason only for a disqualified lead",
    )?;
    require(
        (v["stage"] == "converted") == v["converted_opportunity"].is_string(),
        "link converted leads to their opportunity",
    )?;
    if v["stage"] == "converted" {
        let deal = index
            .target(v, "converted_opportunity", "opportunity")
            .ok_or("the converted opportunity must exist")?;
        require(
            text(deal, "created_at") >= text(v, "created_at"),
            "opportunity predates the lead",
        )?;
    }
    Ok(())
}

fn content(v: &Value) -> Check {
    let p = &v["performance"];
    require(
        [
            "views",
            "unique_visitors",
            "conversions",
            "social_shares",
            "avg_dwell_seconds",
            "backlinks",
        ]
        .iter()
        .all(|k| p[k].as_f64().is_some_and(|n| n >= 0.0)),
        "negative publication totals",
    )?;
    require(
        !matches!(text(v, "status"), "published" | "updated") || v["published_on"].is_string(),
        "supply the publication date",
    )?;
    require(
        dated(v, "published_on", "last_updated_on"),
        "update predates publication",
    )?;
    let channels = list(v, "secondary_channels");
    require(
        unique(channels) && !channels.contains(&v["primary_channel"]),
        "list each publication channel once",
    )
}

fn brand<'a>(v: &'a Value, index: &Index<'a>) -> Check {
    require(
        dated(v, "activated", "retired"),
        "brand retirement precedes activation",
    )?;
    let mut cursor = v;
    let mut visited = BTreeSet::new();
    while cursor["parent_brand_id"].is_string() {
        require(
            visited.insert(text(cursor, "id")),
            "cycle in parent brand references",
        )?;
        cursor = index
            .target(cursor, "parent_brand_id", "brand-portfolio")
            .ok_or("missing parent brand")?;
    }
    Ok(())
}

fn identifier(v: &Value) -> Result<ProductIdentifier, &'static str> {
    let id = serde_json::from_value::<ProductIdentifier>(v.clone())
        .map_err(|_| "invalid product identifier")?;
    require(
        populated(&id.value) && id.looks_valid() && dated(v, "valid_from", "valid_to"),
        "check identifier format and validity dates",
    )?;
    if id.kind.is_gtin() {
        let sum: usize = id
            .value
            .bytes()
            .rev()
            .enumerate()
            .map(|(i, b)| usize::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 })
            .sum();
        require(
            sum.is_multiple_of(10),
            "trade item check digit does not match",
        )?;
    }
    Ok(id)
}

// GTINs share a namespace across their padded, UPC and EAN forms. A SKU
// instead belongs to its issuing catalogue. A legacy code with no product
// cannot establish a competing claim.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Code<'a> {
    Gtin(String),
    Sku(&'a str, String),
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct CodeClaim<'a> {
    key: Code<'a>,
    first: &'a str,
    last: &'a str,
    product: &'a str,
    path: &'a str,
}

fn code_claim<'a>(
    r: &Record<'a>,
    index: &Index<'a>,
    id: ProductIdentifier,
) -> Option<CodeClaim<'a>> {
    let v = r.value;
    let product = index.canonical(v, "product");
    if product.is_empty() {
        return None;
    }
    let key = match id.kind {
        IdentifierKind::Sku => Code::Sku(text(v, "issued_by").trim(), id.value),
        kind if kind.is_gtin() => Code::Gtin(format!("{:0>14}", id.value)),
        _ => return None,
    };
    Some(CodeClaim {
        key,
        first: text(v, "valid_from"),
        last: v["valid_to"].as_str().unwrap_or("9999-12-31"),
        product,
        path: r.path,
    })
}

fn check_claims(claims: &mut [CodeClaim<'_>], errors: &mut Vec<String>) {
    claims.sort_unstable();
    for group in claims.chunk_by(|a, b| a.key == b.key) {
        // Keep the longest open interval even if the same product also
        // carries a short-lived alias. Retirement is an inclusive last day.
        let mut open = &group[0];
        for claim in &group[1..] {
            if claim.first <= open.last && claim.product != open.product {
                errors.push(format!(
                    "Layer 4: {} and {} assign the same code to different products in overlapping periods.",
                    open.path, claim.path
                ));
            }
            if claim.last > open.last {
                open = claim;
            }
        }
    }
}

fn localization(v: &Value) -> Check {
    let mut languages = BTreeSet::new();
    for row in list(v, "locales") {
        let code = text(row, "code");
        require(
            populated(code) && languages.insert(code.to_ascii_lowercase()),
            "duplicate or empty locale code",
        )?;
        require(
            row["completeness_pct"]
                .as_f64()
                .is_none_or(|n| (0.0..=100.0).contains(&n)),
            "completeness must be between zero and 100",
        )?;
    }
    require(
        languages.is_empty()
            || languages.contains(&text(v, "default_language").to_ascii_lowercase()),
        "default language is absent from the locale matrix",
    )
}

#[derive(Default)]
struct Configurations<'a> {
    sole_product: &'a str,
    flags: BTreeMap<(&'a str, &'a str), &'a Value>,
}

impl<'a> Configurations<'a> {
    fn product(&self, v: &'a Value, index: &Index<'a>) -> &'a str {
        if v["product"].is_null() {
            self.sole_product
        } else {
            index.canonical(v, "product")
        }
    }

    fn collect(records: &[Record<'a>], index: &Index<'a>, errors: &mut Vec<String>) -> Self {
        let mut products = records.iter().filter(|r| r.slug == "product");
        let sole_product = match (products.next(), products.next()) {
            (Some(one), None) => text(one.value, "id"),
            _ => "",
        };
        let mut catalog = Self {
            sole_product,
            ..Self::default()
        };
        let mut scopes = BTreeMap::<_, BTreeSet<_>>::new();
        for r in records {
            if !matches!(
                r.slug,
                "product-localization"
                    | "product-lifecycle"
                    | "product-feature-flags"
                    | "product-platform-config"
                    | "feature-matrix"
                    | "product-aso"
            ) {
                continue;
            }
            if r.path.matches('/').count() > 1 && r.value["product"].is_null() {
                errors.push(format!(
                    "Layer 4: {} identify the product in a per-product collection.",
                    r.path
                ));
                continue;
            }
            let product = catalog.product(r.value, index);
            let seen = scopes.entry(r.slug).or_default();
            if (product.is_empty() && !seen.is_empty()) || seen.contains("") {
                errors.push(format!(
                    "Layer 4: {} specify the product on every configuration of this kind when using a collection.", r.path
                ));
            } else if !seen.insert(product) {
                errors.push(format!(
                    "Layer 4: {} duplicate configuration for the same product.",
                    r.path
                ));
            }
            if r.slug == "product-feature-flags" {
                for flag in list(r.value, "flags") {
                    catalog.flags.insert((product, text(flag, "name")), flag);
                }
            }
        }
        catalog
    }
}

fn operational_flag(v: &Value) -> Check {
    require(
        populated(text(v, "key")) && dated(v, "created_at", "expires_at"),
        "supply a flag key and check creation and expiry dates",
    )?;
    require(
        std::iter::once(v)
            .chain(list(v, "targeting_rules"))
            .all(|rule| {
                rule["rollout_pct"]
                    .as_f64()
                    .is_none_or(|n| (0.0..=100.0).contains(&n))
            }),
        "flag and targeting rollouts must be between zero and 100 percent",
    )
}

fn compatible(a: &Value, b: &Value) -> bool {
    a.is_null()
        || b.is_null()
        || (a.is_boolean() == b.is_boolean() && a.is_number() == b.is_number())
}

fn lifecycle<'a>(v: &'a Value, index: &Index<'a>, catalog: &Configurations<'a>) -> Check {
    let product = catalog.product(v, index);
    let mut last = "";
    for event in list(v, "milestones") {
        let at = text(event, "date");
        require(at >= last, "order milestones by date")?;
        last = at;
        let mut flags = BTreeSet::new();
        for change in list(event, "flag_flips") {
            require(
                flags.insert(index.identity(&change["flag"])),
                "duplicate flag change in one milestone",
            )?;
            if let Some(flag) = index.target(change, "flag", "feature-flag") {
                let owner = index.canonical(flag, "product");
                require(
                    text(flag, "created_at") <= at
                        && (product.is_empty() || owner.is_empty() || product == owner),
                    "flag belongs to a different product or did not yet exist",
                )?;
                if let Some(entry) = catalog.flags.get(&(owner, text(flag, "key"))) {
                    let target = &change["to_value"];
                    let current = &entry["current_value"];
                    require(
                        compatible(target, &entry["default_value"]) && compatible(target, current),
                        "use the registered flag type for the milestone",
                    )?;
                    // A snapshot on another day may reflect a later change.
                    require(
                        text(entry, "effective_date") != at
                            || target == current
                            || target
                                .as_f64()
                                .zip(current.as_f64())
                                .is_some_and(|(a, b)| a == b),
                        "the milestone conflicts with the flag value effective that day",
                    )?;
                }
            }
        }
        let mut integrations = BTreeSet::new();
        require(
            list(event, "integration_toggles")
                .iter()
                .all(|change| integrations.insert(index.identity(&change["integration"]))),
            "duplicate integration change in one milestone",
        )?;
    }
    Ok(())
}

fn flags(v: &Value) -> Check {
    let mut names = BTreeSet::new();
    for flag in list(v, "flags") {
        require(
            populated(text(flag, "name")) && names.insert(text(flag, "name")),
            "duplicate or empty feature flag name",
        )?;
        require(
            compatible(&flag["default_value"], &flag["current_value"]),
            "default and current flag values have different types",
        )?;
    }
    Ok(())
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    let catalog = Configurations::collect(records, &index, errors);
    let legacy = legacy_tools(records);
    let mut claims = Vec::new();
    for r in records {
        let v = r.value;
        let result = match r.slug {
            "customer-health" => health(v, &index),
            "lead" => lead(v, &index),
            "content-asset" => content(v),
            "brand-portfolio" => brand(v, &index),
            "mcp-server" => server(v, &index),
            "mcp-tool" => tool(v, &index, legacy),
            "product-identifier" => {
                identifier(v).map(|id| claims.extend(code_claim(r, &index, id)))
            }
            "product-localization" => localization(v),
            "product-lifecycle" => lifecycle(v, &index, &catalog),
            "feature-flag" => operational_flag(v),
            "product-feature-flags" => flags(v),
            _ => continue,
        };
        if let Err(why) = result {
            errors.push(format!("Layer 4: {} {why}.", r.path));
        }
    }
    check_claims(&mut claims, errors);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    type Row = (&'static str, &'static str, Value);

    fn errors(rows: &[Row]) -> Vec<String> {
        let records = rows
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    #[test]
    fn partial_dates_do_not_invent_a_missing_start() {
        let mut asset = json!({
            "status":"scheduled","scheduled_for":"2026-03-16","last_updated_on":"2026-03-10",
            "performance":{"views":0,"unique_visitors":0,"conversions":0,"social_shares":0,
                           "avg_dwell_seconds":0,"backlinks":0}
        });
        assert!(content(&asset).is_ok());
        asset["status"] = json!("published");
        assert!(content(&asset).is_err());
        asset["published_on"] = json!("2026-03-15");
        assert!(content(&asset).is_err());
        asset["published_on"] = json!("2026-03-10");
        assert!(content(&asset).is_ok());
        let mut code = json!({"kind":"sku","value":"A","valid_to":"2026-03-15"});
        assert!(identifier(&code).is_ok());
        code["valid_from"] = json!("2026-03-16");
        assert!(identifier(&code).is_err());
    }

    #[test]
    fn unscoped_singleton_does_not_override_a_product_plan() {
        let mut rows = vec![("product-lifecycle", "product/lifecycle.yaml", json!({}))];
        assert!(errors(&rows).is_empty());
        rows.push((
            "product",
            "product/overview.yaml",
            json!({"id":"product/a"}),
        ));
        assert!(errors(&rows).is_empty());
        rows.push((
            "product-lifecycle",
            "product/lifecycle/a.yaml",
            json!({"product":"product/overview"}),
        ));
        assert!(!errors(&rows).is_empty());
        rows.push(("product", "product/b.yaml", json!({"id":"product/b"})));
        rows.reverse();
        assert!(!errors(&rows).is_empty());
        rows[3].2["product"] = json!("product/b");
        assert!(errors(&rows).is_empty());
        rows[3].2["product"] = json!("product/a");
        assert!(!errors(&rows).is_empty());
    }

    #[test]
    fn trade_codes_cannot_identify_two_products_at_the_same_time() {
        let mut rows = [
            (
                "product",
                "product/overview.yaml",
                json!({"id":"product/a"}),
            ),
            (
                "product-identifier",
                "product/identifiers/a.yaml",
                json!({
                    "product":"product/overview","kind":"sku","value":"A12","issued_by":"Workshop",
                    "valid_from":"2026-01-01","valid_to":"2026-05-01"
                }),
            ),
            (
                "product-identifier",
                "product/identifiers/b.yaml",
                json!({
                    "product":"product/b","kind":"sku","value":"A12","issued_by":"Workshop",
                    "valid_from":"2026-05-02"
                }),
            ),
        ];
        assert!(errors(&rows).is_empty());
        rows[2].2["valid_from"] = json!("2026-05-01");
        assert!(!errors(&rows).is_empty());
        rows[2].2["issued_by"] = json!("Second workshop");
        assert!(errors(&rows).is_empty());
        for (kind, code) in [("ean", "4006381333931"), ("gtin14", "04006381333931")] {
            rows[1].2 =
                json!({"product":"product/overview","kind":"gtin13","value":"4006381333931"});
            rows[2].2 =
                json!({"product":"product/b","kind":kind,"value":code,"issued_by":"Supplier"});
            assert!(!errors(&rows).is_empty());
            rows[2].2["product"] = json!("product/a");
            assert!(errors(&rows).is_empty());
            rows[2].2["product"] = Value::Null;
            assert!(errors(&rows).is_empty());
        }
    }

    #[test]
    fn a_milestone_uses_the_flag_of_the_same_product_and_effective_day() {
        let mut rows = [
            (
                "product",
                "product/overview.yaml",
                json!({"id":"product/app"}),
            ),
            (
                "product-lifecycle",
                "product/lifecycle/app.yaml",
                json!({
                    "product":"product/overview","milestones":[{"date":"2026-02-01",
                    "flag_flips":[{"flag":"operations/feature-flags/theme","to_value":true}]}]
                }),
            ),
            (
                "feature-flag",
                "operations/feature-flags/theme.yaml",
                json!({
                    "id":"operations/feature-flags/dark","key":"dark_mode","product":"product/app",
                    "created_at":"2026-01-01","rollout_pct":100,"targeting_rules":[{"rollout_pct":0}]
                }),
            ),
            (
                "product-feature-flags",
                "product/feature-flags.yaml",
                json!({
                    "flags":[{"name":"dark_mode","default_value":false,"current_value":true,
                              "effective_date":"2026-02-01"}]
                }),
            ),
        ];
        assert!(errors(&rows).is_empty());
        for (idx, pointer, value) in [
            (1, "/milestones/0/flag_flips/0/to_value", json!("true")),
            (1, "/milestones/0/flag_flips/0/to_value", json!(false)),
            (2, "/rollout_pct", json!(846)),
            (2, "/targeting_rules/0/rollout_pct", json!(-1)),
            (2, "/key", json!("")),
            (2, "/product", json!("product/b")),
        ] {
            let mut changed = rows.clone();
            *changed[idx].2.pointer_mut(pointer).unwrap() = value;
            assert!(!errors(&changed).is_empty(), "{pointer}");
        }
        rows[3].2["flags"][0]["current_value"] = json!(false);
        rows[3].2["flags"][0]["effective_date"] = json!("2026-02-02");
        assert!(errors(&rows).is_empty());
        rows[3].2["flags"][0]["effective_date"] = json!("2026-02-01");
        rows[3].2["product"] = json!("product/b");
        assert!(errors(&rows).is_empty());
        assert!(errors(&rows[..3]).is_empty());
    }

    #[test]
    fn removed_tools_can_be_archived_when_a_live_server_reuses_the_name() {
        let mut rows = [
            (
                "mcp-server",
                "mcp/servers/main.yaml",
                json!({
                    "id":"mcp/servers/app","name":"Server","version":"2","deployment":{"protocol":"stdio"},
                    "status":"production","tools":["mcp/tools/live"]
                }),
            ),
            (
                "mcp-tool",
                "mcp/tools/live.yaml",
                json!({
                    "id":"mcp/tools/current","server":"mcp/servers/app","name":"lookup","status":"stable",
                    "max_runtime_seconds":8,"side_effects":["read_only"]
                }),
            ),
            (
                "mcp-tool",
                "mcp/tools/old.yaml",
                json!({
                    "id":"mcp/tools/old","server":"mcp/servers/main","name":"lookup","status":"removed",
                    "max_runtime_seconds":8,"side_effects":["read_only"]
                }),
            ),
        ];
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        rows[2].2["status"] = json!("stable");
        assert!(!errors(&rows).is_empty());
        rows[2].2["server"] = json!("missing/nosuch");
        assert!(!errors(&rows).is_empty());
        rows[2].2["server"] = json!("evidence/mcp/supplier");
        assert!(errors(&rows).is_empty());
        rows[2].2["server"] = json!("mcp/servers/missing");
        assert!(!errors(&rows).is_empty());
        rows[2].2["server"] = json!("product/mcp/servers/decisions");
        rows[1] = (
            "manifest",
            "manifest.yaml",
            json!({"corpospec_version":"0.19.0"}),
        );
        assert!(errors(&rows[1..]).is_empty());
        rows[1].2["corpospec_version"] = json!("0.20.0");
        assert!(!errors(&rows[1..]).is_empty());
    }

    #[test]
    fn score_is_exact_and_checked_against_the_renewal_date() {
        let index = Index::new(&[]);
        let mut sample = json!({"captured_at":"2024-02-29","renewal_date":"2024-03-30","days_to_renewal":30,
          "composite_score":84,"components":[{"key":"x","weight":0.6,"score":90},{"key":"y","weight":0.4,"score":75}]});
        assert!(health(&sample, &index).is_ok());
        for (path, bad) in [
            ("/days_to_renewal", json!(31)),
            ("/composite_score", json!(84.000000001)),
            ("/components/0/key", json!("y")),
            ("/components/0/weight", json!(0.61)),
            ("/components/1/score", json!(-1)),
        ] {
            let original = sample.pointer(path).unwrap().clone();
            *sample.pointer_mut(path).unwrap() = bad;
            assert!(health(&sample, &index).is_err(), "{path}");
            *sample.pointer_mut(path).unwrap() = original;
        }
    }

    #[test]
    fn a_tool_must_agree_with_the_server_and_its_own_claims() {
        let server = json!({"id":"mcp/servers/main","name":"Server","version":"1","deployment":{"protocol":"stdio"},"tools":["mcp/tools/a"],"audit_logging":{"all_tool_calls":true}});
        let tool = json!({"id":"mcp/tools/a","name":"lookup","server":"mcp/servers/main","max_runtime_seconds":8,"audit_logged":true,"side_effects":["read_only"]});
        let check = |s: &Value, t: &Value| {
            let mut errors = vec![];
            validate(
                &[
                    Record {
                        path: "mcp/servers/main.yaml",
                        slug: "mcp-server",
                        value: s,
                    },
                    Record {
                        path: "mcp/tools/a.yaml",
                        slug: "mcp-tool",
                        value: t,
                    },
                ],
                &mut errors,
            );
            errors.is_empty()
        };
        assert!(check(&server, &tool));
        for (field, bad) in [
            ("audit_logged", json!(false)),
            ("side_effects", json!(["mutating", "read_only"])),
            ("server", json!("mcp/servers/missing")),
            ("human_in_loop", json!("conditional_approve")),
            ("max_runtime_seconds", json!(0)),
        ] {
            let mut changed = tool.clone();
            changed[field] = bad;
            assert!(!check(&server, &changed), "{field}");
        }
        let mut changed = server.clone();
        changed["tools"] = json!([]);
        assert!(!check(&changed, &tool));
        changed["tools"] = json!(["mcp/tools/a", "mcp/tools/a"]);
        assert!(!check(&changed, &tool));
    }

    #[test]
    fn product_and_brand_identity_is_scoped() {
        let good = json!({"kind":"gtin13","value":"4006381333931"});
        assert!(identifier(&good).is_ok());
        assert!(identifier(&json!({"kind":"gtin13","value":"4006381333932"})).is_err());
        assert!(
            localization(&json!({"default_language":"en","locales":[{"code":"EN"},{"code":"en"}]}))
                .is_err()
        );
        assert!(
            lifecycle(
                &json!({"milestones":[{"date":"2026-03-05"},{"date":"2026-03-01"}]}),
                &Index::new(&[]),
                &Configurations::default()
            )
            .is_err()
        );
        assert!(
            flags(&json!({"flags":[{"name":"a","default_value":true,"current_value":"true"}]}))
                .is_err()
        );
        let a = json!({"id":"brand/portfolio/a","parent_brand_id":"brand/portfolio/b"});
        let b = json!({"id":"brand/portfolio/b","parent_brand_id":"brand/portfolio/a"});
        let rows = [
            Record {
                path: "brand/portfolio/a.yaml",
                slug: "brand-portfolio",
                value: &a,
            },
            Record {
                path: "brand/portfolio/b.yaml",
                slug: "brand-portfolio",
                value: &b,
            },
        ];
        assert!(brand(&a, &Index::new(&rows)).is_err());
    }

    #[test]
    fn two_products_can_have_distinct_lifecycles() {
        let a = json!({"product":"product/a"});
        let count = |other: &Value| {
            let mut errors = vec![];
            validate(
                &[
                    Record {
                        slug: "product-lifecycle",
                        path: "product/lifecycle/a.yaml",
                        value: &a,
                    },
                    Record {
                        slug: "product-lifecycle",
                        path: "product/lifecycle/b.yaml",
                        value: other,
                    },
                ],
                &mut errors,
            );
            errors.len()
        };
        assert_eq!(count(&json!({"product":"product/b"})), 0);
        assert_eq!(count(&a), 1);
        assert_eq!(count(&json!({})), 1);
    }
}
