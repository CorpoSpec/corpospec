#!/usr/bin/env python3
"""Replay reviewed import manifests against the two public company examples.

Build both CLIs and make Typst available first. The manifests stay separate
from the records. Their hashes detect drift against the reviewed examples,
without establishing that the upstream providers delivered every row.
All mutations and exports use disposable copies. No provider calls are made.
"""

import argparse
from copy import deepcopy
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_companies import Matrix, ROOT, explorer, require
from check_confirmations import content, load
from check_subscriptions import invoke

PLANS = ROOT / "examples/flows/imports"
COMMANDS = (("corpospec", "report", "imports", "--format", "json"),
            ("corpospec-report", "imports", "--json"))
PILOT = {"havel-druck": 64, "mur-atelier": 19, "sihl-form": 3}
CHANNEL = "creator/channels/main-channel"
BINDING = "integrations/bindings/berlin-pilot"
READING = "metrics/observations/"
RECEIPT = "integrations/runs/"
INVOICE = "financials/subledger/invoices-issued/"
SALES = "integrations/bindings/invoice-register"
SOURCE = "integrations/sources/invoice-register"
STATEMENT = "integrations/bindings/statement"


class ImportChecks(Matrix):
    accepted_cases = 0
    rejected_cases = 0
    html_reports = 0


def fingerprint(matrix, root, record):
    """Independently encode these integer-valued fixtures, then check the CLI."""
    payload = {key: value for key, value in record.items() if key != "content_hash"}
    expected = "sha256:" + content(payload)
    actual = matrix.cli("content-hash", root / (record["id"] + ".yaml"))
    require(actual["content_hash"] == expected, "Review the canonical record digest")
    return expected


def independent(matrix, company):
    """Derive natural keys from the source contracts, without reading the manifest."""
    root = matrix.examples / company
    creator = company == "creator-acme"
    binding = "integrations/bindings/subscribers" if creator else BINDING
    metric = "metrics/definitions/" + ("subscriber-count" if creator else "workflow-runs")
    source = "integrations/sources/" + ("youtube" if creator else "workflow-runs")
    start = "2026-10-31" if creator else "2026-03-01"
    end = "2026-10-31" if creator else "2026-03-31"
    pairs = ([("channel-october", "subscribers-october")] if creator else
             [(key + "-march", key + "-march") for key in PILOT])
    files = [binding, metric, source] + ([CHANNEL] if creator else [])
    files.extend(RECEIPT + run for run, _ in pairs)
    files.extend(READING + result for _, result in pairs)
    docs = load(root, files)
    require(all(row["id"] == path for path, row in docs.items()), "Review changed record IDs")
    link = docs[binding]
    keys = ["channel.id"] if creator else ["customer", "month_end"]
    fields = docs[source]["data_contract"]["schema"]["fields"]
    require(link["direction"] == "import" and link["target_schema"] == "metric-observation"
            and link["integration"] == docs[metric]["source"]["integration"] == source
            and docs[source]["status"] == "active" and link["key_fields"] == keys
            and set(keys) <= {f["name"] for f in fields if f["required"]},
            "Import scope or contract changed")
    result = {"version": 1, "binding": binding, "binding_hash": fingerprint(matrix, root, link),
              "integration_hash": fingerprint(matrix, root, docs[source]),
              "from": start, "as_of": end, "expected": [], "attempts": []}
    for run_name, observation in pairs:
        run, row = docs[RECEIPT + run_name], docs[READING + observation]
        if creator:
            channel = docs[CHANNEL]
            require(channel["entity_id"] == link["entity"]
                    and channel["statistics"]["subscriber_count"] == 73524
                    and row["dimensions"] == [dict(name="channel", value=link["account"])],
                    "Verify the observed account and subscriber count")
            key = [channel["platform_channel_id"]]
            units = channel["statistics"]["subscriber_count"]
        else:
            customer = observation.removesuffix("-march")
            key = ["commercial/customers/" + customer, row["end"]]
            require(row["dimensions"] == [dict(name="customer", value=key[0])],
                    "Unexpected customer in the source key")
            units = PILOT[customer]
        require(link["entity"] == run["entity"] == row["entity"] and row["metric"] == metric
                and row["start"] == start and row["end"] == row["recorded_on"] == end
                and row["value"] == dict(units=units, unit="count", scale=0)
                and run["binding"] == binding and run["started_on"] == run["finished_on"] == end
                and run["outcome"] == "succeeded" and run["rows"] == 1 and run["rejected"] == 0
                and run["records"] == [row["id"]] and row["evidence"] == [run["id"]],
                "Review the reading, receipt and natural key together")
        result["expected"].append(dict(key=key, record=row["id"],
                                       content_hash=fingerprint(matrix, root, row)))
        result["attempts"].append(dict(run_key=run["run_key"], receipt_hash=fingerprint(matrix, root, run),
                                       accepted=[key], rejected=[]))
    return result


def receipts(root, plan):
    paths = sorted(p.relative_to(root).with_suffix("").as_posix()
                   for p in (root / "integrations/runs").rglob("*.yaml"))
    runs = {run["run_key"]: run for run in load(root, paths).values()
            if run["binding"] == plan["binding"] and plan["from"] <= run["finished_on"] <= plan["as_of"]}
    require(len(runs) == len(plan["attempts"]), "Wrong number of receipts in scope")

    def chronology(entry):
        run = runs[entry["run_key"]]
        return run["finished_on"], run["started_on"], run["run_key"]

    history = sorted(plan["attempts"], key=chronology)
    rejected = set()
    rows = []
    for i, entry in enumerate(history, 1):
        run = runs[entry["run_key"]]
        recovered = len(rejected.intersection(map(tuple, entry["accepted"])))
        rejected.update(map(tuple, entry["rejected"]))
        rows.append(dict(number=i, started_on=run["started_on"], finished_on=run["finished_on"],
                         outcome=run["outcome"], rows=run["rows"], accepted=len(run["records"]),
                         rejected=run["rejected"], recovered=recovered))
    return rows


def compare(matrix, label, root, manifest, *, passes=False, recovered=0, rejections=0, export=False):
    matrix.context = label
    if isinstance(manifest, Path):
        file = manifest
        plan = json.loads(file.read_bytes())
    else:
        file = matrix.temp / "candidate.json"
        plan = manifest
        file.write_text(json.dumps(plan), encoding="utf-8")
    reports = []
    for cmd in COMMANDS:
        args = [".", "--corpospec-dir", root, "--manifest", file, "--check"]
        if export:
            html = matrix.temp / f"imports-{matrix.commands}.html"
            args.extend(["--html", html])
        raw = invoke(matrix, *cmd, *args, status=0 if passes else 1)
        report = json.loads(raw) if raw else None
        if export:
            require(explorer(html) == report, "The offline review differs from JSON")
            matrix.html_reports += 1
            raw += html.read_text(encoding="utf-8")
        for marker in ["commercial/customers/", "UCcreatorAcme", "havel-druck", "AC-P26-",
                       "workflow_api.monthly_usage", "channel-2026", "integrations/runs/",
                       "statement-row-1", "invoice-exception", "sha256:"]:
            require(marker not in raw, "The report exposed source identifiers")
        reports.append(report)
    require(reports[0] == reports[1], "Import adapters disagree")
    report = reports[0]
    # Invalid scope or input can stop before rendering an assessment.
    if not passes:
        require(report is None or report["passed"] is False, "An incorrect import passed")
        matrix.rejected_cases += 1
        return report
    targets = {SALES: "invoice-issued", STATEMENT: "bank-transaction"}
    target = targets.get(plan["binding"], "metric-observation")
    require(report and report["passed"] is True and not report["issues"]
            and report["accepted"] == report["expected"] == len(plan["expected"])
            and report["missing"] == 0 and report["recovered"] == recovered
            and report["rejections"] == rejections and report["attempts"] == receipts(root, plan)
            and report["target_schema"] == target
            and report["from"] == plan["from"] and report["as_of"] == plan["as_of"],
            "Unexpected import coverage or attempt history")
    matrix.accepted_cases += 1
    return report


def sample(matrix, company):
    matrix.context = company
    reviewed = independent(matrix, company)
    manifest = PLANS / (company + ".json")
    require(reviewed == json.loads(manifest.read_bytes()), "Review the source mapping and hashes")
    root = matrix.examples / company
    compare(matrix, company, root, manifest, passes=True, export=True)
    scope = [".", "--corpospec-dir", root, "--manifest", manifest, "--check"]
    text = matrix.run("corpospec", "report", "imports", *scope)
    require(text == matrix.run("corpospec-report", "imports", *scope)
            and "MATCH" in text and str(len(reviewed["expected"])) + " of " in text,
            "Import text reports disagree")
    return reviewed


def adverse(matrix, root, pilot, channel):
    compare(matrix, "wrong company", root, channel)
    duplicate = matrix.temp / "duplicate.json"
    duplicate.write_text('{"version":1,' + json.dumps(pilot)[1:], encoding="utf-8")
    compare(matrix, "duplicate manifest property", root, duplicate)
    candidate = deepcopy(pilot)
    candidate["expected"][0]["record"] += ".yaml"
    compare(matrix, "filename substituted for canonical ID", root, candidate)
    candidate = deepcopy(pilot)
    candidate["attempts"].pop()
    compare(matrix, "receipt omitted from manifest", root, candidate)
    candidate = deepcopy(pilot)
    candidate["attempts"].append(candidate["attempts"][0])
    compare(matrix, "one receipt counted twice", root, candidate)
    candidate = deepcopy(pilot)
    first, second = candidate["expected"][:2]
    for field in ("record", "content_hash"):
        first[field], second[field] = second[field], first[field]
    compare(matrix, "correct overall records assigned to the wrong runs", root, candidate)
    for name, key in [
        ("duplicate key", pilot["expected"][1]["key"]),
        ("missing month", pilot["expected"][0]["key"][:1]),
        ("invalid source date", [pilot["expected"][0]["key"][0], "2026-02-29"]),
        ("blank source key", [" ", "2026-03-31"]),
    ]:
        candidate = deepcopy(pilot)
        candidate["expected"][0]["key"] = key
        candidate["attempts"][0]["accepted"] = [key]
        compare(matrix, name, root, candidate)

    # Offset a customer overstatement with an equal understatement. The
    # aggregate and all links remain valid, but two content hashes change.
    matrix.context = "offset readings"
    changed = {}
    for customer, delta in [("havel-druck", 1), ("mur-atelier", -1)]:
        path = root / (READING + customer + "-march.yaml")
        changed[path] = path.read_bytes()
        units = PILOT[customer]
        old = f"units: {units},".encode()
        require(changed[path].count(old) == 1, "Review the pilot observation")
        path.write_bytes(changed[path].replace(old, f"units: {units + delta},".encode()))
    records = load(root, [r["record"] for r in pilot["expected"]])
    require(sum(row["value"]["units"] for row in records.values()) == 86, "Control total changed")
    matrix.validate(".", "--corpospec-dir", root)
    report = compare(matrix, "offset readings", root, pilot)
    if report:
        require(report["accepted"] == 1 and report["missing"] == 2,
                "A conserved total concealed two changed readings")
    for path, original in changed.items():
        path.write_bytes(original)


def save(root, record):
    path = root / (record["id"] + ".yaml")
    path.write_text(json.dumps(record), encoding="utf-8")


def invoice_plan(matrix, root):
    """Add an invoice register to a temporary copy. Its rows have equal amounts."""
    pilot = load(root, [BINDING])[BINDING]
    contract = dict(owner=pilot["owner"], freshness=dict(schedule="daily", max_staleness_minutes=1440),
                    schema=dict(fields=[dict(name="invoice_number", type="string", required=True)]))
    provider = dict(id=SOURCE, name="Invoice register", system="Local fixture", type="source",
                    status="active", data_contract=contract, outputs=[])
    save(root, provider)
    binding = dict(id=SALES, entity=pilot["entity"], owner=pilot["owner"], integration=SOURCE,
                   account="berlin-register", dataset="issued", direction="import",
                   key_fields=["invoice_number"], target_schema="invoice-issued")
    save(root, binding)
    plan = {"version": 1, "binding": SALES, "binding_hash": fingerprint(matrix, root, binding),
            "integration_hash": fingerprint(matrix, root, provider),
            "from": "2026-03-01", "as_of": "2026-03-31", "expected": []}
    invoices = load(root, [INVOICE + name + "-march" for name in PILOT])
    for i, (path, row) in enumerate(invoices.items(), 1):
        require(row["id"] == path and row["entity"] == binding["entity"]
                and row["invoice_number"] == f"AC-P26-{i:03d}" and row["issued_at"] == "2026-02-23"
                and row["total_gross"] == 1000 and row["currency"] == "EUR", "Review invoice keys")
        plan["expected"].append(dict(key=[row["invoice_number"]], record=path,
                                     content_hash=fingerprint(matrix, root, row)))
    return plan, binding


def attempt(matrix, root, plan, name, day, accepted, rejected, *, started=None, entity="entity/acme-corp"):
    delivery = plan["expected"]
    receipt = dict(id=RECEIPT + name, entity=entity, binding=plan["binding"], run_key=name,
                   started_on=started or day, finished_on=day, rows=len(accepted) + len(rejected),
                   outcome="failed" if not accepted else "partial" if rejected else "succeeded",
                   records=[delivery[i]["record"] for i in accepted], rejected=len(rejected))
    save(root, receipt)
    return dict(run_key=name, receipt_hash=fingerprint(matrix, root, receipt),
                accepted=[delivery[i]["key"] for i in accepted],
                rejected=[delivery[i]["key"] for i in rejected])


def retries(matrix, root):
    matrix.context = "invoice register"
    plan, binding = invoice_plan(matrix, root)
    # This receipt agrees with every ID and revision. None of the invoices
    # had been issued by the claimed finish date. The next case replaces it.
    early = attempt(matrix, root, plan, "invoice-page", "2026-02-20", [0, 1, 2], [])
    premature = {**plan, "from": "2026-02-20", "as_of": "2026-02-20", "attempts": [early]}
    compare(matrix, "receipt predates all three invoices", root, premature)

    # A successful receipt can silently leave a row out. Matching its own
    # row count is insufficient when the reviewed register expects three.
    page = attempt(matrix, root, plan, "invoice-page", "2026-03-03", [0, 1], [])
    missing = dict(plan, attempts=[page])
    compare(matrix, "successful batch omitted an expected row", root, missing)
    narrower = dict(missing, expected=plan["expected"][:2])
    compare(matrix, "only rows in scope", root, narrower, passes=True)
    compare(matrix, "unlisted extra row", root, dict(missing, expected=plan["expected"][:1]))

    batch = attempt(matrix, root, plan, "invoice-page", "2026-03-03", [0, 1], [2])
    retry = attempt(matrix, root, plan, "invoice-retry", "2026-03-04", [2], [])
    plan["attempts"] = [batch, retry]
    matrix.validate(".", "--corpospec-dir", root)
    report = compare(matrix, "partial retry", root, plan,
                     passes=True, recovered=1, rejections=1, export=True)
    require([a["outcome"] for a in report["attempts"]] == ["partial", "succeeded"],
            "A successful retry must not erase the partial attempt")

    incomplete = dict(plan, as_of="2026-03-03", attempts=[batch])
    report = compare(matrix, "still missing at cutoff", root, incomplete)
    if report:
        require(report["missing"] == 1 and report["accepted"] == 2, "Future retry counted too early")
    compare(matrix, "receipt after cutoff", root, dict(plan, as_of="2026-03-03"))

    # Preserve the binding ID, row identities, totals and order. The
    # original manifest must still detect a new source or a redated run.
    source = load(root, [SOURCE])[SOURCE]
    save(root, dict(source, system="Different provider"))
    compare(matrix, "provider changed under the same ID", root, plan)
    save(root, source)
    attempt(matrix, root, plan, "invoice-retry", "2026-03-05", [2], [])
    compare(matrix, "retry moved to another day", root, plan)
    concurrent = attempt(matrix, root, plan, "invoice-retry", "2026-03-04", [2], [],
                         started="2026-03-03")
    compare(matrix, "retry started before rejection was certain", root,
            dict(plan, attempts=[batch, concurrent]))
    attempt(matrix, root, plan, "invoice-retry", "2026-03-04", [2], [])

    # Both bindings are valid. A matching run key in another account cannot
    # satisfy the requested scope, even with a freshly reviewed binding hash.
    other = dict(binding, id="integrations/bindings/other-register", account="other-register")
    save(root, other)
    matrix.validate(".", "--corpospec-dir", root)
    wrong = dict(plan, binding=other["id"], binding_hash=fingerprint(matrix, root, other))
    compare(matrix, "other account without receipts", root, wrong)
    save(root, dict(binding, account="different-register"))
    compare(matrix, "changed binding under the same ID", root, plan)
    save(root, binding)

    # The extra failed attempt changes no delivered record or overall row
    # identity. Both the manifest and the company must still account for it.
    name = "invoice-exception"
    failure = attempt(matrix, root, plan, name, "2026-03-02", [], [0])
    compare(matrix, "silent extra failure", root, plan)
    # Receipt dates, not the order of the JSON entries, determine chronology.
    history = dict(plan, attempts=[retry, batch, failure])
    report = compare(matrix, "failed then partial then complete", root, history,
                     passes=True, recovered=2, rejections=2, export=True)
    require([a["outcome"] for a in report["attempts"]] == ["failed", "partial", "succeeded"],
            "A failed attempt disappeared")
    repeated = attempt(matrix, root, plan, name, "2026-03-02", [], [2])
    compare(matrix, "two rejections before one recovery", root,
            dict(plan, attempts=[repeated, batch, retry]), passes=True, recovered=1, rejections=2)
    same = attempt(matrix, root, plan, name, "2026-03-03", [], [0])
    compare(matrix, "same-day retry has no ordering evidence", root,
            dict(plan, attempts=[same, batch, retry]))
    late = attempt(matrix, root, plan, name, "2026-03-05", [], [0])
    compare(matrix, "rejected after acceptance", root, dict(plan, attempts=[batch, retry, late]))
    duplicate = attempt(matrix, root, plan, name, "2026-03-05", [0], [])
    compare(matrix, "duplicate acceptance", root, dict(plan, attempts=[batch, retry, duplicate]))
    (root / (RECEIPT + name + ".yaml")).unlink()
    compare(matrix, "declared attempt has no receipt", root, history)


def statement(matrix, root):
    """The bank row inherits its entity from the account. Value precedes booking."""
    matrix.context = "bank statement"
    source = "integrations/sources/banking"
    record = "financials/subledger/bank-transactions/havel-druck-march"
    account = "financials/bank-accounts/pilot-eur"
    docs = load(root, [source, record, account])
    require(all(row["id"] == path for path, row in docs.items()), "Review statement record IDs")
    bank, row = docs[account], docs[record]
    require(bank["entity"] == "entity/acme-corp" and row["bank_account"] == account
            and row["account_key"] == bank["accounts"][0]["key"]
            and row["value_date"] == "2026-02-27" and row["booking_date"] == "2026-03-02",
            "Review the booking and value dates together")
    provider = dict(docs[source], status="active")
    save(root, provider)
    binding = dict(id=STATEMENT, integration=source, direction="import", dataset="statement",
                   account=row["account_key"], owner=provider["data_contract"]["owner"],
                   key_fields=["transaction_id"], target_schema="bank-transaction")
    expected = dict(key=["statement-row-1"], record=record, content_hash=fingerprint(matrix, root, row))
    plan = {"version": 1, "binding": STATEMENT, "integration_hash": fingerprint(matrix, root, provider),
            "from": row["value_date"], "as_of": row["booking_date"], "expected": [expected]}
    for label, entity, day, passes in [
        ("statement booked", bank["entity"], row["booking_date"], True),
        ("only value date reached", bank["entity"], row["value_date"], False),
        ("wrong subsidiary", "entity/acme-eu-gmbh", row["booking_date"], False),
    ]:
        # Keep the receipt and binding consistent even for the wrong entity.
        scope = dict(binding, entity=entity)
        save(root, scope)
        plan["binding_hash"] = fingerprint(matrix, root, scope)
        plan["attempts"] = [attempt(matrix, root, plan, "statement-page", day, [0], [], entity=entity)]
        compare(matrix, label, root, plan, passes=passes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-imports-") as directory:
        matrix = ImportChecks(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory))
        try:
            schema = matrix.cli("report", "imports", "--schema")
            require(schema == json.loads(matrix.run("corpospec-report", "imports", "--schema")),
                    "Import manifest schemas disagree")
            require(set(schema["required"]) == {"version", "binding", "binding_hash", "integration_hash",
                                                "from", "as_of", "expected", "attempts"}
                    and "receipt_hash" in schema["$defs"]["Attempt"]["required"],
                    "Review the manifest and receipt contract")
            pilot = sample(matrix, "acme")
            channel = sample(matrix, "creator-acme")
            root = matrix.temp / "pilot"
            shutil.copytree(matrix.examples / "acme", root, symlinks=True)
            require(not any(p.is_symlink() for p in root.rglob("*")), "Expected local fixtures")
            adverse(matrix, root, pilot, channel)
            retries(matrix, root)
            statement(matrix, root)
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            parser.exit(1, f"Import check failed at {matrix.context}. {error}\n")
        print(json.dumps(dict(passed=True, commands=matrix.commands, examples=2,
                              readings=len(pilot["expected"]) + len(channel["expected"]),
                              accepted_cases=matrix.accepted_cases, rejected_cases=matrix.rejected_cases,
                              html_reports=matrix.html_reports)))


if __name__ == "__main__":
    main()
