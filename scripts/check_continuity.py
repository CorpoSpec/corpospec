#!/usr/bin/env python3
"""Replay ACME's April exercise, incident review and service credit checks offline."""

import argparse
from contextlib import contextmanager
from datetime import datetime, timedelta
from decimal import Decimal
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from check_programs import FLOWS, ROOT, Matrix, require

PLAN = FLOWS / "continuity/plan.json"
RECORDS = {
    "service": "operations/services/api",
    "bcp": "operations/bcp/customer-comms-outage",
    "notice": "operations/runbooks/customer-comms",
    "process": "operations/processes/incident-response-drill",
    "dr": "operations/dr/postgres-prod",
    "failover": "operations/runbooks/postgres-failover",
    "incident": "operations/incidents/2026-04-015-api-degradation",
    "index": "operations/changes/cr-2026-04-001-postgres-index",
    "upgrade": "operations/changes/cr-2026-04-002-rds-upgrade",
    "meeting": "knowledge/meetings/2026-04-29-run-creation",
    "kpi": "metrics/kpis/run-creation-p99",
    "enterprise": "operations/slas/enterprise-2026",
    "pro": "operations/slas/pro-2026",
}
SUMMARY = "operations/bcp/2026-04-08-tabletop.md"
DECISION = "governance/decisions/0032-run-latency-check.md"


def records(root):
    # The lifecycle language covers integer, boolean and string predicates.
    # Use the PDF toolchain's YAML reader for indexed rows and decimal results.
    # No record controls a filename or supplies executable Typst code.
    files = [f"{name}.yaml" for name in RECORDS.values()]
    for path in [*files, SUMMARY, DECISION]:
        item = root / path
        require(item.resolve(strict=True).is_relative_to(root) and item.is_file(),
                f"Expected a local evidence file at {path}")
    parsed = subprocess.run(
        ["typst", "eval", "--root", ".", "--format", "json", "--input", "paths=" + ",".join(files),
         'sys.inputs.paths.split(",").map(path => yaml(path))'],
        cwd=root, text=True, capture_output=True, timeout=30, check=True,
    )
    docs = dict(zip(RECORDS, json.loads(parsed.stdout, parse_float=Decimal), strict=True))
    require(all(v["entity"] == "entity/acme-corp" for v in docs.values()), "Wrong operating entity")
    return docs


def one(rows, field, value):
    found = [row for row in rows if row[field] == value]
    require(len(found) == 1, f"Expected a single {field} matching {value}")
    return found[0]


def drills(docs):
    dr, run = docs["dr"], docs["failover"]
    test = one(dr["tests"], "conducted_on", "2026-04-01")
    require(dr["system"] in docs["service"]["asset_refs"] and run["id"] == dr["failover_runbook"]
            and dr["owner"] == run["owner"] == docs["service"]["owner"], "Wrong recovery scope")
    times = (test["measured_rto_hours"], dr["rto_target_hours"],
             test["measured_rpo_minutes"], dr["rpo_target_minutes"])
    require(times == (Decimal("1.2"), 4, 7, 15) and times[0] <= times[1] and times[2] <= times[3],
            "Recovery exercise measurements or objectives changed")
    execution = one(run["recent_executions"], "executed_at", test["conducted_on"])
    require(execution["successful"] and not execution.get("incident_ref")
            and execution["mttr_minutes"] == Decimal("4.5"), "Unexpected failover execution")
    bcp, notice = docs["bcp"], docs["notice"]
    tabletop = one(bcp["tests"], "conducted_on", notice["last_drilled"])
    require(tabletop["kind"] == "tabletop" and tabletop["report_ref"] == SUMMARY
            and tabletop["conducted_by"] == notice["owner"] == bcp["owner"]
            and tabletop["conducted_on"] < docs["process"]["last_modeled_on"]
            and notice["next_drill_due"] == bcp["next_review_due"] and not notice["recent_executions"],
            "A tabletop and a production execution require different evidence")


def instant(time):
    return datetime.fromisoformat(time.replace("Z", "+00:00"))


def response(docs):
    event, change, kpi = docs["incident"], docs["index"], docs["kpi"]
    declaration, notice, approval, completed, verified, recovery = event["timeline"]
    require("Declared" in declaration["note"] and "status page" in notice["note"]
            and "contacted the enterprise accounts" in notice["note"]
            and notice["actor"] == recovery["actor"] == docs["notice"]["owner"]
            and declaration["actor"] == event["incident_commander"] == change["implementer"]
            and approval["actor"] == one(change["approvals"], "approved", True)["approver"],
            "Missing incident roles or notice evidence")
    limits = [int(n) for n in re.findall(r"within (\d+) minutes", docs["bcp"]["mbco"])]
    elapsed = instant(notice["at"]) - instant(declaration["at"])
    require(limits == [15, 30] and all(timedelta() <= elapsed <= timedelta(minutes=n) for n in limits),
            "The status page and enterprise contacts have separate notice deadlines")
    require(declaration["at"] == "2026-04-15T09:20:00Z" and elapsed == timedelta(minutes=11)
            and all(row["at"][:10] == event["detected_at"] for row in event["timeline"])
            and instant(notice["at"]) <= instant(approval["at"]) == instant(change["scheduled_for"])
            and instant(approval["at"]) <= instant(completed["at"]) == instant(change["implemented_at"])
            and instant(verified["at"]) == instant(change["verified_at"]) < instant(recovery["at"])
            and instant(verified["at"]) - instant(completed["at"]) == timedelta(minutes=10),
            "Incident clock and approved change disagree")
    require(change["affected_systems"] == [docs["dr"]["system"]] and not event.get("runbook_refs")
            and "without a database failover" in event["summary"], "Unexpected failover claim")
    # These are summary figures. The underlying time series is outside the example.
    before, = re.findall(r"latency of ([\d.]+) seconds", event["summary"])
    after, = re.findall(r"restored the route to (\d+) ms", event["summary"])
    target, = re.findall(r"below the (\d+) ms recovery", verified["note"])
    require(Decimal(before) * 1000 == 8200 and int(after) == 320 <= int(target) == kpi["target_value"]
            and f"fell to {after} ms" in change["impact_assessment"]
            and kpi["data_source"] == docs["notice"]["dashboard_ref"]
            and kpi["effective_from"] == docs["meeting"]["held_on"] > event["resolved_at"],
            "Incident latency, recovery threshold or later monitoring decision changed")
    return int(elapsed.total_seconds() // 60), int(after)


def credits(docs):
    expected = {"enterprise": ("99.92", "99.95", 500, 10), "pro": ("99.93", "99.9", 800, 0)}
    require(sorted(docs["kpi"]["linked_slas"]) == sorted(docs[name]["id"] for name in expected),
            "The KPI must identify both service plans")
    result = {}
    for name, (actual, target, millis, credit) in expected.items():
        terms = docs[name]
        uptime = one(terms["slis"], "kind", "availability")
        latency = one(terms["slis"], "kind", "latency")
        backed = one(terms["slos"], "backed_by_sla", True)
        require(backed["sli_key"] == uptime["key"] and backed["window"] == "calendar_month"
                and backed["target_pct"] == Decimal(target)
                and latency["percentile"] == 99 and latency["latency_threshold_ms"] == millis
                and not one(terms["slos"], "sli_key", latency["key"])["backed_by_sla"],
                f"{name} must price availability separately from latency")
        row = one(terms["period_history"], "period_start", "2026-04-01")
        require(terms["effective_from"] <= row["period_start"] < row["period_end"]
                == "2026-04-30" <= terms["effective_to"] and row["actual_pct"] == Decimal(actual),
                f"{name} April measurement or contract window changed")
        # Each qualifying tier quotes the whole credit. They do not add.
        rate = max((tier["credit_pct"] for tier in terms["credit_tiers"]
                    if row["actual_pct"] <= tier["breach_threshold_pct"]), default=0)
        owed = min(rate, terms["credit_cap_pct"])
        require(row["breached"] == (row["actual_pct"] < backed["target_pct"])
                and owed == credit == (row.get("credit_pct_owed") or 0),
                f"{name} availability and service credit disagree")
        result[name] = int(owed)
    return result


def review(docs, rates):
    event, meeting, upgrade = docs["incident"], docs["meeting"], docs["upgrade"]
    require(event["postmortem_ref"] == meeting["minutes_ref"] == DECISION
            and upgrade["bdr_ref"] + ".md" == DECISION and upgrade["status"] == "approved"
            and not upgrade.get("implemented_at") and not upgrade.get("verified_at"),
            "The review authorized a future upgrade without recording it as completed")
    regression, action = event["corrective_actions"]
    a3 = one(meeting["action_items"], "id", "A3")
    require(action["tracker_ref"] == RECORDS["meeting"] + ".yaml"
            and action["owner"] == a3["owner"] == docs["enterprise"]["owner"]
            and action["completed"] and a3["completed"] and regression["completed"]
            and regression["completed_on"] == "2026-04-21" < meeting["held_on"] < "2026-04-30"
            and "2026-04-30" < a3["completed_on"] == action["completed_on"] == "2026-05-04"
            and action["due_date"] == a3["due_date"] == "2026-05-05"
            and event["sla_credit_pct"] == rates["enterprise"] and rates["pro"] == 0,
            "The credit review must follow April close and agree with action A3")


def challenges(matrix, company):
    root = matrix.temp / "changed"
    shutil.copytree(company, root, symlinks=True)
    scope = ["--corpospec-dir", root]

    @contextmanager
    def replace(name, before, after):
        path = root / f"{RECORDS[name]}.yaml"
        require(path.resolve(strict=True).is_relative_to(root), "Challenge must stay in the copy")
        original = path.read_text(encoding="utf-8")
        require(original.count(before) == 1, f"Update challenge for {name}")
        path.write_text(original.replace(before, after), encoding="utf-8")
        try:
            yield
        finally:
            path.write_text(original, encoding="utf-8")

    for name, before, after, reason in [
        ("dr", "measured_rto_hours: 1.2", "measured_rto_hours: 4.1", "reports a pass"),
        ("dr", "measured_rpo_minutes: 7.0", "measured_rpo_minutes: 16.0", "reports a pass"),
        ("bcp", "rto_hours: 1", "rto_hours: 5", "within mtpd_hours"),
        ("notice", "ordinal: 2", "ordinal: 1", "strictly ascending"),
        ("enterprise", "credit_pct_owed: 10.0", "credit_pct_owed: 25.0", "capped availability"),
        ("pro", "actual_pct: 99.93", "actual_pct: 99.89", "backed availability"),
        ("incident", "sla_credit_triggered: true", "sla_credit_triggered: false", "triggered credit"),
    ]:
        with replace(name, before, after):
            invalid = matrix.cli("validate", *scope, code=1)
            require(any(reason in e for layer in invalid["layers"] for e in layer["errors"]),
                    f"Did not reject {name} for {reason}")

    with replace("bcp", RECORDS["notice"], RECORDS["failover"]):
        held = matrix.cli("lifecycle", *scope, "--plan", PLAN, "--require", "credits", code=1)
        require(any("runbook_ref" in c["failed_fields"] for s in held["stages"] for c in s["checks"]),
                "A database runbook satisfied customer communications")

    # Structurally valid changes still alter the historical conclusions.
    for name, before, after, check, reason in [
        ("incident", "T09:31:00Z", "T09:36:00Z", response, "notice deadlines"),
        ("incident", "to 320 ms", "to 360 ms", response, "recovery threshold"),
        ("meeting", "2026-05-04", "2026-04-29", lambda d: review(d, credits(d)), "action A3"),
    ]:
        with replace(name, before, after):
            rejected(check, records(root), reason)
    with replace("enterprise", "backed_by_sla: true", "backed_by_sla: false"), \
            replace("enterprise", "backed_by_sla: false\ncredit_tiers:", "backed_by_sla: true\ncredit_tiers:"):
        rejected(credits, records(root), "price availability")


def rejected(check, docs, reason):
    try:
        check(docs)
    except ValueError as error:
        require(reason in str(error), f"Unexpected rejection for {reason}")
        return
    raise ValueError(f"Missed change to {reason}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="continuity-") as directory:
        matrix = Matrix(args.bin_dir.resolve() / "corpospec", args.examples_root.resolve(), Path(directory))
        try:
            company = matrix.examples / "acme"
            scope = ["--corpospec-dir", company]
            matrix.context = "ACME evidence"
            matrix.cli("validate", *scope)
            matrix.cli("report", "links", *scope, "--require-connected")
            run = matrix.cli("lifecycle", *scope, "--plan", PLAN, "--require", "credits")
            require(all(s["status"] == "observed" for s in run["stages"]), "Incomplete continuity plan")
            docs = records(company)
            drills(docs)
            minutes, millis = response(docs)
            rates = credits(docs)
            review(docs, rates)
            matrix.context = "challenge cases"
            challenges(matrix, company)
            result = dict(passed=True, minutes_to_notice=minutes, recovered_p99_ms=millis,
                          april_credit_pct=rates, commands=matrix.commands, expected_cli_failures=matrix.negatives)
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = dict(passed=False, where=matrix.context, error=str(error))
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
