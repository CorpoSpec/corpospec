#!/usr/bin/env python3
"""Replay selected claims in ACME's local records against the public examples.

A pass preserves the reviewed differences. It gives no local record the status
of a registered document, independent evidence or a decision. Changes to a
contested claim, including a correction, need a fresh review of its baseline.
"""

import argparse
from decimal import Decimal
from fractions import Fraction
import json
from pathlib import Path
import re
import subprocess

from check_companies import ROOT, require


ENTITY = "entity/acme-corp"
START, END = "2026-01-01", "2026-03-31"
MONTHS = ("2026-01", "2026-02", "2026-03")
REGISTER = "ir/shareholder-register/register"
CLOSING = "ir/cap-table-events/2026-01-15-series-a-close"
HOLDERS = "entity/equity/stakeholders/"
CLASSES = "entity/equity/stock-classes/"
COMMON, PREFERRED, POOL = "common-a", "series-a-preferred", "common-esop"
# Pin the lots, including the absence of treasury holdings. An unchanged
# grand total must not allow a transfer between holders to go unnoticed.
POSITIONS = {
    "acme-corp-inc": [],
    "alex-chen": [(COMMON, 6000000, "2025-06-15")],
    "sarah-kim": [(COMMON, 4000000, "2025-06-15")],
    "jordan-park": [(COMMON, 250000, "2025-10-01")],
    "sequoia-capital": [(PREFERRED, 2250000, "2026-01-15")],
    "index-ventures": [(PREFERRED, 750000, "2026-01-15")],
}


def records(root):
    # Only literal fixture paths reach the YAML decoder. Never follow a
    # document-supplied reference, interpolate it as code or fetch a URL.
    paths = [
        REGISTER, CLOSING, "entity/company", "ir/fundraising-pipeline/series-b",
        "entity/equity/rounds/series-b-plan", "entity/equity/use-of-funds/series-b-plan",
        "commercial/pricing/plans", "commercial/pricing/discount-policy",
        "market/monetization/monetization", "knowledge/training/security-awareness",
        "people/payroll/batches/2026-03", "governance/approvals/march-payroll",
        "governance/delegations/payroll-2026", "governance/investor-updates/2026-03",
        "financials/cash-positions/2026-03-31", "financials/model",
        "governance/strategy/okrs/2026-q1", "metrics/definitions/arr",
    ]
    for month in MONTHS:
        paths.extend(prefix + month for prefix in ("ir/investor-updates/", "financials/actuals/",
                                                   "people/payroll/runs/"))
    for directory, names in ((HOLDERS, POSITIONS), (CLASSES, [COMMON, PREFERRED, POOL])):
        require((root / directory).resolve(strict=True) == root / directory,
                "Expected a local equity directory")
        files = {f.relative_to(root).as_posix() for f in (root / directory).rglob("*")
                 if f.suffix.lower() in (".yaml", ".yml", ".md")}
        require(files == {directory + k + ".yaml" for k in names}, "Review the set of equity records")
        paths.extend(directory + k for k in names)
    files = [p + ".yaml" for p in paths]
    for name in files:
        require((root / name).resolve(strict=True) == root / name, f"Expected a local file for {name}")
    result = subprocess.run(
        ["typst", "eval", "--root", ".", "--format", "json", "--input", "paths=" + ",".join(files),
         'sys.inputs.paths.split(",").map(path => yaml(path))'],
        cwd=root, text=True, capture_output=True, timeout=30, check=True,
    )
    docs = dict(zip(paths, json.loads(result.stdout, parse_float=Decimal), strict=True))
    for path, doc in docs.items():
        require(doc["id"] == (ENTITY if path == "entity/company" else path), f"Unexpected ID for {path}")
        require("entity" not in doc or doc["entity"] == ENTITY, f"Unexpected entity for {path}")
    require(docs["entity/company"]["functional_currency"] == "USD", "Wrong functional currency")
    return docs


def index(rows, key):
    keyed = {row[key]: row for row in rows}
    require(len(keyed) == len(rows), f"Expected unique entries by {key}")
    return keyed


def usd(value):
    require(value["currency"] == "USD", "Expected USD")
    if "minor" in value:
        require(value["scale"] == 2 and type(value["minor"]) is int, "Expected cents")
        return Fraction(value["minor"], 100)
    return value["amount"]


def equity(docs, record):
    local, close = docs[REGISTER], docs[CLOSING]
    require(local["entity"] == close["entity"] == ENTITY and local["as_of"] == END
            and close["event_date"] == "2026-01-15", "Unexpected equity scope")
    holders = index(local["shareholders"], "name")
    lots = {k: (v["share_class"], v["shares"]) for k, v in holders.items()}
    require(lots == {
        "Alex Chen": ("Common A", 6000000), "Sarah Kim": ("Common A", 5000000),
        "Sequoia Capital (Series A)": ("Preferred A", 2500000),
        "Index Ventures (Series A)": ("Preferred A", 357143),
        "Jordan Park (Angel)": ("Preferred A", 357143),
    }, "Local shareholder breakdown changed")
    listed = sum(h["shares"] for h in holders.values())
    stated = local["total_shares_outstanding"]
    record("discrepancy", "Local shareholder sum, declared outstanding and shortfall in shares",
           (listed, stated, stated - listed), (14214286, 14250000, 35714))

    classes = {name: docs[CLASSES + name] for name in (COMMON, PREFERRED, POOL)}
    require(all(c["entity"] == ENTITY and c["status"] == "active" for c in classes.values()),
            "Unexpected issuer or inactive class")
    quantities = {k: [] for k in classes}
    for key, expected in POSITIONS.items():
        holder = docs[HOLDERS + key]
        stock = holder["stock_holdings"]
        require([(row["stock_class"], row["quantity"], row["acquisition_date"]) for row in stock]
                == [(CLASSES + cls, n, day) for cls, n, day in expected]
                and holder["relationship_status"] == "active" and holder["options"] == [],
                "Registered positions changed")
        for row in stock:
            quantities[row["stock_class"].removeprefix(CLASSES)].append(row["quantity"])
    require(docs[HOLDERS + "acme-corp-inc"]["organization"] == ENTITY
            and classes[PREFERRED]["authorized_shares"] == 3000000
            and classes[POOL]["authorized_shares"] == classes[POOL]["reserved_shares"],
            "Review treasury, preferred or reserved shares")
    current = sum(sum(q) for q in quantities.values())
    record("unresolved", "Local March rows vs current positions and gap in shares",
           (listed, current, listed - current), (14214286, 13250000, 964286))
    record("discrepancy", "Current Common A shares vs authorization",
           (sum(quantities[COMMON]), classes[COMMON]["authorized_shares"]), (10250000, 10000000))

    terms = close["round_details"]
    investors = index(close["participants"], "name")
    require(terms["share_class"] == "Preferred A" and len(investors) == 3, "Wrong Series A cohort")
    for name, row in investors.items():
        match = holders[name + (" (Angel)" if name == "Jordan Park" else " (Series A)")]
        require(row["shares_purchased"] == match["shares"] and row["investment_usd"] == match["investment_amount_usd"]
                and match["investment_date"] == close["event_date"], "Series A investor allocation changed")
    shares = sum(v["shares_purchased"] for v in investors.values())
    require(shares == terms["shares_issued"], "Local allotments differ from local terms")
    record("consistent", "Local Series A listed investments and stated gross USD",
           (sum(v["investment_usd"] for v in investors.values()), terms["amount_raised_usd"]), (9000000, 9000000))
    record("unresolved", "Local preferred shares and investors vs current shares and holders",
           (shares, len(investors), sum(quantities[PREFERRED]), len(quantities[PREFERRED])), (3214286, 3, 3000000, 2))
    post = close["post_money_cap_table_summary"]
    require(post["seed_preferred_pct"] is None, "Revisit the seed conversion")
    pct = sum(Fraction(v) for k, v in post.items() if k.endswith("_pct") and v is not None)
    record("discrepancy", "Local non-null post-money percentages vs 100 percent",
           (pct, 100), (Fraction(1111, 10), 100))

    # Keep local award arithmetic separate from issued positions and class reserves.
    grants = local["option_grants"]
    require(len(grants) == 7 and all(g["status"] == "active" and g["grant_date"] <= END for g in grants)
            and sum(g["shares"] for g in grants) == local["option_pool_issued"] == 1620000
            and local["option_pool_issued"] + local["option_pool_available"] == local["option_pool_authorized"],
            "Review local award arithmetic")
    record("unresolved", "Local pool authorization vs registered ESOP reserve, no award linkage",
           (local["option_pool_authorized"], classes[POOL]["reserved_shares"]), (2550000, 2142858))


def payroll(docs, record):
    for month, rows in zip(MONTHS, [(38, 452520, 694000), (42, 498240, 764000), (47, 556920, 855000)], strict=True):
        run = docs["people/payroll/runs/" + month]
        period = docs["financials/actuals/" + month]["period"]
        require(run["entity"] == ENTITY and run["currency"] == "USD" and run["pay_cycle"] == "monthly"
                and run["payroll_status"] == "paid" and run["period_start"] == period["start"]
                and run["pay_date"] == run["period_end"] == period["end"], "Wrong payroll scope")
        deductions = run["employee_withholding"] + run["employee_benefits"]
        cost = run["total_gross"] + run["total_employer_contributions"]
        require(run["total_gross"] - deductions == run["total_net"] and cost == run["total_employer_cost"],
                "Local payroll totals do not reconcile")
        record("consistent", f"{month} local recipients, net and employer cost in USD",
               (run["employee_count"], run["total_net"], cost), rows)

    # Compare the final month with its registered batch. A period's recipient count can
    # differ from the closing headcount. Neither demonstrates bank settlement.
    batch = docs["people/payroll/batches/2026-03"]
    approval = docs["governance/approvals/march-payroll"]
    mandate = docs["governance/delegations/payroll-2026"]
    require((run["employee_withholding"], run["employee_benefits"]) == (185640, 30940)
            and all(batch[k] == run[k] for k in ("entity", "period_start", "period_end", "pay_date"))
            and batch["status"] == run["payroll_status"] and batch["recipient_count"] == run["employee_count"]
            and usd(batch["gross"]) == run["total_gross"] and usd(batch["deductions"]) == deductions
            and usd(batch["net"]) == run["total_net"]
            and usd(batch["employer_contributions"]) == run["total_employer_contributions"],
            "March batch differs from the local run")
    require(batch["approval"] == approval["id"] and approval["subject"] == batch["id"]
            and approval["entity"] == mandate["entity"] == ENTITY and approval["delegation"] == mandate["id"]
            and approval["decided_by"] == mandate["delegate"] and approval["outcome"] == "approved"
            and approval["decided_on"] == "2026-03-27"
            and mandate["action"] == "payroll" and mandate["effective_from"] <= approval["decided_on"]
            <= batch["pay_date"] <= mandate["effective_through"], "March approval scope changed")
    require(cost <= usd(mandate["limit"]), "March approval exceeds its delegated limit")
    record("consistent", "March batch cost, approval and delegated limit in USD",
           (usd(batch["employer_cost"]), usd(approval["amount"]), usd(mandate["limit"])), (cost, cost, 950000))


def investor_updates(docs, record):
    quarter = docs["financials/model"]
    objective = docs["governance/strategy/okrs/2026-q1"]
    metric = docs["metrics/definitions/arr"]
    require(quarter["entity"] == ENTITY and quarter["currency"] == "USD"
            and quarter["period"] == objective["period"] == dict(type="duration", start=START, end=END)
            and metric["formula"] == "MRR * 12" and metric["related_metrics"] == ["metrics/definitions/mrr"],
            "Unexpected Q1 revenue basis")
    mrr, = [kr for obj in objective["objectives"] for kr in obj["key_results"]
            if kr.get("metric") == "metrics/definitions/mrr"]
    opening = mrr["start_value"] * 12
    require(mrr["unit"] == "currency" and opening == 4800000
            and "ARR rose from $4.8 million to $5.9 million." in quarter["custom"]["description"],
            "Recheck the opening ARR basis")
    months = index(quarter["custom"]["monthly_breakdown"], "month")
    require(tuple(sorted(months)) == MONTHS, "Review the Q1 breakdown")
    previous = opening
    for month, end, sent, baseline in zip(
            MONTHS, ("31", "28", "31"), ("2026-02-05", "2026-03-04", "2026-04-03"),
            [(5040000, 420000, 310000, 38), (5460000, 455000, 340000, 41), (5900000, 491667, 355000, 47)],
            strict=True):
        statement = docs["financials/actuals/" + month]
        update = docs["ir/investor-updates/" + month]
        reported, close = update["kpis"], statement["custom"]
        row = months[month]
        require(statement["entity"] == ENTITY and statement["currency"] == "USD"
                and statement["period"] == dict(type="duration", start=month + "-01", end=month + "-" + end)
                and update["period"] == month and update["sent_date"] == sent
                and all(reported[k]["currency"] == "USD" for k in ("arr_end", "mrr_end", "burn_net")),
                "Wrong update scope")
        arr, monthly = close["closing_arr"], close["closing_mrr"]
        burn, headcount = -statement["cash_flow"]["operating"], close["headcount"]
        require((arr, monthly, burn, headcount) == baseline
                and arr == row["arr"] and monthly == row["mrr"] and headcount == row["headcount"]
                and burn == close["monthly_net_burn"] == -row["operating"]
                and reported["runway_months"] == close["investor_runway_months"],
                "Quarter and monthly close differ")
        record("consistent", f"{month} local ARR, MRR and burn in USD plus headcount vs close",
               (reported["arr_end"]["value"], reported["mrr_end"]["value"],
                reported["burn_net"]["value"], reported["headcount"]), baseline)
        growth = Fraction((arr - previous) * 100, previous)
        stated = Fraction(reported["arr_end"]["mom_growth_pct"])
        if month == MONTHS[0]:
            record("discrepancy", "January ARR growth percent on the Q1 opening basis vs stated",
                   (growth, stated), (5, Fraction(48, 10)))
        else:
            require(round(growth, 1) == stated, "Wrong rounded ARR growth")
        previous = arr

    # Tie the final month back to the registered update and cash position.
    march = docs["governance/investor-updates/2026-03"]
    kpi = march["kpis"]
    require(march["entity"] == ENTITY and march["period_start"] == "2026-03-01"
            and march["cadence"] == "monthly" and march["audience"] == "all_investors"
            and march["period_end"] == END and march["sent_at"] == update["sent_date"]
            and kpi["currency"] == "USD" and kpi["arr"] == quarter["custom"]["closing_arr"] == arr
            and kpi["mrr"] == mrr["current_value"] == monthly == round(Fraction(arr, 12))
            and kpi["net_new_mrr"] == monthly - months["2026-02"]["mrr"]
            and kpi["monthly_burn"] == burn and kpi["headcount_fte"] == headcount,
            "March registered investor update differs from close")
    position = docs["financials/cash-positions/2026-03-31"]
    require(position["as_of"] == END and position["entity"] == ENTITY and position["reporting_currency"] == "USD"
            and all(b["reporting_currency"] == "USD" and b["classification"] in ("operating", "tax_reserve")
                    for b in position["balances"]), "Wrong March cash scope")
    total = sum(b["reporting_balance"] for b in position["balances"])
    operating = sum(b["reporting_balance"] for b in position["balances"] if b["classification"] == "operating")
    require(total == kpi["cash_on_hand"] == statement["balance_sheet"]["assets"]["cash_and_equivalents"]
            == usd(position["total_reporting_currency"]) == 7300000
            and total - operating == usd(position["restricted_cash_total"]) == 1100000
            and close["cash_split"] == dict(operating=operating, restricted=total - operating)
            and total // burn == kpi["runway_months"] == reported["runway_months"],
            "March cash or runway basis changed")
    record("consistent", "Full months at March burn using all cash vs operating cash only",
           (total // burn, operating // burn), (20, 17))


def series_b(docs, record):
    local = docs["ir/fundraising-pipeline/series-b"]
    plan = docs["entity/equity/rounds/series-b-plan"]
    funds = docs["entity/equity/use-of-funds/series-b-plan"]
    target = local["target"]
    require(local["entity"] == plan["entity"] == funds["entity"] == ENTITY
            and local["status"] == "planning" and plan["stage"] == "preparation"
            and local["target_close_date"] == plan["target_close_date"] == "2026-09-30"
            and plan["use_of_funds_ref"] == funds["id"] and funds["round_ref"] == plan["id"]
            and funds["currency"] == "USD", "Wrong Series B planning scope")
    budgets = index(target["use_of_proceeds"], "category")
    categories = index(funds["categories"], "category")
    labels = {"go_to_market": "gtm", "product_engineering": "product", "operations": "other", "reserve": "reserves"}
    require(budgets.keys() == labels.keys() and set(labels.values()) == categories.keys()
            and categories["other"]["custom_label"] == "Operations and assurance", "Review the allocation mapping")
    amounts = tuple(budgets[k]["amount_usd"] for k in labels)
    total = sum(amounts)
    require(amounts == (12000000, 7000000, 3000000, 3000000)
            and all(budgets[k]["amount_usd"] == usd(categories[v]["amount"])
                    and total * categories[v]["pct"] == budgets[k]["amount_usd"] * 100 for k, v in labels.items())
            and total == target["amount_usd"] == usd(plan["target_amount"]) == usd(funds["total_funds"])
            and target["pre_money_valuation_target_usd"] == usd(plan["pre_money_valuation"]["anchor"])
            and target["pre_money_valuation_target_usd"] + total == usd(plan["post_money_valuation"]["anchor"]),
            "Wrong planned uses or valuation")
    record("consistent", "Series B planned allocation total and valuation anchors in USD, no receipt inferred",
           (total, target["pre_money_valuation_target_usd"], usd(plan["post_money_valuation"]["anchor"])),
           (25000000, 100000000, 125000000))


def pricing(docs, record):
    prices = docs["commercial/pricing/plans"]
    policy = docs["commercial/pricing/discount-policy"]
    monetization = docs["market/monetization/monetization"]["pricing"]
    offers, tiers = index(prices["plans"], "id"), index(monetization["tiers"], "name")
    starter = offers["starter"]
    # Monetization quotes dollar amounts in text without an ISO code or
    # effective date. Do not equate seats, workspaces or negotiated terms.
    require(prices["currency"] == "USD" and prices["effective_date"] == policy["effective_date"] == START
            and starter["billing_unit"] == "workspace" and starter["seats_included"] == 5
            and monetization["structure"] == "per-seat with usage-based overages"
            and "Per-seat pricing at $29/seat/month." in tiers["Starter"]["note"],
            "Review the price units and effective dates")
    record("unresolved", "Starter monthly USD per workspace vs dollars per seat",
           (starter["price_monthly_usd"], tiers["Starter"]["price_monthly"]), (99, 29))
    limit, = [line for line in policy["prohibited_discounts"] if "Enterprise minimum ACV" in line]
    floor = re.fullmatch(r"Discounts on the Enterprise minimum ACV of \$([\d,]+) unless CEO-approved\.", limit)
    note = re.fullmatch(r"Custom annual contract\. Minimum \$([\d,]+) ACV\. Negotiated per engagement\.",
                        tiers["Enterprise"]["note"])
    require(floor and note and offers["enterprise"]["pricing_model"] == "custom_acv"
            and int(floor[1].replace(",", "")) == offers["enterprise"]["minimum_acv_usd"],
            "Review the Enterprise pricing notes")
    record("unresolved", "Enterprise minimum USD in the local list vs dollars in the monetization note",
           (offers["enterprise"]["minimum_acv_usd"], int(note[1].replace(",", ""))), (24000, 50000))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    checks = {"consistent": {}, "discrepancy": {}, "unresolved": {}}

    def record(kind, label, actual, expected):
        require(actual == expected, f"Review changed baseline for {label}")
        checks[kind][label] = [int(x) if int(x) == x else str(Decimal(x.numerator) / x.denominator)
                               for x in actual]

    try:
        docs = records(args.examples_root.resolve() / "acme")
        equity(docs, record)
        payroll(docs, record)
        investor_updates(docs, record)
        series_b(docs, record)
        pricing(docs, record)
        course = docs["knowledge/training/security-awareness"]
        lessons = index(course["modules"], "module")
        require(set(lessons) == {1, 2, 3, 4}, "Review training coverage")
        record("unresolved", "Lesson minutes vs course minutes, no completion inferred",
               (sum(m["duration_minutes"] for m in lessons.values()), 60 * course["duration_hours"]), (100, 120))
    except (ValueError, KeyError, TypeError, IndexError, AttributeError, OSError, ArithmeticError,
            subprocess.SubprocessError) as error:
        print(json.dumps(dict(passed=False, error=str(error))))
        return 1
    print(json.dumps(dict(passed=True, consistent=len(checks["consistent"]),
                          contested=len(checks["discrepancy"]) + len(checks["unresolved"]),
                          checks=checks), indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
