#!/usr/bin/env python3
"""Compare typed readings and independently encoded, synthetic signed statements.

Compile the workspace first. All altered inputs and exports stay in a temporary
directory. This checker never needs private keys or a network connection.
"""
import argparse
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_companies import Matrix, ROOT, explorer, require
from check_subscriptions import CUSTOMERS, READING, invoke
from example_release import is_v020

FLOWS = ROOT / "examples/flows"
CASES = {
    "fieldwork": ("2026-04-07", 1),
    "acme": ("2026-04-01", 3),
    "creator-acme": ("2026-11-02", 1),
    "forge": ("2026-06-02", 2),
    "roastery": ("2026-10-02", 5),
    "relay": ("2026-06-04", 10),
}
AREA = "sustainability/observations/planted-area"
SURVEY = "metrics/observations/january-response"
PLAN = FLOWS / "measures/fieldwork.json"
CLI = ("corpospec", "report", "confirmations", "--format", "json")
STANDALONE = ("corpospec-report", "confirmations", "--json")


def load(root, paths):
    files = [key + ".yaml" for key in paths]
    for name in files:
        require("," not in name and (root / name).resolve(strict=True).is_relative_to(root),
                "Expected a local reading or metric")
    out = subprocess.run(
        ["typst", "eval", "--root", ".", "--format", "json", "--input", "paths=" + ",".join(files),
         'sys.inputs.paths.split(",").map(path => yaml(path))'],
        cwd=root, check=True, timeout=30, capture_output=True, text=True,
    )
    return dict(zip(paths, json.loads(out.stdout), strict=True))


def content(value):
    return sha256(json.dumps(value, sort_keys=True, ensure_ascii=False,
                             separators=(",", ":")).encode()).hexdigest()


def independent(root, ids, policy):
    docs = load(root, ids)
    targets = sorted({v["metric"] for v in docs.values() if "metric" in v})
    definitions = load(root, targets) if targets else {}
    expected = []
    for key, row in docs.items():
        require(key == row["id"], "Reading identity changed")
        schema = "impact-observation" if "period_end" in row else "metric-observation"
        alias = content(dict(version="corpospec.reading-id/v1", record=key))
        subject = content(dict(version="corpospec.reading/v1", schema=schema,
                               record=row, definition=definitions.get(row.get("metric"))))
        expected.append(dict(type="activity", id="reading-" + alias, entity=row["entity"],
                             date=row.get("end", row.get("period_end")), action="observe-reading",
                             subject="reading/v1/sha256:" + subject, quantity=1, unit="record"))
    return dict(version="corpospec.events/v1", events=expected,
                **{k: policy[k] for k in ("book", "start", "end")})


def sample(matrix, company, v020):
    matrix.context = company
    root = matrix.examples / company
    when, count = CASES[company]
    controls = FLOWS / "confirmations" / company
    policy, bundle = controls / "policy.json", controls / "evidence.json"
    ids = ([AREA] if company == "fieldwork" else
           sorted(str(p.relative_to(root).with_suffix("")) for p in (root / "metrics/observations").glob("*.yaml")))
    if company == "acme":
        # Both releases sign the same three service readings. Only v0.21
        # includes a workforce reading outside the service and trust windows.
        paths = sorted(str(p.relative_to(root).with_suffix(""))
                       for p in (root / "commercial/subscriptions").glob("*.yaml"))
        subscriptions = load(root, paths)
        usage = sorted(period["observation"] for sub in subscriptions.values() for period in sub["periods"])
        service = sorted(f"{READING}{customer}-march" for customer in CUSTOMERS)
        require(usage == service and ids == (service if v020 else sorted([*service, SURVEY])),
                "Review the split between service and survey observations")
        ids = service
    require(len(ids) == count, "Review a changed inventory")
    select = [arg for key in ids for arg in ("--record", key)]
    if company == "fieldwork":
        select = ["--plan", PLAN]
    if company == "acme":
        select = ["--subscriptions"]
    expected = independent(root, ids, json.loads(policy.read_text()))
    scope = [".", "--corpospec-dir", root, "--as-of", when, *select, "--policy", policy]
    inventory = matrix.temp / (company + ".json")
    empty = json.loads(invoke(matrix, *CLI, *scope, "--inventory", inventory, "--check", status=1))
    require(not empty["passed"] and not empty["sources"] and empty["confirmed"] == 0,
            "An unsigned inventory cannot confirm an observation")
    require(json.loads(inventory.read_text()) == expected, "Independent expected events differ")
    verified = matrix.cli("verify-events", inventory, "--as-of", when, "--policy", policy,
                          "--evidence", bundle)
    require(verified["passed"] and len(verified["checks"]) == count, "Native inventory verification")
    previous = None
    for cmd in (CLI, STANDALONE):
        html = matrix.temp / f"{company}-{matrix.commands}.html"
        report = json.loads(invoke(matrix, *cmd, *scope, "--evidence", bundle, "--check", "--html", html, status=0))
        require(explorer(html) == report and (previous is None or previous == report),
                "Confirmation adapters disagree")
        require(report["confirmed"] == count and report["passed"] and not report["unexpected"]
                and [r["record"] for r in report["readings"]] == ids
                and all(r["state"] == "confirmed" and len(r["confirmed_by"]) == 2 for r in report["readings"]),
                "Missing confirmation")
        for marker in ["signature_hex", "public_key_hex", "evidence/survey/", "commercial/customers/",
                       "workflow_api.monthly_usage", "people/team/", "payload"]:
            require(marker not in html.read_text(), "Unexpected private data in exported review")
        previous = report
    return count


def adverse(matrix):
    matrix.context = "signed disagreement"
    controls = FLOWS / "confirmations/fieldwork"
    policy = controls / "policy.json"
    file = controls / "evidence.json"
    root = matrix.examples / "fieldwork"
    scope = [".", "--corpospec-dir", root, "--as-of", CASES["fieldwork"][0], "--record", AREA,
             "--policy", policy, "--check"]

    def fail(*args):
        return json.loads(invoke(matrix, *CLI, *scope, *args, status=1))

    disagree = fail("--evidence", controls / "disagreement.json")
    require(not disagree["passed"] and disagree["readings"][0]["state"] == "contradicted"
            and disagree["readings"][0]["contradicted_by"] == ["landholder"], "Missing disagreement")
    bundle = json.loads(file.read_text())
    short = matrix.temp / "partial.json"
    partial = deepcopy(bundle)
    partial["envelopes"].pop()
    short.write_text(json.dumps(partial))
    row = fail("--evidence", short)["readings"][0]
    require(row["confirmed_by"] == ["trust"] and row["state"] == "partial", "Require both sources")
    previous = matrix.temp / "fieldwork.json"
    before = previous.read_bytes()
    for args in [("--inventory", previous), ("--record", AREA), ("--plan", PLAN),
                 ("--record", "metrics/observations/missing")]:
        require(not invoke(matrix, *CLI, *scope, *args, status=2 if args[0]=="--plan" else 1), "Partial report after invalid request")
    require(previous.read_bytes() == before, "Existing inventory must survive")
    for when in ["2026-04-06", "2026-04-22"]:
        require(not invoke(matrix, *CLI, *[when if v == "2026-04-07" else v for v in scope],
                           "--evidence", file, status=1), "Invalid review date")
    modified = matrix.temp / "invalid.json"
    modified.write_text(json.dumps({"version": "private_marker", "envelopes": []}))
    for command in [CLI, STANDALONE]:
        result = subprocess.run(
            [matrix.bin / command[0], *command[1:], *scope, "--evidence", modified],
            capture_output=True, cwd=ROOT, timeout=60, text=True,
        )
        matrix.commands += 1
        require(result.returncode == 1 and not result.stdout and "private_marker" not in result.stderr,
                "Invalid inputs must not echo statement content")
    bundle["envelopes"][1]["payload"] += " "
    for bad in [json.dumps(bundle), "[]", '{"version":"x","version":"corpospec.evidence/v1","envelopes":[]}']:
        modified.write_text(bad)
        require(not invoke(matrix, *CLI, *scope, "--evidence", modified, status=1),
                "Invalid statement produced a report")
    # Keep the six acres and the budget calculation. A different map is a different claim.
    tree = matrix.temp / "other-map"
    tree.mkdir()
    target = tree / "fieldwork"
    shutil.copytree(root, target)
    area = target / (AREA + ".yaml")
    area.write_text(area.read_text().replace("signed-south-map", "signed-south-map-revision-two"))
    altered = json.loads(invoke(matrix, *CLI, ".", "--corpospec-dir", target, "--as-of", "2026-04-07",
                                "--plan", PLAN, "--policy", policy, "--evidence", file, "--check", status=1))
    require(altered["source_checks"] and altered["readings"][0]["state"] == "contradicted",
            "A different map revision cannot reuse prior observations")
    matrix.context = "same aggregate, different customers"
    root = matrix.temp / "swapped"
    shutil.copytree(matrix.examples / "acme", root)
    controls = FLOWS / "confirmations/acme"
    require(not invoke(matrix, *CLI, ".", "--corpospec-dir", matrix.examples / "acme",
                       "--record", SURVEY, "--as-of", "2026-04-01", "--policy", controls / "policy.json",
                       "--evidence", controls / "evidence.json", "--check", status=1),
            "March subscription confirmations cannot cover a missing or unrelated survey")
    for customer, old, new in [("havel-druck", 64, 19), ("mur-atelier", 19, 64)]:
        path = root / "metrics/observations" / f"{customer}-march.yaml"
        path.write_text(path.read_text().replace(f"units: {old}", f"units: {new}"))
    scope = [".", "--corpospec-dir", root, "--subscriptions", "--as-of", "2026-04-01",
             "--policy", controls / "policy.json", "--evidence", controls / "evidence.json", "--check"]
    report = json.loads(invoke(matrix, *STANDALONE, *scope, status=1))
    require(report["source_checks"] and not report["passed"] and report["confirmed"] == 1
            and sum(int(r["value"]) for r in report["readings"]) == 86
            and [r["state"] for r in report["readings"]] == ["contradicted", "contradicted", "confirmed"],
            "A conserved aggregate concealed customer-level errors")
    # The two companies without applicable readings cannot obtain an empty pass.
    for company in ["studio", "swim"]:
        require(not invoke(matrix, *CLI, ".", "--corpospec-dir", matrix.examples / company, "--as-of",
                           "2026-04-01", "--subscriptions", "--policy", controls / "policy.json",
                           "--check", status=1), "An empty review passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-confirmations-") as directory:
        matrix = Matrix(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory).resolve())
        v020 = is_v020(matrix.examples)
        readings = sum(sample(matrix, name, v020) for name in CASES)
        baseline = matrix.commands
        adverse(matrix)
        print(json.dumps(dict(commands=matrix.commands, signed_readings=readings,
                              additional_rejections=matrix.commands - baseline), indent=2))


if __name__ == "__main__":
    main()
