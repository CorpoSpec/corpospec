#!/usr/bin/env python3
"""Exercise record populations across all published pillars and both CLIs.

The committed projections are fixed examples. The separate file matrix generated
in memory checks registry traversal only. Neither proves external completeness.
"""

import argparse
from collections import defaultdict
from copy import deepcopy
import json
import os
from pathlib import Path
import shutil
import tempfile

from check_companies import COMPANIES, Matrix, ROOT, explorer, require
from check_subscriptions import invoke
from example_release import is_v020

PLANS = ROOT / "examples/flows/population"
CLI = ("corpospec", "report", "population", "--format", "json")
REPORT = ("corpospec-report", "population", "--json")
PILLARS = set("entity people governance financials legal product market operations metrics "
              "integrations brand creator knowledge privacy sustainability".split())
SENTINEL = "absent-source-identity"
SURVEY = "metrics/observations/january-response"


def plan(name, *, v020=False):
    data = json.loads((PLANS / f"{name}.json").read_text())
    if v020 and name == "acme":
        # The published roster predates exactly one aggregate workforce reading.
        # Remove its two expectations from the fixed plan, independent of the checkout.
        metrics = {p["rows"]: p for p in data["populations"] if p["schema"] == "metric-observation"}
        require(metrics["/dimensions"].pop("empty_for") == [SURVEY], "Review the aggregate survey boundary")
        metrics["/evidence"]["expected"].remove([SURVEY, "people/engagement/january-handoffs"])
    return data


def pair(matrix, company, data, passed, *flags):
    path = matrix.temp / "plan.json"
    path.write_text(json.dumps(data))
    args = (".", "--corpospec-dir", matrix.examples / company, "--plan", path, "--check", *flags)
    reports = []
    for command in [CLI, REPORT]:
        export = matrix.temp / f"population-{matrix.commands}.html"
        result = json.loads(invoke(matrix, *command, *args, "--html", export, status=0 if passed else 1))
        require(result["passed"] == passed and explorer(export) == result, "Review HTML and gate parity")
        require(not any(s in export.read_text() for s in
                        [SENTINEL, "people/team/", "entity/equity/", "commercial/customers/",
                         "certificate_ref", "personnel", "evidence/", "invoice_number"]),
                "A population key, path or selector entered the export")
        reports.append(result)
    require(reports[0] == reports[1], "Different population reports")
    return reports[0]


def check_files(matrix, company, source):
    """Use a separate traversal to exercise document coverage and scope removal."""
    links = matrix.cli("report", "links", ".", "--corpospec-dir", matrix.examples / company)
    files = defaultdict(list)
    for record in links["records"]:
        files[record["schema"]].append([record["path"]])
    full = dict(source, populations=[dict(schema=k, keys=["$file"], expected=v) for k, v in files.items()])
    complete = pair(matrix, company, full, True, "--require-all")
    require(complete["compared"] == complete["registered"] == len(links["records"]),
            "Some registered documents disappeared")
    if company == "acme":
        blocked = pair(matrix, company, full, False, "--require-mapped")
        require(blocked["local_blocking"] and blocked["local"] > 0, "Local files silently counted")
        full["populations"] = [p for p in full["populations"] if p["schema"] != "bdr"]
        short = pair(matrix, company, full, False, "--require-all")
        require(short["missing_schemas"] == ["bdr"], "Decision scope disappeared")
        short = pair(matrix, company, full, False, "--require-schema", "bdr")
        require(short["missing_schemas"] == ["bdr"], "Pinned decision scope disappeared")
    return set(files), len(links["records"])


def check_company(matrix, company, data):
    review = pair(matrix, company, data, True)
    comparisons = review["comparisons"]
    require(len(comparisons) == len(data["populations"]), "A population disappeared")
    changed = deepcopy(data)
    for pop, row in zip(changed["populations"], comparisons, strict=True):
        require(row["schema"] == pop["schema"] and row["lines"] == ("rows" in pop)
                and row["passed"] and row["actual"] == row["matched"] == len(pop["expected"]) and not row["samples"],
                "Unexpected row count or difference")
        # Replace one key per comparison. Totals and row counts stay untouched.
        pop["expected"][0][0] = SENTINEL
    broken = pair(matrix, company, changed, False)
    require(all(row["missing"] == row["unexpected"] == 1 and row["actual"] == row["expected"]
                for row in broken["comparisons"]), "Substituting a key must fail even at the same count")
    return {r["pillar"] for r in comparisons}, sum(r["matched"] for r in comparisons), len(comparisons)


def paths(matrix):
    root = matrix.temp / "fieldwork"
    shutil.copytree(matrix.examples / "fieldwork", root, symlinks=True)
    require(not any(p.is_symlink() for p in root.rglob("*")), "Expected local fixtures")
    path = PLANS / "fieldwork.json"
    scope = (".", "--corpospec-dir", root, "--plan", path, "--check", "--require-schema", "training-completion")
    source = (root / "people/training-completions/plot-leaders-coordination.yaml").read_text()
    alternate = source.replace("plot-leaders-coordination", "extra").replace("line-1", "line-4")
    for filename in ["people/training-completions/extra.yml", "people/training-completions/extra.YAML",
                     "People/training-completions/extra.yaml", "governance/decisions/extra.MD", "manifest.yml"]:
        file = root / filename
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(alternate)
        for command in [CLI, REPORT]:
            require(not invoke(matrix, *command, *scope, status=1),
                    "A registered collection must reject near-matching filenames")
        file.unlink()
    (root / "notes.yml").write_text("topic: training")
    local = json.loads(invoke(matrix, *CLI, *scope, status=0))
    require(local["local"] == 1, "A genuine local extension should remain visible")


def adverse(matrix, v020):
    payroll = pair(matrix, "acme", plan("payroll-sample"), False)["comparisons"][0]
    require(not payroll["passed"] and payroll["matched"] == 1 and payroll["control"]["short"] == 46,
            "Do not infer a complete payroll from the sample")
    acme = plan("acme", v020=v020)
    for p in acme["populations"]:
        if p.get("rows") not in ("/entries", "/dimensions"):
            continue
        column = len(p["keys"])
        left, right = p["expected"][:2]
        require(left[column] != right[column], "Choose two different measurements for the swap")
        left[column], right[column] = right[column], left[column]
    swapped = pair(matrix, "acme", acme, False)
    require([(r["schema"], r["changed"]) for r in swapped["comparisons"] if r["changed"]]
            == [("share-register", 2), ("metric-observation", 2)], "Offsetting transfers escaped detection")
    scoped = plan("acme")
    if not v020:
        dimensions = next(p for p in scoped["populations"] if p.get("rows") == "/dimensions")
        require(dimensions.pop("empty_for") == [SURVEY], "Review the aggregate survey boundary")
    # On v0.20 the full plan must detect both the absent document and its missing evidence.
    scope_hold = pair(matrix, "acme", scoped, False)
    require(sum(c["incomplete"] for c in scope_hold["comparisons"]) == 1
            and sum(c["missing"] for c in scope_hold["comparisons"]) == int(v020),
            "An absent survey or an undeclared empty dimension set must hold the review")
    field = plan("fieldwork")
    field["populations"][0]["expected"].reverse()
    pair(matrix, "fieldwork", field, True)
    del field["populations"][0]["expected"][0]
    gap = pair(matrix, "fieldwork", field, False)
    require(gap["comparisons"][0]["unexpected"] == 1, "An extra completion was ignored")
    path = matrix.temp / "bad.json"
    for text in ['{"version":1,' + json.dumps(field)[1:],
                 json.dumps(dict(field, company_id="other")),
                 json.dumps(dict(field, populations=[])),
                 json.dumps(dict(field, unspecified=SENTINEL)),
                 json.dumps(dict(field, populations=field["populations"] * 2))]:
        path.write_text(text)
        for command in (CLI, REPORT):
            output = invoke(matrix, *command, ".", "--corpospec-dir", matrix.examples / "fieldwork",
                            "--plan", path, "--check", status=1)
            require(not output, "Malformed expectations must not produce evidence")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="populations-") as directory:
        matrix = Matrix(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory))
        v020 = is_v020(matrix.examples)
        schema = json.loads(matrix.run(*CLI, "--schema"))
        require(schema == json.loads(matrix.run(*REPORT, "--schema"))
                and set(schema["required"]) == {"version", "company_id", "populations"},
                "Review plan schema parity")
        pillars, covered = set(), set()
        matched = documents = cases = 0
        for company in COMPANIES:
            data = plan(company, v020=v020)
            used, rows, tested = check_company(matrix, company, data)
            pillars.update(used)
            matched += rows
            cases += tested
            types, records = check_files(matrix, company, data)
            covered.update(types)
            documents += records
        require(pillars == PILLARS, "Extend the explicit population plans to every pillar")
        require(covered == set(matrix.cli("schema", "list")["schemas"]), "Missing registry type")
        adverse(matrix, v020)
        paths(matrix)
        print(json.dumps(dict(commands=matrix.commands, pillars=len(pillars), schemas=len(covered),
                              documents=documents, comparisons=cases, expected_rows=matched), sort_keys=True))


if __name__ == "__main__":
    main()
