#!/usr/bin/env python3
"""Replay ACME's Berlin pilot from signed terms through March close and April access.

Run after building both CLIs, with Typst available to read the public YAML.
All counterexamples operate on disposable copies.
"""

import argparse
from contextlib import contextmanager
from copy import deepcopy
from decimal import Decimal
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_companies import Matrix, ROOT, explorer, require

ENTITY = "entity/acme-corp"
SUBSIDIARY = "entity/acme-eu-gmbh"
PLAN = "commercial/plans/berlin-pilot"
METRIC = "metrics/definitions/workflow-runs"
BANK = "financials/bank-accounts/pilot-eur"
ACCRUAL = "financials/accruals/berlin-pilot"
COLLECTIONS = "financials/journal/2026-03/02-receipts"
RELEASE = "financials/journal/2026-03/03-berlin"
START, END, APRIL, MAY = "2026-03-01", "2026-03-31", "2026-04-01", "2026-05-01"
TRIAL = "2026-02-20"
SUB = "commercial/subscriptions/"
INVOICE = "financials/subledger/invoices-issued/"
READING = "metrics/observations/"
CUSTOMERS = {
    # Successful runs, dated decision, change effective April 1, account state, monthly EUR.
    "havel-druck": (64, "2026-03-25", "renew", "active", 1000),
    "mur-atelier": (19, "2026-03-26", "pause", "paused", 0),
    "sihl-form": (3, "2026-03-27", "cancel", "churned", 0),
}


def records(root):
    # Fixed paths only. Neither paths nor executable Typst come from document fields.
    paths = [PLAN, METRIC, BANK, ACCRUAL, COLLECTIONS, RELEASE, "integrations/bindings/berlin-pilot",
             "metrics/kpis/workflow-runs", "people/team/erin-foster", "people/team/quinn-murphy"]
    for key in CUSTOMERS:
        paths.extend(prefix + key for prefix in (SUB, "commercial/customers/", "legal/contracts/agreements/"))
        paths.extend(prefix + key + "-march" for prefix in (
            INVOICE, READING, "financials/subledger/bank-transactions/", "integrations/runs/"))
    files = [f"{path}.yaml" for path in paths]
    for name in files:
        require((root / name).resolve(strict=True).is_relative_to(root), f"Expected a local record for {name}")
    result = subprocess.run(
        ["typst", "eval", "--root", ".", "--format", "json", "--input", "paths=" + ",".join(files),
         'sys.inputs.paths.split(",").map(path => yaml(path))'],
        cwd=root, text=True, capture_output=True, timeout=30, check=True,
    )
    docs = dict(zip(paths, json.loads(result.stdout, parse_float=Decimal), strict=True))
    require(all(v["id"] == path for path, v in docs.items()), "Unexpected fixture ID")
    return docs


def sources(docs):
    plan, bank = docs[PLAN], docs[BANK]
    require(plan["pricing_dimension"] == "flat" and plan["billing_period"] == "monthly"
            and plan["currency"] == "EUR" and plan["base_price_per_period"] == 1000
            and bank["entity"] == plan["entity"] == ENTITY, "Wrong parent or price list")
    owner, success = docs["people/team/erin-foster"], docs["people/team/quinn-murphy"]
    kpi = docs["metrics/kpis/workflow-runs"]
    require(owner["role"] == "people/roles/vp-sales" and success["role"] == "people/roles/customer-success-manager"
            and owner["employer"] == success["employer"] == kpi["entity"] == ENTITY
            and kpi["owner"] == success["id"] and kpi["formula"] == docs[METRIC]["formula"]
            and kpi["cadence"] == docs[METRIC]["frequency"] == "monthly", "Wrong account or KPI owner")
    fee = 0
    for key, (runs, decision, action, state, mrr) in CUSTOMERS.items():
        sub = docs[SUB + key]
        customer = docs["commercial/customers/" + key]
        agreement = docs["legal/contracts/agreements/" + key]
        activation, change = sub["events"][-2:]
        require(sub["customer"] == agreement["counterparty"] == customer["id"]
                and sub["contract"] == agreement["id"] == customer["master_subscription_agreement"]
                and activation["recorded_on"] == agreement["effective_date"] == TRIAL
                and activation["effective_on"] == customer["onboarded_at"] == START
                and change["recorded_on"] == agreement["amendments"][0]["date"] == decision
                and change["effective_on"] == APRIL and change["action"] == action
                and all(event["evidence"] == agreement["id"] for event in sub["events"]),
                f"Wrong subscription decisions for {key}")
        cancelled = action == "cancel"
        require(customer["pricing_plan_ref"] == PLAN and customer["status"] == state
                and customer["account_owner"] == owner["id"] and customer["success_owner"] == success["id"]
                and customer.get("churned_at") == (APRIL if cancelled else None)
                and agreement["status"] == ("terminated" if cancelled else "active")
                and agreement.get("expiration_date") == (END if cancelled else None)
                and customer["mrr_currency"] == "EUR" and customer["mrr_amount"] == mrr
                and agreement["value"] == dict(currency="EUR", amount=1000, frequency="monthly"),
                f"Wrong April account for {key}")
        invoice = docs[INVOICE + key + "-march"]
        payment = docs["financials/subledger/bank-transactions/" + key + "-march"]
        require(invoice["customer"] == payment["counterparty"] == customer["id"]
                and invoice["payments"] == [dict(bank_transaction=payment["id"], amount=1000)]
                and payment["reconciled_to"] == [invoice["id"]] and payment["reference"] == invoice["invoice_number"]
                and payment["bank_account"] == BANK and payment["account_key"] == bank["accounts"][0]["key"]
                and invoice["issued_at"] == "2026-02-23" and invoice["due_at"] == payment["value_date"] == "2026-02-27"
                and payment["booking_date"] == "2026-03-02" and payment["reconciliation_status"] == "reconciled",
                f"Wrong prepayment for {key}")
        line, = invoice["lines"]
        require(invoice["currency"] == payment["currency"] == bank["accounts"][0]["currency"] == "EUR"
                and invoice["total_net"] == invoice["total_gross"] == payment["amount"] == 1000
                and invoice["status"] == "paid" and invoice["journal_entries"] == [COLLECTIONS, RELEASE]
                and line["product"] == sub["product"] == "product/overview"
                and line["segment"] == "financials/segments/berlin-pilot" and line["recognition_pattern"] == "over_time",
                f"Wrong March revenue basis for {key}")
        fee += payment["amount"]
        reading = docs[READING + key + "-march"]
        run = docs["integrations/runs/" + key + "-march"]
        binding = docs["integrations/bindings/berlin-pilot"]
        require(all(v["entity"] == ENTITY for v in (sub, invoice, reading, run, binding))
                and sub["activity_metric"] == reading["metric"] == METRIC
                and reading["dimensions"] == [dict(name="customer", value=customer["id"])]
                and reading["value"] == dict(units=runs, scale=0, unit="count")
                and reading["evidence"] == [run["id"]] and run["records"] == [reading["id"]]
                and run["binding"] == binding["id"] and run["finished_on"] == reading["recorded_on"] == END
                and docs[METRIC]["source"]["integration"] == binding["integration"] == "integrations/sources/workflow-runs",
                f"Wrong customer activity import for {key}")

    accrual = docs[ACCRUAL]
    deferred, earned = docs[RELEASE]["lines"]
    advance, = [line for line in docs[COLLECTIONS]["lines"]
                if line.get("dimension", {}).get("segment") == "financials/segments/berlin-pilot"]
    require(fee == 3000 and accrual["total_amount"] == dict(amount=3300, currency="USD")
            and accrual["release_periods"][0]["gl_entry"] == RELEASE and accrual["current_balance"] == 0
            and all(line["original_currency"] == "EUR" and line["original_amount"] == fee
                    and line["fx_rate"] == Decimal("1.1") for line in (deferred, earned))
            and fee * earned["fx_rate"] == advance["credit"] == deferred["debit"] == earned["credit"] == 3300,
            "The three EUR prepayments must tie once to the USD release")


def invoke(matrix, *args, status):
    matrix.commands += 1
    result = subprocess.run(
        [matrix.bin / args[0], *args[1:]], cwd=ROOT, timeout=60, capture_output=True,
        text=True, env={**os.environ, "NO_COLOR": "1"},
    )
    require(result.returncode == status,
            f"Unexpected exit {result.returncode} for {args[1]}: {result.stderr[:250]}")
    return result.stdout


def review(matrix, scope, start, end, monthly, days, *, known=None, entity=None):
    matrix.context = f"{start} to {end} known on {known or end}, entity {entity}"
    args = [*scope, "--from", start, "--as-of", end, "--check"]
    if known:
        args += ["--known-on", known]
    if entity:
        args += ["--entity", entity]
    passed = days[0] > 0 and days[0] == days[1] == days[2]
    pair = []
    for cmd in (("corpospec", "report", "subscriptions", "--format", "json"),
                ("corpospec-report", "subscriptions", "--json")):
        path = matrix.temp / f"report-{matrix.commands}.html"
        report = json.loads(invoke(matrix, *cmd, *args, "--html", path, status=0 if passed else 1))
        require(explorer(path) == report, "Private HTML differs from JSON")
        pair.append(report)
    require(pair[0] == pair[1], "Different subscription reports from the two CLIs")
    require((report["from"], report["as_of"], report["known_on"], report["entity"])
            == (start, end, known or end, entity), "Wrong subscription review scope")
    require(report["passed"] is passed and report["monthly"] == ({"EUR": monthly} if monthly else {})
            and (report["active_days"], report["observed_days"], report["billed_days"]) == days,
            f"Wrong closing commitment or service days for {matrix.context}")
    return report["subscriptions"]


def timeline(matrix, docs):
    scope = matrix.scope("acme")
    require(not review(matrix, scope, "2026-02-19", "2026-02-19", None, (0, 0, 0)), "Early disclosure")
    trial, = review(matrix, scope, TRIAL, "2026-02-28", None, (0, 0, 0))
    require(trial["state"] == "trial" and trial["trial_until"] == START and trial["id"] == SUB + "havel-druck"
            and trial["decisions"] == docs[trial["id"]]["events"][:1]
            and trial["rate"] is None and not trial["periods"], "Unexpected paid rights during trial")
    before = review(matrix, scope, START, END, "3000", (93, 0, 0))
    require(len(before) == 3 and all(not row["periods"] for row in before), "Exposed April filings in March")
    partial = review(matrix, scope, START, "2026-03-30", "3000", (90, 0, 0), known=APRIL)
    require(all(not row["periods"] for row in partial), "Projected completed monthly activity before month end")
    rows = review(matrix, scope, START, END, "3000", (93, 93, 93), known=APRIL, entity=ENTITY)
    for (key, _), row in zip(CUSTOMERS.items(), rows, strict=True):
        require(row["id"] == SUB + key and row["entity"] == ENTITY and row["state"] == "active"
                and row["customer"] == "commercial/customers/" + key and row["contract"] == "legal/contracts/agreements/" + key
                and row["product"] == "product/overview" and row["changes"] == (2 if key == "havel-druck" else 1)
                and row["decisions"] == docs[row["id"]]["events"][:-1]
                and row["renew_on"] == (MAY if key == "mur-atelier" else APRIL)
                and row["rate"] == dict(plan=PLAN, units=1, billing_months=1,
                                        unit_price=dict(minor=100000, scale=2, currency="EUR"))
                and row["active_days"] == row["observed_days"] == row["billed_days"] == 31,
                f"Wrong March service for {key}")
        period, = row["periods"]
        require(period["start"] == START and period["end"] == END and period["recorded_on"] == APRIL
                and period["observation"] == READING + key + "-march" and period["positive_activity"]
                and period["invoice"] == INVOICE + key + "-march" and period["invoice_line"] == 1
                and period["recognition"] == ACCRUAL, f"Wrong service evidence for {key}")
    review(matrix, scope, "2026-03-31", END, "3000", (3, 3, 3), known=APRIL)
    require(not review(matrix, scope, START, END, None, (0, 0, 0), known=APRIL, entity=SUBSIDIARY),
            "Parent sales appeared under the subsidiary")
    rows = review(matrix, scope, START, APRIL, "1000", (94, 93, 93))
    require([row["state"] for row in rows] == ["active", "paused", "cancelled"]
            and [row["active_days"] for row in rows] == [32, 31, 31]
            and [row["changes"] for row in rows] == [3, 2, 2]
            and all(row["decisions"] == docs[row["id"]]["events"] for row in rows)
            and [row["renew_on"] for row in rows] == [MAY, MAY, None]
            and all(row["rate"] is None for row in rows[1:]), "Wrong access after the boundary")
    rows = review(matrix, scope, APRIL, "2026-04-30", "1000", (30, 0, 0))
    require(all(not row["periods"] for row in rows), "Attributed March evidence to April")
    rows = review(matrix, scope, MAY, MAY, None, (0, 0, 0))
    require([row["state"] for row in rows] == ["expired", "expired", "cancelled"], "Renewal inferred")


@contextmanager
def changed(matrix, *documents):
    """JSON is a subset of YAML. Never rewrite a source file or follow a test symlink."""
    root = matrix.temp / "changed"
    originals = {}
    try:
        for record in documents:
            path = root / (record["id"] + ".yaml")
            require(path.resolve() == path and path.is_relative_to(root), "Expected a local test fixture")
            originals[path] = path.read_bytes() if path.exists() else None
            path.write_text(json.dumps(record), encoding="utf-8")
        yield [matrix.temp, "--corpospec-dir", root.name]
    finally:
        for path, data in originals.items():
            if data is None:
                path.unlink(missing_ok=True)
            else:
                path.write_bytes(data)


def counterexamples(matrix, docs):
    shutil.copytree(matrix.examples / "acme", matrix.temp / "changed", symlinks=True)
    target = SUB + "havel-druck"
    reading = READING + "havel-druck-march"
    invoice = INVOICE + "havel-druck-march"
    sub = docs[target]
    period, = sub["periods"]

    def with_period(**edits):
        row = {k: v for k, v in (period | edits).items() if v is not None}
        return dict(sub, periods=[row])

    # Incomplete evidence is reportable but fails the check. A zero is a reading.
    with changed(matrix, with_period(observation=None)) as scope:
        review(matrix, scope, START, END, "3000", (93, 62, 93), known=APRIL)
    with changed(matrix, with_period(invoice=None, invoice_line=None)) as scope:
        review(matrix, scope, START, END, "3000", (93, 93, 62), known=APRIL)
    zero = deepcopy(docs[reading])
    zero["value"]["units"] = 0
    with changed(matrix, zero) as scope:
        rows = review(matrix, scope, START, END, "3000", (93, 93, 93), known=APRIL)
        require(not rows[0]["periods"][0]["positive_activity"], "Misreported zero activity")

    # A hypothetical annual renewal must retain 1,000 / 12 exactly.
    annual = dict(docs[PLAN], id="commercial/plans/annual", billing_period="annual", lock_in_months=12)
    year = deepcopy(sub)
    year["events"][-1]["terms"].update(plan=annual["id"], renew_on="2027-04-01")
    with changed(matrix, year, annual) as scope:
        review(matrix, scope, APRIL, APRIL, "250/3", (1, 0, 0))

    # Break one relationship at a time. Every replacement ID must still resolve
    # and every rejected example must fail specifically in Layer 4.
    split = deepcopy(docs[invoice])
    split["lines"][0].update(quantity=2, unit_price=500)
    late = deepcopy(sub)
    late["events"][0]["trial_until"] = "2026-02-28"
    other = SUB + "duplicate"
    receipt = docs["integrations/runs/havel-druck-march"]
    customer = docs[sub["customer"]]
    charge = docs[invoice]["lines"][0]
    credit = dict(docs[invoice], id=INVOICE + "havel-offset", invoice_number="AC-C26-004",
                  lines=[charge, dict(charge, quantity=-2, total_net=-2000)], total_net=-1000,
                  total_gross=-1000, payments=[], status="issued", journal_entries=[])
    cases = {
        "positive line on a credit": ("non-credit", with_period(invoice=credit["id"]), credit),
        "late onboarding": ("customer onboarding", dict(customer, onboarded_at=MAY)),
        "paid access after closure": ("customer churn", dict(customer, status="churned",
                                                             churned_at="2026-03-20")),
        "customer agreement": ("customer agreement", dict(sub, customer="commercial/customers/sihl-form")),
        "foreign plan": ("subscription entity", dict(docs[PLAN], entity=SUBSIDIARY)),
        "new list price": ("list price", dict(docs[PLAN], base_price_per_period=1050)),
        "one-off price": ("recurring billing interval", dict(docs[PLAN], billing_period="one_off")),
        "swapped bill": ("invoice evidence", with_period(invoice=INVOICE + "mur-atelier-march")),
        "wrong quantity at the same net fee": ("price and quantity", split),
        "swapped activity": ("activity observation", with_period(observation=READING + "sihl-form-march")),
        "claim one line twice": ("invoice line cannot", dict(with_period(observation=None), id=other)),
        "claim one reading twice": ("observation cannot", dict(with_period(invoice=None, invoice_line=None), id=other)),
        "trial already expired": ("expired subscription", late),
        "premature filing": ("service must fall", with_period(recorded_on="2026-03-30")),
        "invoice alone as activity": ("support activity", dict(docs[reading], evidence=[invoice]),
                                      dict(receipt, rows=0, records=[])),
    }
    for name, (message, *edits) in cases.items():
        matrix.context = name
        with changed(matrix, *edits) as scope:
            result = json.loads(invoke(matrix, "corpospec", "validate", *scope, "--format", "json", status=1))
            require(all(layer["passed"] for layer in result["layers"] if layer["layer"] < 4),
                    f"Malformed counterexample for {name}")
            issues = [e for layer in result["layers"] if layer["layer"] == 4 for e in layer["errors"]]
            require(any(message in e for e in issues), f"Missing rejection for {name}: {issues[:2]}")
            # Invalid data must fail even without the optional coverage gate.
            output = invoke(matrix, "corpospec", "report", "subscriptions", *scope, "--format", "json",
                            "--from", START, "--as-of", END, "--known-on", APRIL, status=1)
            require(not output, f"Unexpected partial report for {name}")
    return len(cases)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-subscriptions-") as directory:
        matrix = Matrix(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory).resolve())
        try:
            matrix.context = "ACME pilot terms, usage and settlement"
            docs = records(matrix.examples / "acme")
            sources(docs)
            timeline(matrix, docs)
            rejected = counterexamples(matrix, docs)
            result = dict(passed=True, commands=matrix.commands, subscriptions=len(CUSTOMERS), rejected=rejected)
        except (ValueError, KeyError, TypeError, IndexError, OSError, ArithmeticError, subprocess.SubprocessError) as error:
            result = dict(passed=False, where=matrix.context, error=str(error))
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
