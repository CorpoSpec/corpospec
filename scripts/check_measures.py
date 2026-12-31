#!/usr/bin/env python3
"""Check all eight public measure plans against independently reviewed fixture amounts.

Build both report binaries first. Pass --examples-root to use a website export.
Only temporary copies are changed. All amounts and comparisons use exact fractions.
"""

import argparse
from collections import Counter
from fractions import Fraction
import json
import operator
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_companies import COMPANIES, ROOT, Matrix, explorer, require

PLANS = ROOT / "examples/flows/measures"
OPS = {"add": operator.add, "subtract": operator.sub, "multiply": operator.mul, "divide": operator.truediv}
COMPARE = {"equals": operator.eq, "at_least": operator.ge, "at_most": operator.le}

# Reviewed input readings by native unit. Keep decimals as strings so the
# independent replay does not pass through floating point or parse YAML.
INPUTS = {
    "acme": {
        "USD": {
            "opening": 6555000, "opening-reserve": 1100000, "deferred": 700000,
            "collections": 675000, "outside-berlin": 471700, "advances": 200000, "berlin": 3300,
            "cash-admin": 168000, "paid-down": 2000, "disbursements": 1030000, "use-tax": 2000,
            "revenue": 475000, "admin": 170000, "income": -555000, "operating": -355000,
            "liabilities": 1025000, "cash": 7300000, "account-operating": 4200000,
            "account-tax-reserve": 1100000, "account-savings": 1500000,
            "account-backup": 450000, "account-travel": 50000, "restricted": 1100000,
            "position": 7300000, "payables": 125000, "opening-payables": 125000,
        },
        "month": {"reported-runway": "17.46", "interval": 1},
    },
    "creator-acme": {
        "USD": {
            "course": 61250, "course-reported": 61250, "campaign": 18500, "campaign-reported": 18500,
            "ads": "7389.30", "ads-reported": "7389.30", "memberships": 3970,
            "memberships-reported": 3970, "merch": "1490.70", "merch-reported": "1490.70",
            "revenue": 92600, "deal": 18500, "invoice": 18500, "payment": 18500,
        },
        "USD/seat": {"course-price": 1750},
        "seat": {"course-limit": 80},
        "view": {"warehouse-lag": 34128, "refund-ledger": 42107, "trial-cohorts": 29814,
                 "channel-views": 2405219},
        "count": {"channel-subscribers": 73524, "subscribers": 73524},
    },
    "fieldwork": {
        "USD": {
            "award": 120000, "deposit": 120000, "site-budget": 100000, "site-spend": 48000,
            "survey-budget": 20000, "survey-spend": 6000, "grading": 36000, "grading-cash": -36000,
            "plants": 12000, "plants-cash": -12000, "baseline": 6000, "baseline-cash": -6000,
            "admin": -9000, "revenue": 120000, "direct": 54000, "gross": 66000, "operating": 57000,
        },
        "acre": {"graded": 6, "planted": 6, "target": 6},
    },
    "forge": {
        "piece": {"blanks": 400, "accepted": 396, "recovered": 10, "rejected": 4,
                  "sleeves": 360, "rings": 120, "dispatch": 36},
        "percentage": {"first-pass-goal-update": "96.5", "scrap-goal-update": 1, "percent-scale": 100},
        "USD/piece": {"sleeves-price": 68, "rings-price": 42},
        "USD": {"revenue": 29520, "receipt": 29520, "asset-cost": 48000, "residual": 6000,
                "depreciation": 500, "accumulated": 12000, "book-value": 36000, "inventory": 1386,
                "cash": 38000, "receivables": 0, "assets": 75386},
        "1": {"instalments": 84},
    },
    "relay": {
        "USD/count": {"fee": 15},
        "USD/hire": {"offer": 15},
        "count": {"copper-yard-captured": 80, "copper-yard-refunded": 4, "copper-yard-billed": 76,
                  "reed-quay-captured": 40, "reed-quay-refunded": 2, "reed-quay-billed": 38},
        "hire": {"copper-yard-hires": 76, "reed-quay-hires": 38},
        "USD": {"copper-yard-invoice": 1140, "copper-yard-receipt": 1140,
                "reed-quay-invoice": 570, "reed-quay-receipt": 570, "captured-base": 12000,
                "refunded-base": 600, "settled-volume": 11400, "platform-fees": 1710, "host-payouts": 9690},
        "percentage": {"refund-rate": 5, "percent-scale": 100},
    },
    "roastery": {
        "USD": {"retail-sales": 19200, "cafe-sales": 7680, "revenue": 26880, "cost": 10200,
                "cafe-receipt": 7680, "asset-cost": 28000, "residual": 4000, "depreciation": 400,
                "accumulated": 9600, "book-value": 18400, "inventory": 1914, "cash": 25000,
                "receivables": 0, "assets": 45314},
        "count": {"retail-bags": 1200, "cafe-bags": 240, "retail-stock": 40, "reserve": 40,
                  "retail-07": 310, "retail-14": 310, "retail-21": 310, "retail-30": 270,
                  "cafe-02": 60, "cafe-09": 60, "cafe-16": 60, "cafe-23": 60},
        "kg/count": {"retail-fill": "0.3", "cafe-fill": 1},
        "kg": {"green-stock": 180, "received": 900, "scope-three": 900},
        "USD/kg": {"green-price": "9.50"},
        "1": {"instalments": 60},
    },
    "studio": {
        "USD": {"won": 96000, "appointment": 96000, "budget": 55200, "spent": 36000,
                "survey": 24000, "design": 38400, "subcontract": 7200, "collected": 24000,
                "supplier": -7200, "payroll": -28800, "overhead": -4000, "revenue": 62400,
                "receivables": 38400, "cost": 36000, "income": 22400, "operating": -16000},
    },
    "swim": {
        "EUR/place": {"price": 120},
        "lesson/place": {"lessons": 6},
        "place": {"size": 6, "family": 1, "club": 5, "trust": 5, "delivered": 5},
        "EUR": {"family-cash": 120, "club-cash": 600, "trust-cash": 600},
        "1": {"groups": 2},
    },
}

# Comparison count and selected outcomes to protect the intent of each plan.
OUTCOMES = {
    "acme": (12, {"available": 6200000, "burn": 355000, "runway": "17.46"}),
    "creator-acme": (12, {"seat-equivalents": 35, "streams": 92600, "video-views": 106049}),
    "fieldwork": (14, {"per-acre": 8000, "share": "0.45", "remaining": 66000, "net-cash": 57000}),
    "forge": (9, {"first-pass": "96.5", "scrap": 1, "remaining": 36, "identified": 75386}),
    "relay": (15, {"settled": 11400, "host-rate": 85, "implied-payouts": 9690, "bank": 1710}),
    "roastery": (10, {"sold-kg": 600, "unit-cost": 17, "stock-cost": 1914, "identified": 45314}),
    "studio": (9, {"fees": 62400, "unbilled": 33600, "delivery": 36000, "cash": -16000}),
    "swim": (8, {"bookings": 11, "slots": 66, "max-slots": 72, "receipts": 1320}),
}

# Change only temporary copies. Each edit must still pass company validation and
# produce a measured difference. The final tuple names the failed left operands.
CHANGES = {
    # Reclassify one dollar of overhead without changing operating income.
    "acme": ([
        ("financials/actuals/2026-03", "sales_and_marketing: 290000", "sales_and_marketing: 289999"),
        ("financials/actuals/2026-03", "general_and_administrative: 170000", "general_and_administrative: 170001"),
    ], {"admin": 170001}, {"admin-total"}),
    # Shift a cent between streams and their statement entries. Revenue still ties.
    "creator-acme": ([
        ("creator/revenue-streams/pipeline-campaign", "amount: 18500,", "amount: 18499.99,"),
        ("creator/revenue-streams/ads", "amount: 7389.30", "amount: 7389.31"),
        ("financials/actuals/2026-10", "minor: 1850000,", "minor: 1849999,"),
        ("financials/actuals/2026-10", "minor: 738930,", "minor: 738931,"),
    ], {"campaign": "18499.99", "campaign-reported": "18499.99",
        "ads": "7389.31", "ads-reported": "7389.31"}, {"campaign"}),
    "fieldwork": ([
        ("sustainability/observations/planted-area", "units: 60,", "units: 59,"),
    ], {"planted": "5.9"}, {"planted", "per-acre"}),
    "forge": ([
        ("governance/strategy/okrs/2026-q2", "current_value: 96.5", "current_value: 96.4"),
        ("governance/strategy/okrs/2026-q2", "current_value: 1\n", "current_value: 1.1\n"),
    ], {"first-pass-goal-update": "96.4", "scrap-goal-update": "1.1"}, {"first-pass", "scrap"}),
    # The split still adds up to settled volume.
    "relay": ([
        ("metrics/observations/may-host-payouts", "units: 9690,", "units: 9691,"),
        ("metrics/observations/may-platform-fees", "units: 1710,", "units: 1709,"),
    ], {"host-payouts": 9691, "platform-fees": 1709}, {"fees", "bank", "implied-payouts"}),
    # Keep the emissions factor calculation intact while overstating purchases.
    "roastery": ([
        ("sustainability/emissions/2026-09", "activity_quantity: 900", "activity_quantity: 901"),
        ("sustainability/emissions/2026-09", "tco2e: 2.88", "tco2e: 2.8832"),
    ], {"scope-three": 901}, {"scope-three"}),
    "studio": ([
        ("financials/subledger/bank-transactions/design-payroll", "amount: -28800", "amount: -28801"),
        ("financials/subledger/bank-transactions/overhead", "amount: -4000", "amount: -3999"),
    ], {"payroll": -28801, "overhead": -3999}, {"delivery"}),
    # Same EUR 600 invoice and receipt, but sell four places at the wrong rate.
    "swim": ([
        ("financials/subledger/invoices-issued/spring-quay-trust", "quantity: 5", "quantity: 4"),
        ("financials/subledger/invoices-issued/spring-quay-trust", "unit_price: 120", "unit_price: 150"),
        # Match the changed number of booked places on each anonymous register.
        *[("operations/service-series/spring-adult",
           f'recorded_on: "2026-{day}"\n      register: [1, 2, 3, 4, 5]\n      attended: {n}',
           f'recorded_on: "2026-{day}"\n      register: [1, 2, 3, 4]\n      attended: {n - 1}')
          for day, n in zip(("04-04", "04-11", "04-18", "04-25", "05-02", "05-09"), (5, 4, 5, 5, 5, 5))],
    ], {"trust": 4}, {"trust-cash", "scheduled-fees"}),
}

# Ask for an incompatible context on an otherwise available amount.
CONTEXT = {
    "acme": ("account-tax-reserve", "/balances/1/classification", "operating"),
    "creator-acme": ("warehouse-lag", "/has_paid_product_placement", False),
    "fieldwork": ("target", "/target/direction", "at_most"),
    "forge": ("first-pass-goal-update", "/objectives/0/key_results/0/metric", "metrics/definitions/scrap-rate"),
    "relay": ("copper-yard-captured", "/dimensions/0/value", "reed-quay"),
    "roastery": ("scope-three", "/lines/2/scope", "scope1"),
    "studio": ("spent", "/milestones/1/status", "planned"),
    "swim": ("trust-cash", "/reconciled_to/0", "financials/subledger/invoices-issued/spring-learning-club"),
}


def dimension(unit):
    numerator, _, denominator = unit.partition("/")
    powers = Counter(numerator.split("*"))
    if denominator:
        powers.subtract(denominator.split("*"))
    powers.pop("1", None)
    return powers


def calculate(step, values, units):
    left, right, op = step["left"], step["right"], step["op"]
    amount = OPS[op](values[left], values[right])
    if "round_to" in step:
        # Round magnitude first to put both positive and negative ties away from zero.
        factor = 10 ** step["round_to"]
        rounded = int(abs(amount) * factor + Fraction(1, 2))
        amount = Fraction(-rounded if amount < 0 else rounded, factor)
    result = units[left].copy()
    if op == "multiply":
        result.update(units[right])
    elif op == "divide":
        result.subtract(units[right])
    else:
        require(result == units[right], f"Incompatible units in {step['id']}")
    return amount, result


def verify(company, plan, report, changes, failures):
    for key in ("title", "entity", "start", "end", "as_of"):
        require(report[key] == plan[key], f"Wrong report {key}")
    facts = {name: (Fraction(changes.get(name, value)), unit)
             for unit, group in INPUTS[company].items() for name, value in group.items()}
    require(facts.keys() == {i["id"] for i in plan["inputs"]} and changes.keys() <= facts.keys(),
            "Update the reviewed inputs for this plan")
    values, units = {}, {}
    for spec, row in zip(plan["inputs"] + plan["steps"], report["values"], strict=True):
        name = spec["id"]
        require(name not in values and row["id"] == name and row["label"] == spec["label"],
                f"Wrong ID, order or label for {name}")
        source = spec.get("source", {})
        if source:
            amount, unit = facts[name]
            values[name], units[name] = amount, dimension(unit)
            require(row["unit"] == unit, f"Source unit differs for {name}")
            if source["kind"] == "assumption":
                require(Fraction(source["units"], 10 ** source["scale"]) == amount,
                        f"Unexpected assumption {name}")
        else:
            values[name], units[name] = calculate(spec, values, units)
        record = source.get("record", source.get("item"))
        require(row["kind"] == source.get("kind", spec.get("op"))
                and row["inputs"] == ([] if source else [spec["left"], spec["right"]])
                and row["record"] == (record + ".yaml" if record else None)
                and row["pointer"] == source.get("pointer")
                and row["company_scope"] == source.get("company_scope", False)
                and row["round_to"] == spec.get("round_to"), f"Wrong source or calculation for {name}")
        require(Fraction(row["value"]) == values[name] and dimension(row["unit"]) == units[name],
                f"Different quantity or unit for {name}")

    count, outcomes = OUTCOMES[company]
    require(len(plan["checks"]) == count, "Unexpected comparison count")
    if not changes:
        for name, target in outcomes.items():
            require(values[name] == Fraction(target), f"Unexpected outcome for {name}")
    failed = []
    for rule, finding in zip(plan["checks"], report["checks"], strict=True):
        left, right = rule["left"], rule["right"]
        require(units[left] == units[right], f"Incompatible comparison for {left}")
        passed = COMPARE[rule["comparison"]](values[left], values[right])
        require(all(finding[k] == v for k, v in rule.items()) and finding["passed"] is passed
                and Fraction(finding["difference"]) == values[left] - values[right],
                f"Wrong finding for {left}")
        if not passed:
            failed.append(left)
    require(sorted(failed) == sorted(failures) and report["passed"] is (not failed),
            f"Unexpected comparisons failed: {failed}")


def compare(matrix, scope, plan, expected, reject=None):
    reports = []
    for tool in (("corpospec", "report", "measures", "--format", "json"),
                 ("corpospec-report", "measures", "--json")):
        matrix.commands += 1
        output = matrix.temp / f"report-{matrix.commands}.html"
        result = subprocess.run(
            [matrix.bin / tool[0], *tool[1:], *scope, "--plan", plan, "--check", "--html", output],
            cwd=ROOT, timeout=60, capture_output=True, text=True, env={**os.environ, "NO_COLOR": "1"},
        )
        require(result.returncode == expected, f"{tool[0]} returned {result.returncode}: {result.stderr[:250]}")
        if reject:
            require(not result.stdout and not output.exists()
                    and f"Input {reject} is unavailable" in result.stderr
                    and "required context field" in result.stderr, f"Wrong rejection for {reject}")
            continue
        report = json.loads(result.stdout)
        require(explorer(output) == report, f"Offline data differs from {tool[0]}")
        reports.append(report)
    if not reject:
        require(reports[0] == reports[1], "Different reports from the two command lines")
        return reports[0]


def check_company(matrix, company):
    matrix.context = f"{company} baseline"
    scope = matrix.scope(company)
    path = PLANS / f"{company}.json"
    plan = json.loads(path.read_bytes())
    verify(company, plan, compare(matrix, scope, path, 0), {}, set())

    matrix.context = f"{company} changed evidence"
    copy = matrix.temp / company
    shutil.copytree(matrix.examples / company, copy, symlinks=True)
    edits, changes, failures = CHANGES[company]
    for document, old, new in edits:
        target = copy / f"{document}.yaml"
        require(target.resolve(strict=True).is_relative_to(copy), "Expected a local test fixture")
        raw = target.read_text(encoding="utf-8")
        require(raw.count(old) == 1, f"Update the mutation for {document}")
        target.write_text(raw.replace(old, new), encoding="utf-8")
    changed = compare(matrix, [matrix.temp, "--corpospec-dir", company], path, 1)
    verify(company, plan, changed, changes, failures)

    matrix.context = f"{company} conflicting context"
    name, pointer, wrong = CONTEXT[company]
    item, = (i for i in plan["inputs"] if i["id"] == name)
    guard, = (g for g in item["source"]["require"] if g["pointer"] == pointer)
    require(guard["equals"] != wrong, "Expected a different context")
    guard["equals"] = wrong
    bad = matrix.temp / f"{company}.json"
    bad.write_text(json.dumps(plan), encoding="utf-8")
    compare(matrix, scope, bad, 1, reject=name)
    return {key: len(plan[key]) for key in ("inputs", "steps", "checks")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-measures-") as directory:
        matrix = Matrix(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory))
        try:
            require({p.stem for p in PLANS.glob("*.json")} == set(COMPANIES),
                    "Expected one plan for each published company")
            schema = matrix.cli("report", "measures", "--schema")
            require(schema == json.loads(matrix.run("corpospec-report", "measures", "--schema")),
                    "Different measure schemas")
            companies = {c: check_company(matrix, c) for c in COMPANIES}
            totals = {key: sum(c[key] for c in companies.values()) for key in ("inputs", "steps", "checks")}
            result = dict(passed=True, commands=matrix.commands, totals=totals, companies=companies,
                          changed_copies=len(companies), rejected_contexts=len(companies))
        except (ValueError, KeyError, TypeError, IndexError, OSError, ArithmeticError, subprocess.SubprocessError) as error:
            result = dict(passed=False, where=matrix.context, error=str(error))
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
