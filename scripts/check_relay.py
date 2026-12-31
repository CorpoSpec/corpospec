#!/usr/bin/env python3
"""Replay Relay's May 2026 fee close. Test every input and assertion offline."""

import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_programs import ACCOUNT, FLOWS, ROOT, Matrix, check, example, require, write

FLOW = FLOWS / "relay.json"
OWNER = "entity/company"
PLAN = "commercial/plans/day-hire"
PRICE = (PLAN, "/brackets/0/unit_price")
OBS = "metrics/observations/may-"
EXECUTION = "operations/executions/may-"
INVOICE = "financials/subledger/invoices-issued/may-"
BANK = "financials/subledger/bank-transactions/may-"
# Reviewed May minutes and pilot policy, independent of the flow program.
# Each depot reports (captured bookings, full reversals, invoice number).
DEPOTS = {"copper-yard": (80, 4, "RM-2026-05-01"), "reed-quay": (40, 2, "RM-2026-05-02")}
HIRE = 100
FEE = 15


def observation(name):
    return OBS + name, "/value/units"


def reviewed_inputs():
    facts = {PRICE: FEE}
    for depot, (count, refunds, _) in DEPOTS.items():
        settled = count - refunds
        facts[observation("captured-bookings-" + depot)] = count
        facts[observation("fully-refunded-bookings-" + depot)] = refunds
        facts[EXECUTION + depot, "/accepted/units"] = settled
        facts[INVOICE + depot, "/total_gross"] = settled * FEE
        facts[BANK + depot, "/amount"] = settled * FEE
    captured = sum(count for count, _, _ in DEPOTS.values())
    reversed_count = sum(refunds for _, refunds, _ in DEPOTS.values())
    settled = captured - reversed_count
    facts[observation("captured-base")] = captured * HIRE
    facts[observation("refunded-base")] = reversed_count * HIRE
    facts[observation("settled-volume")] = settled * HIRE
    facts[observation("host-payouts")] = settled * (HIRE - FEE)
    facts[observation("platform-fees")] = settled * FEE
    facts[observation("refund-rate")] = 100 * reversed_count // captured
    for doc, pointer in list(facts):
        if pointer.endswith("/units"):
            facts[doc, pointer.replace("/units", "/scale")] = 0
    return facts


def verify_scope(matrix, company, facts):
    """Integer bindings alone cannot establish identity, period or currency."""
    cli = matrix.cli
    scope = ["--corpospec-dir", company]
    require(cli("validate", *scope)["passed"], "Invalid company")
    checks = [
        check("pricing-plan", PLAN, entity=OWNER, currency="USD", status="active",
              base_price_per_period=0, **{"brackets.unit_price": FEE, "brackets.from_units": 1}),
        check("bank-account", ACCOUNT, entity=OWNER, **{"accounts.key": "commission",
                                                       "accounts.currency": "USD"}),
    ]
    for depot, (_, _, number) in DEPOTS.items():
        customer = "commercial/customers/" + depot
        checks.extend([
            check("execution", EXECUTION + depot, entity=OWNER, kind="deliver",
                  order="market/orders/may-" + depot, started_on="2026-05-01",
                  completed_on="2026-05-31", item="product/revisions/day-hire",
                  **{"accepted.unit": "hire"}),
            check("invoice-issued", INVOICE + depot, customer=customer, entity=OWNER,
                  invoice_number=number, currency="USD", status="paid", issued_at="2026-05-31",
                  due_at="2026-06-03", **{"payments.bank_transaction": BANK + depot,
                                          "payments.amount": facts[INVOICE + depot, "/total_gross"]}),
            check("bank-transaction", BANK + depot, bank_account=ACCOUNT, account_key="commission",
                  currency="USD", counterparty=customer, reference=number, booking_date="2026-06-02",
                  value_date="2026-06-02", reconciled_to=INVOICE + depot, reconciliation_status="reconciled"),
        ])
    for (doc, path), count in facts.items():
        if path != "/value/units":
            continue
        name = doc.removeprefix(OBS)
        depot = next((d for d in DEPOTS if name.endswith("-" + d)), None)
        metric = name.removesuffix("-" + depot) if depot else name
        unit = "count" if depot else "percentage" if metric == "refund-rate" else "currency"
        fields = {"value.unit": unit, "value.units": count, "value.scale": 0}
        if depot:
            fields.update({"dimensions.name": "depot", "dimensions.value": depot})
        if unit == "currency":
            fields["currency"] = "USD"
        checks.append(check("metric-observation", doc, entity=OWNER, metric="metrics/definitions/" + metric,
                            start="2026-05-01", end="2026-05-31", recorded_on="2026-06-03", **fields))
    stage = dict(id="settle", title="Verify May records by depot", checks=checks)
    plan = write(matrix.temp / "plan.json", dict(version="corpospec.lifecycle/v1", stages=[stage]))
    matched = cli("lifecycle", *scope, "--plan", plan, "--require", "settle")["stages"][0]["checks"]
    require(len(matched) == len(checks) and all(c["matched"] == c["selected"] == 1 for c in matched),
            "Expected one identified record per check")


def calculate(facts):
    """Compute each quantity from its own sources, including contradictory inputs."""
    balances, targets = {}, {}
    captured = refunded = cash = 0
    for depot, (count, reversals, _) in DEPOTS.items():
        bookings = facts[observation("captured-bookings-" + depot)]
        refunds = facts[observation("fully-refunded-bookings-" + depot)]
        captured += bookings
        refunded += refunds
        cash += facts[BANK + depot, "/amount"]
        for kind, value in {
            "delivery-fees": facts[EXECUTION + depot, "/accepted/units"] * facts[PRICE],
            "booking-fees": (bookings - refunds) * facts[PRICE],
            "invoice": facts[INVOICE + depot, "/total_gross"],
            "cash": facts[BANK + depot, "/amount"],
        }.items():
            stock = f"{kind}-{depot}"
            balances[stock] = value
            targets[stock] = (count - reversals) * FEE
    payouts = facts[observation("host-payouts")]
    gross = facts[observation("captured-base")]
    returned = facts[observation("refunded-base")]
    rate, remainder = divmod(100 * refunded, captured)
    require(remainder == 0, "Test mutation would require rounding the booking refund rate")
    balances.update({
        "fees-from-captures": gross - returned - payouts,
        "fees-from-settlements": facts[observation("settled-volume")] - payouts,
        "receipts": cash, "captured": captured * HIRE, "refunded": refunded * HIRE,
        "refund-rate": rate,
        "whole-unit-scales": sum(n for (_, key), n in facts.items() if key.endswith("/scale")),
    })
    for name in ("fees-from-captures", "fees-from-settlements", "receipts"):
        targets[name] = facts[observation("platform-fees")]
    targets.update({"captured": gross, "refunded": returned, "refund-rate": facts[observation("refund-rate")],
                    "whole-unit-scales": 0})
    return balances, targets


def bindings(report):
    return {(f["document"], f["pointer"]): f["value"] for f in report["facts"]}


def verify_receipts(matrix, company, facts):
    matrix.context = "receipt evidence"
    scope = ["--corpospec-dir", company]
    links = matrix.cli("report", "links", *scope, "--check")["links"]

    def targets(source, field):
        return sorted(e["target"].removesuffix(".yaml") for e in links if e["source"] == f"{source}.yaml"
                      for f in e["fields"] if f.startswith(field + "["))

    account = dict(entity=OWNER, unit="USD", account=ACCOUNT)
    ledger = dict(version="corpospec.reconcile/v1", flow="relay-may-fees", scenario="actual",
                  stock="receipts", **account, expected=[], recorded=[])
    evidence = ["knowledge/meetings/2026-06-03-settlement"]
    for depot, (_, _, number) in DEPOTS.items():
        bank, invoice = BANK + depot, INVOICE + depot
        evidence.extend([bank, invoice, EXECUTION + depot])
        require(targets(invoice, "payments") == [bank] and targets(bank, "reconciled_to") == [invoice],
                f"Expected one payment per invoice for {depot}")
        ledger["expected"].append(dict(id=number, period=1, amount=facts[invoice, "/total_gross"]))
        ledger["recorded"].append(dict(id=depot, expected_id=number, period=1, amount=facts[bank, "/amount"],
                                       evidence=bank, **account))
    require(targets(OBS + "platform-fees", "evidence") == sorted(evidence), "Incorrect fee evidence")
    args = ["reconcile", FLOW, "-", *scope]
    require(matrix.cli(*args, data=ledger)["passed"], "Receipts did not reconcile")
    # Keep both deposits intact but credit each to the other invoice.
    a, b = ledger["recorded"]
    a["expected_id"], b["expected_id"] = b["expected_id"], a["expected_id"]
    wrong = matrix.cli(*args, data=ledger, code=1)
    require(not wrong["passed"] and sum(bool(line["differences"]) for line in wrong["lines"]) == 2,
            "An unchanged gross total hid an allocation error")


def verify_run(matrix, root, inputs, changed_check=None):
    balances, targets = calculate(inputs)
    source, data = FLOW, None
    if changed_check:
        data = example("relay.json")
        source = "-"
        targets[changed_check] += 1
        for test in data["scenarios"][0]["checks"]:
            if test["stock"] == changed_check:
                # Keep the original fact bound even if only this check reads it.
                for bound in ("min", "max"):
                    value = test[bound]
                    test[bound] = (value + 1 if isinstance(value, int) else
                                   {"calc": [{"fact": value}, {"literal": 1}, "add"]})
    failures = {k for k in targets if targets[k] != balances[k]}
    report = matrix.cli("flow", "run", source, "--corpospec-dir", root, data=data, code=int(bool(failures)))
    require(len(report["facts"]) == len(inputs) == 29 and bindings(report) == inputs,
            "The 29 source bindings differ from the expected inputs")
    units = {key: "USD" for key in balances}
    units.update({"whole-unit-scales": "places", "refund-rate": "percent"})
    require(report["id"] == "relay-may-fees" and report["period_unit"] == "settlement-cycle"
            and report["units"] == units, "Wrong cycle or units")
    run, = report["runs"]
    period, = run["periods"]
    require(run["scenario"] == "actual" and not run["pending"] and period["period"] == 1
            and period["balances"] == balances, "Settlement balances differ")
    expected = {key: dict(period=1, stock=key, min=n, max=n, actual=balances[key], passed=key not in failures)
                for key, n in targets.items()}
    require(len(run["checks"]) == len(expected) == 15
            and {c["stock"]: c for c in run["checks"]} == expected, "Incorrect May assertion results")
    return report


def mutations(matrix, company, facts):
    copy = matrix.temp / "changed"
    shutil.copytree(company, copy, symlinks=True)

    @contextmanager
    def changed(edits):
        originals = {}
        try:
            for (doc, pointer), value in edits.items():
                path = copy / f"{doc}.yaml"
                require(path.resolve(strict=True).is_relative_to(copy), "Expected a local test fixture")
                field = pointer.rsplit("/", 1)[1]
                before = f"{field}: {facts[doc, pointer]}"
                raw = path.read_text(encoding="utf-8")
                originals.setdefault(path, raw)
                require(raw.count(before) == 1, f"Update the mutation for {doc} {pointer}")
                path.write_text(raw.replace(before, f"{field}: {value}"), encoding="utf-8")
            yield verify_run(matrix, copy, facts | edits)
        finally:
            for path, raw in originals.items():
                path.write_text(raw, encoding="utf-8")

    for key, value in facts.items():
        doc, pointer = key
        matrix.context = f"binding {doc} {pointer}"
        # Preserve integer percentage arithmetic so the failed checks are reported.
        delta = 1
        if pointer == "/value/units":
            if "captured-bookings" in doc:
                delta = 30
            elif "fully-refunded-bookings" in doc:
                delta = 6
        with changed({key: value + delta}) as report:
            require(any(not c["passed"] for c in report["runs"][0]["checks"]), "Unchallenged input")

    for stock in calculate(facts)[1]:
        matrix.context = f"assertion {stock}"
        verify_run(matrix, company, facts, changed_check=stock)

    # Reassigning receipts or invoices leaves the batch total unchanged.
    for prefix, pointer in [(BANK, "/amount"), (INVOICE, "/total_gross")]:
        matrix.context = f"depot swap {prefix}"
        a, b = [(prefix + name, pointer) for name in DEPOTS]
        with changed({a: facts[b], b: facts[a]}) as report:
            checks = report["runs"][0]["checks"]
            require(sum(not c["passed"] for c in checks) == 2, "Expected two depot differences")

    # Moving one fully reversed booking changes both gross counts and neither
    # net quantity. All 15 arithmetic assertions pass. The independent source
    # review must still reject the reassignment of the underlying evidence.
    matrix.context = "offsetting capture and refund"
    edits = {}
    for kind in ("captured-bookings", "fully-refunded-bookings"):
        for host, delta in zip(DEPOTS, (1, -1), strict=True):
            key = observation(f"{kind}-{host}")
            edits[key] = facts[key] + delta
    with changed(edits) as report:
        require(all(c["passed"] for c in report["runs"][0]["checks"]) and bindings(report) != facts,
                "Expected unchanged net checks but changed depot counts")
        review = matrix.cli("lifecycle", "--corpospec-dir", copy, "--plan", matrix.temp / "plan.json",
                            "--require", "settle", code=1)
        require(sum("value.units" in c["failed_fields"] for c in review["stages"][0]["checks"]) == 4,
                "Missed a change in raw depot counts")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="relay-may-") as directory:
        matrix = Matrix(args.bin_dir.resolve() / "corpospec", args.examples_root.resolve(), Path(directory))
        try:
            company = matrix.examples / "relay"
            matrix.context = "Relay May close"
            facts = reviewed_inputs()
            verify_scope(matrix, company, facts)
            report = verify_run(matrix, company, facts)
            verify_receipts(matrix, company, bindings(report))
            mutations(matrix, company, facts)
            run = report["runs"][0]
            result = dict(passed=True, facts=len(facts), assertions=len(run["checks"]),
                          balances=run["periods"][0]["balances"], commands=matrix.commands,
                          expected_cli_failures=matrix.negatives)
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = dict(passed=False, where=matrix.context, error=str(error))
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
