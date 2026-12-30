#!/usr/bin/env python3
"""Exercise offline programs against the eight published company examples.

Build corpospec-cli first. --examples-root can point at the site export.
Companion programs come from this checkout. Only temporary files are created.
Process histories simulate observations. Dispatch only previews a local grant.
"""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FLOWS = ROOT / "examples/flows"
ACCOUNT = "financials/bank-accounts"
# Fixture expectations, in whole currency units. ACME reports an aggregate
# March movement. The other companies have individual paid invoice records.
CASES = {
    "acme": ("acme-corp", "USD", "2026-03", -355000),
    "creator-acme": ("creator-acme", "USD", "pipelineco-q3", 18500),
    "fieldwork": ("fieldwork", "USD", "baseline-survey", -6000),
    "forge": ("company", "USD", "ff-0521", 29520),
    "relay": ("company", "USD", "may-copper-yard", 1140),
    "roastery": ("company", "USD", "hr-0923", 7680),
    "studio": ("studio", "USD", "mill-survey", 24000),
    "swim": ("company", "EUR", "spring-quay-trust", 600),
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def write(path, value):
    path.write_text(json.dumps(value), encoding="utf-8")
    return path


def example(name):
    return json.loads((FLOWS / name).read_bytes())


def check(schema, document, **fields):
    return dict(schema=schema, scope="all", select=[dict(field="id", value=document)],
                tests=[dict(test="equals", field=k, value=v) for k, v in fields.items()])


class Matrix:
    def __init__(self, binary, examples, temp):
        self.binary = binary
        self.examples = examples
        self.temp = temp
        self.commands = 0
        self.negatives = 0
        self.context = "contracts"

    def cli(self, *args, data=None, code=0, reject=None):
        """Unmet checks return the failed report. Invalid inputs return no report."""
        self.commands += 1
        if reject is not None:
            code = 1
        self.negatives += code != 0
        result = subprocess.run(
            [self.binary, *args, "--format", "json"], cwd=self.temp, timeout=30,
            input=json.dumps(data) if data is not None else "", text=True, capture_output=True,
            env={**os.environ, "NO_COLOR": "1"},
        )
        require(result.returncode == code,
                f"{args} returned {result.returncode} instead of {code}. {result.stderr[:300]}")
        if reject is not None:
            require(not result.stdout and reject in result.stderr,
                    f"Expected rejection for {args}. {result.stderr[:300]}")
            return None
        return json.loads(result.stdout)

    def contracts(self):
        for command, title in [
            (("flow", "schema"), "Flow"), (("group", "schema"), "Group"),
            (("reconcile", "--schema"), "Ledger"), (("reconcile", "--portfolio-schema"), "Portfolio"),
        ]:
            schema = self.cli(*command)
            require(schema["title"] == title and not schema["additionalProperties"], title)
        for option, keys in [
            ("--schema", {"action", "grant", "request", "receipt"}),
            ("--provider-schema", {"work", "confirmation"}),
        ]:
            schemas = self.cli("dispatch", option)
            require(schemas.keys() == keys and all(not s["additionalProperties"] for s in schemas.values()),
                    f"Incomplete dispatch {option}")

    def company(self, name):
        self.context = name
        owner, unit, key, amount = CASES[name]
        entity = f"entity/{owner}"
        scope = dict(entity=entity, unit=unit, account=ACCOUNT)
        checks = [check("bank-account", ACCOUNT, entity=entity)]
        if name == "acme":
            source = evidence = f"financials/actuals/{key}"
            prior = "financials/actuals/2026-02"
            cash = "/balance_sheet/assets/cash_and_equivalents"
            opening = dict(document=prior, pointer=cash)
            movement = dict(document=source, pointer="/custom/monthly_net_burn")
            close = dict(document=source, pointer=cash)
            checks.extend([
                check("financial-model", prior, entity=entity, currency=unit),
                check("financial-model", source, entity=entity, currency=unit,
                      **{"cash_flow.net_change": amount}),
            ])
        else:
            direction = "issued" if amount > 0 else "received"
            source = f"financials/subledger/invoices-{direction}/{key}"
            evidence = f"financials/subledger/bank-transactions/{key}"
            checks.extend([
                check(f"invoice-{direction}", source, entity=entity, currency=unit,
                      status="paid", total_gross=abs(amount),
                      **{"payments.bank_transaction": evidence, "payments.amount": abs(amount)}),
                check("bank-transaction", evidence, currency=unit, amount=amount,
                      reconciliation_status="reconciled", reconciled_to=source, bank_account=ACCOUNT),
            ])
            # Isolate one transaction. Fund a payable with exactly its face value.
            opening, close = max(0, -amount), max(0, amount)
            movement = dict(document=source, pointer="/total_gross")

        # The flow accepts unsigned quantities. Check the signed movement, scope
        # and links independently against the source records before reconciliation.
        stage = dict(id="settle", title="Verify the cash movement", after=[], checks=checks)
        plan = dict(version="corpospec.lifecycle/v1", stages=[stage])
        observed = self.cli("lifecycle", self.examples.parent, "--corpospec-dir",
                            f"{self.examples.name}/{name}", "--plan", write(self.temp / "plan.json", plan),
                            "--require", "settle")["stages"][0]
        require(observed["status"] == "observed" and len(observed["checks"]) == len(checks)
                and all(c["matched"] == c["selected"] == 1 for c in observed["checks"]),
                f"Expected one matching record for each {name} check")

        rule = dict(id="settle", limit=1)
        rule["outputs" if amount > 0 else "inputs"] = [dict(stock="cash", amount=movement)]
        scenario = dict(id="actual", periods=1, checks=[dict(period=1, stock="cash", min=close, max=close)])
        flow = dict(version="corpospec.flow/v1", id=name, period_unit="month",
                    stocks=[dict(id="cash", unit=unit, opening=opening)], rules=[rule], scenarios=[scenario])
        directory = ["--corpospec-dir", self.examples / name]
        report = self.cli("flow", "run", "-", *directory, data=flow)
        require({**movement, "value": abs(amount)} in report["facts"]
                and report["runs"][0]["checks"][0]["passed"], "Incorrect source amount")
        if name == "acme":
            require(report["runs"][0]["checks"][0]["actual"] == 7300000, "Incorrect March cash")

        ledger = dict(version="corpospec.reconcile/v1", flow=name, scenario="actual", stock="cash", **scope,
                      expected=[dict(id="expected", period=1, amount=amount)],
                      recorded=[dict(id="entry", period=1, amount=amount, expected_id="expected",
                                     evidence=evidence, **scope)])
        args = ["reconcile", write(self.temp / "flow.json", flow), "-", *directory]
        match = self.cli(*args, data=ledger)
        totals = dict(inflow=max(amount, 0), outflow=max(-amount, 0))
        require(match["passed"] and match["periods"] == [
            dict(period=1, projected=totals, recorded=totals, expected=totals)
        ], "Incorrect gross reconciliation")
        ledger["recorded"][0]["amount"] += 1
        changed = self.cli(*args, data=ledger, code=1)
        require(not changed["passed"] and changed["lines"][0]["differences"] == ["amount"],
                "Expected a one-unit discrepancy")
        return dict(source=source, evidence=evidence, amount=amount, unit=unit)

    def process(self):
        self.context = "process"
        completed = []
        events = self.temp / "history.json"

        def replay(source, log, end):
            self.context = source.stem
            result = self.cli("process", source, write(events, log), "--require-end", end)
            require(result["status"] == "complete" and result["end"] == end and not result["next"]
                    and [t["evidence"] for t in result["trace"]] == [e["evidence"] for e in log["events"]],
                    "Unexpected terminal state or incomplete evidence")
            completed.append(source.stem)
            prefix = {**log, "events": log["events"][:-1]}
            pending = self.cli("process", source, write(events, prefix), "--require-complete", code=1)
            require(pending["status"] == "pending" and pending["end"] is None and pending["next"],
                    "Accepted an incomplete process")
            return result

        for name in ("parallel-release", "rework-release"):
            source = FLOWS / f"{name}.yaml"
            log = example(f"{name}.json")
            result = replay(source, log, "released")
            if name == "rework-release":
                require({r["flow"]: r["used"] for r in result["rework"]} == {"remeasure": 1, "repack": 1},
                        "Rework count differs")
            else:
                log["events"][-1]["flow"] = "rework"
                held = self.cli("process", source, write(events, log), "--require-end", "released", code=1)
                require(held["status"] == "complete" and held["end"] == "held", "Wrong terminal branch")

        # Synthetic observations exercise actual site maps, without sending
        # messages, running procedures or implying any real approval took place.
        paths = {
            ("acme", "incident-response-drill", "close"): [
                ("scope", "vp-engineering"), ("exposure", "ciso", "flow-6"),
                ("status", "vp-sales"), ("escalate", "ciso"),
                ("merge", "ciso", "flow-10"), ("notify", "vp-sales"),
            ],
            ("acme", "release-train", "close"): [
                ("assign", "vp-engineering"), ("cover", "ceo", "flow-4"), ("notice", "vp-sales"),
                ("deploy", "vp-engineering"), ("gate", "vp-engineering", "flow-8"),
                ("accepted", "vp-engineering"), ("merge", "vp-engineering", "flow-11"),
            ],
            ("roastery", "roast-to-order", "end"): [
                ("receive", "dispatch-lead"), ("roast", "head-roaster"),
                ("release", "head-roaster", "flow-5"), ("retail", "shop-lead"),
                ("delivery", "dispatch-lead"),
            ],
        }
        cyclic = [("acme", "payroll"), ("forge", "sleeve-lot")]
        for (company, name, end), steps in paths.items():
            process = f"operations/processes/{name}"
            log = dict(version=3, process=process, revision="1.0.0", events=[])
            for node, role, *flow in steps:
                event = dict(node=node, role=f"people/roles/{role}", evidence=f"knowledge/artefacts/drill-{node}")
                if flow:
                    event["flow"] = flow[0]
                log["events"].append(event)
            replay(self.examples / company / f"{process}.yaml", log, end)
        for company, name in cyclic:
            self.context = name
            process = f"operations/processes/{name}"
            log = dict(version=3, process=process, revision="1.0.0", events=[])
            self.cli("process", self.examples / company / f"{process}.yaml", write(events, log),
                     reject="Invalid process map. Remove cycles and disconnected nodes.")
        return dict(completed=completed, rejected_cycles=[name for _, name in cyclic])

    def flows(self):
        closing = {
            "factory": [19200, 28800],
            "subscription": [112500, 73500, 22500],
            "order-to-cash": [600, 2200, 3600, 13200],
            "sponsorship": [24000, 12000],
        }
        for stem, expected in closing.items():
            self.context = stem
            args = [FLOWS / f"{stem}.json"]
            if stem == "sponsorship":
                self.cli("flow", "run", *args, reject="cannot bind creator/sponsorships/2026-q2-techbrand")
                args.extend(["--corpospec-dir", self.examples / "creator-acme"])
            run = self.cli("flow", "run", *args)
            compare = self.cli("flow", "compare", *args)
            require(run["runs"] == compare["runs"]
                    and all(c["passed"] for r in run["runs"] for c in r["checks"])
                    and [r["periods"][-1]["balances"]["cash"] for r in run["runs"]] == expected,
                    "Unexpected closing cash or scenario differences")
            require(compare["baseline"] == run["runs"][0]["scenario"]
                    and [r["delta"]["cash"] for r in compare["alternatives"]] ==
                    [v - expected[0] for v in expected[1:]], "Incorrect cash comparison")
        self.context = "unmet target"
        program = example("factory.json")
        program["scenarios"][0]["checks"][0].update(min=7, max=7)
        failed = self.cli("flow", "run", "-", data=program, code=1)
        require(not failed["runs"][0]["checks"][0]["passed"], "Expected unmet delivery target")
        return {name: len(amounts) for name, amounts in closing.items()}

    def group(self):
        self.context = "group"
        group = FLOWS / "group-distribution.json"
        report = self.cli("group", "run", group)
        compiled = self.cli("group", "compile", group)
        ported = self.cli("flow", "compare", "-", data=compiled)
        cash = [r["periods"][-1]["consolidated"]["cash"]["USD"] for r in report["runs"]]
        require(cash == [29, 38] and len(ported["runs"]) == 2, "Incorrect consolidated cash")
        for run, other in zip(report["runs"], ported["runs"]):
            require(run["scenario"] == other["scenario"] and
                    [{k.replace(".", "--"): v for k, v in p["balances"].items()} for p in run["periods"]]
                    == [p["balances"] for p in other["periods"]], "Compiled per-owner balances differ")
        target = example("group-distribution.json")
        target["entities"][1]["scenarios"][0]["checks"][0]["min"] = 4
        failed = self.cli("group", "run", "-", data=target, code=1)
        require(not failed["runs"][0]["checks"][0]["passed"], "Expected an unmet group target")
        for command, ledgers in [
            (["reconcile", FLOWS / "factory.json"], ["reconcile-factory.json", "portfolio-factory.json"]),
            (["group", "reconcile", group], ["group-store-ledger.json", "portfolio-store.json"]),
        ]:
            for file in ledgers:
                self.context = file
                matched = self.cli(*command, FLOWS / file)
                require(matched["passed"] and matched["periods"] and
                        all(p["projected"] == p["expected"] == p["recorded"] for p in matched["periods"]),
                        "Incomplete gross reconciliation")
                ledger = example(file)
                if "accounts" in ledger:
                    # An altered foreign posting must fail even if rounding hides it.
                    ledger["accounts"][1]["recorded"][0]["amount"] += 1
                elif "group" in command:
                    # Preserve the net movement while changing both gross legs.
                    ledger["recorded"][1]["amount"] += 1
                    ledger["recorded"][2]["amount"] -= 1
                else:
                    ledger["recorded"][0]["amount"] += 1
                changed = self.cli(*command, "-", data=ledger, code=1)
                require(not changed["passed"], "Accepted a modified recording")
        return dict(closing_usd=cash, ledgers=4)

    def dispatch(self):
        self.context = "dispatch preview"
        if os.name != "posix":
            self.cli("dispatch", FLOWS / "pick-ticket.json", reject="Dispatch requires a Unix")
            return "unsupported"
        control = self.temp / "control"
        grant = control / "grants/pick-42"
        journal = control / "journal"
        for path in (control, control / "grants", grant, journal, control / "adapters"):
            path.mkdir(mode=0o700)
        for source, target in [
            ("parallel-release.yaml", "map.yaml"), ("parallel-release.json", "history.json"),
            ("group-distribution.json", "group.json"), ("group-store-ledger.json", "ledger.json"),
        ]:
            (grant / target).write_bytes((FLOWS / source).read_bytes())
        action = example("pick-ticket.json")
        write(grant / "grant.json", dict(action=action, approved_by="people/team/operator",
                                         valid_from=1, expires_at=4102444800))
        for path in grant.iterdir():
            path.chmod(0o600)
        # Preview only, with no adapter or delivery flags. A modified native
        # payment can round to the same group amount and still has to fail.
        command = ["dispatch", FLOWS / "pick-ticket.json", "--control", control]
        verified = dict(action=action, status="verified", reference=None)
        require(self.cli(*command) == verified, "Unexpected ledger preview")
        ledger = example("portfolio-store.json")
        write(grant / "ledger.json", ledger)
        require(self.cli(*command) == verified, "Unexpected portfolio preview")
        ledger["accounts"][1]["recorded"][0]["amount"] += 1
        write(grant / "ledger.json", ledger)
        self.cli(*command, reject="The required settlement did not reconcile.")
        require(not any(journal.iterdir()), "Preview wrote a journal record")
        return "verified"

    def run(self):
        self.contracts()
        return dict(passed=True, companies={name: self.company(name) for name in CASES},
                    process=self.process(), scenarios=self.flows(), group=self.group(),
                    dispatch_preview=self.dispatch(), commands=self.commands, expected_failures=self.negatives)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-programs-") as directory:
        matrix = Matrix(args.bin_dir.resolve() / "corpospec", args.examples_root.resolve(), Path(directory))
        try:
            result = matrix.run()
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = dict(passed=False, where=matrix.context, error=str(error))
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
