#!/usr/bin/env python3
"""Exercise the published companies with both CLI interfaces and print a JSON audit.

Run cargo build --locked --workspace --bins first. Typst and the template packages
must be available as in CI. Use --examples-root to check a site export instead.
Temporary output is discarded. A passing run means the interfaces agree. It
does not certify any company's financial position, readiness or controls.
"""

import argparse
from collections import Counter, defaultdict
import csv
from dataclasses import dataclass
import hashlib
from fractions import Fraction
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

from example_release import COMPANIES, is_v020

ROOT = Path(__file__).resolve().parents[1]
PROFILES = ("founder-briefing", "monthly-update", "board-pack", "data-room")
REVIEW_DATE = "2026-12-30"
EXPECTED_ERRORS = {
    "acme": [
        ("equity_authorized_shares",
         "entity/equity/stock-classes/common-a · Outstanding shares (10250000) exceed authorized shares (10000000)")
    ],
    "studio": [
        ("contract_expiration", f"Contract 'legal/contracts/{name}' expired on 2026-06-30 but status is still active")
        for name in ("mill-house", "sightline")
    ],
}
NO_STATEMENT = "Provide a completed financials/model or financials/actuals statement."
NO_EQUITY = "Provide outstanding shares in an active class. Issuer-held treasury shares are excluded."


def require(condition, message):
    if not condition:
        raise ValueError(message)


@dataclass(frozen=True)
class LinkCase:
    source: str
    condition: str
    field: str
    target: str
    selected: int
    total: int
    unspecified: int = 0
    qualifying: int | None = None  # Set for a deliberately unmet requirement.

    def rules(self):
        key, value = self.condition.split("=")
        passed = self.qualifying is None
        # Every positive field check also implies a direct link without the
        # field constraint. A different field might satisfy a negative case.
        for path in (self.field, None) if passed else (self.field,):
            name = f"{self.source}[{self.condition}]" + (f".{path}" if path else "")
            claim = {
                "source": self.source, "target": self.target,
                "records": self.selected, "qualifying": self.selected if passed else self.qualifying,
                "selection": {"field": key, "value": value, "total": self.total, "unspecified": self.unspecified},
                "passed": passed,
            }
            if path:
                claim["field"] = path
            yield f"{name}={self.target}", claim


# Reviewed counts in public company records. These are local expectations,
# not universal policies. Forge has only one due diligence record.
LINK_CASES = {
    "acme": [
        LinkCase("round", "stage=aborted", "term_sheet_ref", "term-sheet", 1, 3),
        LinkCase("okr", "status=active", "owner", "person", 1, 2),
        LinkCase("accounting-period", "status=hard_close", "closed_by", "person", 1, 5),
        LinkCase("contract", "type=customer-agreement", "counterparty", "customer", 3, 24),
        LinkCase("feature-flag", "kind=experiment", "decision_ref", "ab-experiment", 2, 5),
        LinkCase("integration", "status=draft", "pipeline.mappings.target", "metric", 6, 15),
        LinkCase("brand-portfolio", "architecture_role=endorsed", "parent_brand_id", "brand-portfolio", 1, 2),
        LinkCase("integration", "status=active", "pipeline.mappings.target", "metric", 9, 15, qualifying=8),
        LinkCase("contract", "type=loan", "counterparty", "person", 1, 24, qualifying=0),
    ],
    "creator-acme": [
        LinkCase("role", "level=lead", "reports_to", "role", 3, 4),
        LinkCase("revenue-stream", "kind=sponsorship", "sponsorship", "sponsorship", 2, 6),
        LinkCase("video", "has_paid_product_placement=true", "content_series", "content-series", 4, 6),
        LinkCase("video", "has_paid_product_placement=false", "content_series", "content-series", 2, 6,
                 qualifying=1),
    ],
    "roastery": [
        LinkCase("item-revision", "kind=good", "product", "product", 3, 4),
        LinkCase("trade-order", "side=sell", "party", "customer", 2, 3),
        LinkCase("trade-order", "side=sell", "invoice", "invoice-issued", 2, 3, qualifying=1),
    ],
    "swim": [
        LinkCase("meeting-record", "confidentiality=internal", "resolutions.bdr_ref", "bdr", 1, 2),
        LinkCase("gdpr-processing-record", "lawful_basis=consent", "dpia_ref", "gdpr-dpia", 1, 2),
    ],
    "forge": [
        LinkCase("metric-observation", "calculation=first_pass_yield", "evidence", "execution",
                 1, 2, unspecified=1),
        LinkCase("supply-chain-due-diligence", "status=approved", "policy_statement_ref", "policy-doc", 1, 1),
        LinkCase("supply-chain-due-diligence", "status=filed", "policy_statement_ref", "policy-doc", 0, 1,
                 qualifying=0),
    ],
}


def reference_targets(schema):
    if isinstance(schema, dict):
        yield from schema.get("x-corpospec-ref", ())
        for item in schema.values():
            yield from reference_targets(item)
    elif isinstance(schema, list):
        for item in schema:
            yield from reference_targets(item)


ISOLATION = ("no_relation", "counterpart_absent", "counterpart_present")


def isolation_types(active, graph, declared):
    """Classify singleton records without treating a potential link as evidence."""
    excluded = {"manifest", "company-model", "entity", "person", "role"}
    neighbours = defaultdict(set)
    for source, target in declared:
        if source not in excluded and target not in excluded:
            neighbours[source].add(target)
            neighbours[target].add(source)
    population = Counter(active.values())
    result = {key: Counter() for key in ISOLATION}
    for path, slug in active.items():
        if graph[path]:
            continue
        choices = neighbours[slug]
        if not choices:
            key = "no_relation"
        elif any(population[t] > int(t == slug) for t in choices):
            # A same-type reference requires another record, not itself.
            key = "counterpart_present"
        else:
            key = "counterpart_absent"
        result[key][slug] += 1
    return result


def explorer(path):
    html = path.read_text(encoding="utf-8")
    require("Content-Security-Policy" in html and "</html>" in html, f"Incomplete {path.name}")
    _, tag, data = html.partition('<script type="application/json" id="data">')
    require(tag and "</script>" in data, f"Missing data in {path.name}")
    return json.loads(data.split("</script>", 1)[0])


class Matrix:
    def __init__(self, binaries, examples, temp, indexes=None):
        self.indexes = indexes
        self.types = set()
        self.declared = set()
        self.observed = set()
        self.bin = binaries
        self.temp = temp
        self.examples = examples
        self.commands = 0
        self.pdfs = 0
        self.missing = []
        self.context = "registry"

    def run(self, *args, missing=None, expected_exit=0):
        self.commands += 1
        # Freeze PDF metadata so we can compare actual bytes across the two CLIs.
        result = subprocess.run(
            [self.bin / args[0], *args[1:]], cwd=ROOT, timeout=120, capture_output=True,
            text=True, env={**os.environ, "NO_COLOR": "1", "SOURCE_DATE_EPOCH": "1767225600"},
        )
        if missing is not None:
            require(result.returncode == 1 and not result.stdout
                    and result.stderr.strip() == f"error: {missing}",
                    f"Expected a missing input diagnostic from {args[1]}, got {result.stderr[:300]}")
            self.missing.append({"company": self.context, "command": args[1], "reason": missing})
            return None
        require(result.returncode == expected_exit,
                f"{' '.join(map(str, args))} exited {result.returncode} {result.stderr[:500]}")
        return result.stdout

    def cli(self, *args, missing=None):
        output = self.run("corpospec", *args, "--format", "json", missing=missing)
        return None if missing else json.loads(output)

    def registry(self):
        slugs = self.cli("schema", "list")["schemas"]
        paths = self.cli("schema", "paths")
        require(slugs and slugs == sorted(set(slugs)), "Missing or duplicate schema IDs")
        require({r["slug"] for r in paths["rules"]} == set(slugs), "Schema path registry differs")
        coverage = self.cli("report", "coverage", ".")
        require(coverage["passed"] and coverage["total"] == coverage["covered"] > 0
                and set(coverage["schemas"]) == set(slugs), "Incomplete registry coverage")
        self.run("corpospec-report", "coverage", ".")
        published = ROOT / "schemas"
        files = {f"{slug}.schema.json" for slug in slugs}
        require({p.name for p in published.glob("*.schema.json")} == files,
                "Published schema list differs")
        for tool in [("corpospec-validate", "generate-schemas"), ("corpospec", "schema", "generate")]:
            target = self.temp / tool[0]
            target.mkdir()
            self.run(*tool, target)
            generated = target / "schemas"
            require({p.name for p in generated.iterdir()} == files, "Generated schema list differs")
            for name in sorted(files):
                require((generated / name).read_bytes() == (published / name).read_bytes(),
                        f"{tool[0]} generated a different {name}")
        self.types = set(slugs)
        for slug in slugs:
            expected = json.loads((published / f"{slug}.schema.json").read_bytes())
            self.declared.update((slug, target) for target in reference_targets(expected) if target in self.types)
            require(self.cli("schema", "show", slug) == expected, f"Embedded schema differs for {slug}")
        return {"schemas": len(slugs), "paths": len(paths["rules"]), "fields": coverage["covered"]}

    def validate(self, *scope):
        self.run("corpospec-validate", "validate", *scope)
        report = self.cli("validate", *scope)
        require(report["passed"] and report["total_errors"] == 0
                and [layer["layer"] for layer in report["layers"]] == list(range(1, 8))
                and all(layer["passed"] for layer in report["layers"]),
                "Expected all seven validation layers")
        return report["total_insights"]

    def scope(self, company):
        # Exercise relative repository paths as well as an external site export.
        root = "." if self.examples.parent == ROOT else self.examples.parent
        return [root, "--corpospec-dir", f"{self.examples.name}/{company}"]

    def render(self, scope):
        cases = [(name, ["--profile", name]) for name in PROFILES]
        cases.append(("field-register", ["--profile", "data-room", "--sections", "field-register"]))
        for profile, options in cases:
            pair = []
            for tool in [("corpospec-report", "generate"), ("corpospec", "report", "generate")]:
                target = self.temp / f"{self.context}-{profile}-{tool[0]}.pdf"
                self.run(*tool, *scope, *options, "--output", target)
                pdf = target.read_bytes()
                require(pdf.startswith(b"%PDF-") and pdf.rstrip().endswith(b"%%EOF")
                        and b"startxref" in pdf, f"Incomplete {target.name}")
                pair.append(pdf)
                self.pdfs += 1
            require(pair[0] == pair[1], f"CLI outputs differ for {profile}")

    def follow_up(self, scope):
        # Meetings, listed people, motions, completed and overdue actions,
        # procedure records and links. Unknown weights stay unknown.
        expected = {
            "acme": (1, 3, 1, 3, 0, 13, 13),
            "creator-acme": (0, 0, 0, 0, 0, 0, 0),
            "fieldwork": (1, 3, 2, 0, 2, 2, 0),
            "forge": (1, 4, 1, 0, 1, 5, 7),
            "relay": (1, 2, 1, 1, 0, 5, 2),
            "roastery": (2, 8, 1, 0, 1, 5, 8),
            "studio": (1, 4, 2, 0, 3, 2, 0),
            "swim": (2, 4, 2, 2, 0, 4, 2),
        }
        def both(command, day):
            args = [*scope, "--as-of", day]
            result = self.cli("report", command, *args)
            other = json.loads(self.run("corpospec-report", command, *args, "--json"))
            require(result == other, f"Different {command} findings across interfaces")
            return result
        review = both("meetings", REVIEW_DATE)
        work = both("readiness", "2026-07-15")
        meetings = review["meetings"]
        actions = review["actions"]
        counts = (len(meetings), sum(m["attendance"]["listed"] for m in meetings),
                  sum(len(m["motions"]) for m in meetings), actions["completed"], actions["overdue"],
                  len(work["records"]), len(work["links"]))
        require(counts == expected[self.context] and actions["open"] == actions["overdue"]
                and review["passed"] == (self.context in ("acme", "relay", "swim"))
                and work["passed"] == (self.context in ("forge", "relay", "swim")),
                "Recheck minutes, outstanding duties and procedures separately")
        return {"meetings": counts[0], "completed": counts[3], "overdue": counts[4]}

    def register(self, scope, inventory):
        target = self.temp / f"{self.context}-register.html"
        flags = [*scope, "--include-unused", "--check"]
        report = self.cli("report", "register", *flags, "--html", target)
        standalone = json.loads(self.run("corpospec-report", "register", *flags, "--json"))
        require(standalone == report == explorer(target), "The two CLIs and offline register differ")
        entries = {e["schema"]: e for e in report["entries"]}
        require(entries.keys() == inventory["roots"].keys()
                and len(entries) == len(report["entries"])
                and report["records"] == inventory["records"]
                and report["populated_types"] == inventory["usage"]["schemas_used"]
                and report["field_paths"] == inventory["usage"]["fields"]
                == report["summarized"] + report["presence"] + report["withheld"],
                "Missing, duplicate or unaccounted register fields")
        for slug, source in inventory["roots"].items():
            entry = entries[slug]
            fields = {f["path"]: f for f in entry["fields"]}
            require(entry["records"] == source["records"] and fields.keys() == source["fields"].keys()
                    and len(fields) == len(entry["fields"])
                    == entry["summarized"] + entry["presence"] + entry["withheld"],
                    f"Register differs from the {slug} inventory")
            for path, present in source["fields"].items():
                row = fields[path]
                value = row["summary"]
                if row["treatment"] == "withhold":
                    require(row["records"] is None and not row["samples"] and value is None,
                            f"Protected field disclosed for {slug}.{path}")
                elif row["treatment"] == "presence":
                    require(row["records"] == present and not row["samples"] and value is None,
                            f"Incorrect presence for {slug}.{path}")
                else:
                    require(row["treatment"] in {"flags", "choices", "days", "range"}
                            and row["records"] == present and row["samples"] >= present
                            and bool(value) == bool(present),
                            f"Missing summary for {slug}.{path}")
        for slug in ["person", "gdpr-subject-request", "consent-record", "payslip", "whistleblower-report"]:
            require(all(f["treatment"] == "withhold" for f in entries[slug]["fields"]),
                    f"Counts only for restricted records of type {slug}")

    def local_records(self, name, sources, fields):
        # The table describes this public corpus only. No local value enters
        # validation or typed totals because an alternative is listed here.
        prefix = f"examples/{name}/"
        local = {prefix + s["file"] for s in sources if s["status"] == "unmapped"}
        if name != "acme":
            require(not local, "Review newly unregistered example files")
            return
        registered = {prefix + s["file"]: s["schema"] for s in sources if s["status"] == "valid"}
        with (ROOT / "LOCAL-RECORDS.tsv").open(encoding="utf-8", newline="") as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        require([r["path"] for r in rows] == sorted(local),
                "Each unregistered example needs one review in LOCAL-RECORDS.tsv")
        for r in rows:
            slugs = r["related_roots"].split(",")
            examples = r["related_paths"].split(",") if r["related_paths"] else []
            require(set(slugs) <= fields["roots"].keys() and len(set(slugs)) == len(slugs)
                    and r["pillar"] == fields["roots"][slugs[0]]["pillar"]
                    and r["group"] and r["reason"].strip() and None not in r
                    and r["disposition"] in {"reconcile", "reuse", "verify", "split", "retain"}
                    and len(examples) == len(set(examples))
                    and all(registered.get(file) in slugs for file in examples),
                    "Recheck the population, candidate types and citations in LOCAL-RECORDS.tsv")

    def check_network(self, paths, links, connections):
        # Reconstruct each projection independently from the individual files.
        # Typed links stay directed, but components are weakly connected.
        remove = {"manifest", "company-model"}
        for label, extra in (("all", ()), ("without_entity", ("entity",)),
                             ("without_directory", ("entity", "person", "role"))):
            active = {path: slug for path, slug in paths.items() if slug not in remove.union(extra)}
            graph = {path: set() for path in active}
            kinds = set()
            pairs = fields = 0
            for link in links:
                a, b = link["source"], link["target"]
                if a in active and b in active:
                    graph[a].add(b)
                    graph[b].add(a)
                    pairs += 1
                    fields += len(link["fields"])
                    kinds.add((active[a], active[b]))
            unseen = set(active)
            sizes = []
            while unseen:
                frontier = {unseen.pop()}
                size = 0
                while frontier:
                    size += len(frontier)
                    frontier = {n for k in frontier for n in graph[k]} & unseen
                    unseen.difference_update(frontier)
                sizes.append(size)
            require(connections[label] == {
                "records": len(active), "types": len(set(active.values())), "pairs": pairs,
                "type_pairs": len(kinds), "fields": fields, "components": len(sizes),
                "largest": max(sizes, default=0), "isolated": sizes.count(1),
            }, f"Unexpected pillar network for {label}")
            if label == "without_directory":
                groups = isolation_types(active, graph, self.declared)
                require(sum(c.total() for c in groups.values()) == sizes.count(1),
                        "An isolated business record is unaccounted for")
        return groups

    def connections(self, scope, records, network):
        target = self.temp / f"{self.context}-links.html"
        trace = self.cli("report", "links", *scope, "--html", target, "--require-connected")
        other = json.loads(self.run("corpospec-report", "links", *scope, "--json", "--require-connected"))
        require(trace == other == explorer(target), "The two CLIs and offline links differ")
        paths = {r["path"]: r["schema"] for r in trace["records"]}
        require(len(paths) == records == len(trace["records"]) and not trace["broken"], "Links exclude a record or are broken")
        groups = self.check_network(paths, trace["links"], network)
        fields = {(link["source"], field, link["target"])
                  for link in trace["links"] for field in link["fields"]}
        require(len(fields) == trace["typed_fields"] > 0
                and all(a != b and a in paths and b in paths for a, _, b in fields),
                "Duplicate field, self-loop or unknown file in typed links")
        local = {(b["source"], b["field"], b["target"]) for b in trace["boundaries"] if b["kind"] == "local"}
        artifacts = {(b["source"], b["field"]) for b in trace["boundaries"] if b["kind"] == "artifact"}
        require(len(local) + len(artifacts) == len(trace["boundaries"]), "Unexpected boundary")
        self.observed.update((paths[a], paths[b]) for a, _, b in fields)
        connected = {path for a, _, b in fields for path in (a, b)}
        require(connected == paths.keys() and not trace["isolated"],
                "Every registered example record should have a typed incoming or outgoing link")
        if self.indexes:
            index = json.loads((self.indexes / self.context / "index.json").read_bytes())
            files = index["files"]
            require(index["id"] == self.context and len(files) == index["record_count"]
                    and len({f["path"] for f in files}) == len(files), "Incomplete website index")
            source = self.examples / self.context
            inputs = {p.relative_to(source).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                      for p in source.rglob("*") if p.is_file() and p.suffix in (".yaml", ".yml", ".md")}
            require(inputs == {f["path"]: f["sha256"] for f in files}, "Website uses different source files")

            def links(key):
                result = []
                for file in files:
                    refs = file[key]
                    require(len({ref["path"] for ref in refs}) == len(refs)
                            and all(ref["fields"] for ref in refs), "Duplicate or empty website link")
                    result.extend((file["path"], field, ref["path"]) for ref in refs for field in ref["fields"])
                return sorted(result)

            require(sorted(fields) == links("references") and sorted(local) == links("local_references")
                    and sorted(artifacts) == sorted((f["path"], key) for f in files for key in f["artifact_fields"]),
                    "Website and report disagree on the fields or targets of a connection")
        return {"pairs": len(trace["links"]), "typed_fields": len(fields),
                "local_fields": len(local), "artifact_fields": len(artifacts),
                "isolated_records": len(paths.keys() - connected),
                "isolated_without_directory": groups}

    def stock(self, scope):
        date = {"forge": "2026-05-24", "roastery": "2026-09-30"}.get(self.context, REVIEW_DATE)
        html = self.temp / f"{self.context}-stock.html"
        args = [*scope, "--as-of", date]
        report = self.cli("report", "stock", *args, "--html", html)
        other = json.loads(self.run("corpospec-report", "stock", *args, "--json"))
        require(report == other == explorer(html), "Stock reports disagree")
        rows = report["positions"]
        # The examples include two distinct production systems. Retain every
        # exhausted lot without claiming that an absent ledger is reconciled.
        if self.context not in ("forge", "roastery"):
            require(not rows and report["status"] == "no_activity", "Unexpected stock activity")
            return 0
        hot = {(p["location"], p["item"], p["lot"], p["unit"]): p["book"]
               for p in rows if p["book"] != "0"}
        if self.context == "forge":
            require(not report["returns"], "June returns changed May stock")
            self.return_cases(scope)
            expected = {("operations/locations/dispatch", "product/revisions/m42", "FF-0507", "piece"): "36"}
            positions, postings, sheets, reading = 4, 8, ["dispatch"], "sleeves-dispatch"
        else:
            expected = {
                ("operations/locations/roastery", "product/revisions/green", "CL-0901", "kg"): "180",
                ("operations/locations/shelf", "product/revisions/pier-bag", "PB-0922", "count"): "40",
            }
            positions, postings, sheets, reading = 21, 49, ["roastery", "shelf"], "reserve-bags"
        require(report["status"] == "book_only" and len(rows) == positions and hot == expected
                and sum(len(r["movements"]) for r in rows) == postings, "Stock movement history changed")
        sample = self.cli("report", "stock", *args, "--observation", f"metrics/observations/{reading}")
        require(sample["status"] == "sample_matched"
                and sum(p["finding"] == "matched" for p in sample["positions"]) == 1,
                "A matched observation covers only its own lot")
        for sheet in sheets:
            check = [*args, "--counts", ROOT / "examples/flows/inventory" / f"{sheet}.json", "--check"]
            full = self.cli("report", "stock", *check)
            require(full["status"] == "matched"
                    and full == json.loads(self.run("corpospec-report", "stock", *check, "--json")),
                    "Full count did not reconcile across interfaces")
        return len(rows)

    def return_cases(self, scope):
        for day, book, held, usable, sheet in [
            ("2026-06-10", "41", "5", "36", "dispatch-hold"),
            ("2026-06-11", "41", "1", "40", None),
            ("2026-06-12", "40", "0", "40", "dispatch-inspected"),
        ]:
            args = [*scope, "--as-of", day, "--location", "operations/locations/dispatch"]
            if sheet:
                args += ["--counts", ROOT / "examples/flows/inventory" / f"{sheet}.json", "--check"]
            html = self.temp / f"return-{day}.html"
            report = self.cli("report", "stock", *args, "--html", html)
            require(report == explorer(html) == json.loads(self.run("corpospec-report", "stock", *args, "--json")),
                    "Return reconciliation differs across interfaces")
            case, = report["returns"]
            sleeve, = [p for p in report["positions"] if p["lot"] == "FF-0507"]
            require(sleeve["book"] == book and sleeve["held"] == case["held"] == held
                    and sleeve["usable"] == usable and case["received"] == "5",
                    "Inspection hold or disposition changed physical or usable stock")
            if day == "2026-06-12":
                require(case["claim"]["kind"] == "credit" and case["claim"]["amount"]["minor"] == 6800
                        and case["closed_on"] == day and case["released"] == "4" and case["written_off"] == "1",
                        "Check the final inspection and customer request")
            else:
                require(case["closed_on"] is None and case["claim"] is None,
                        "The report disclosed a later outcome")

    def distributions(self, scope):
        args = [*scope, "--as-of", "2026-10-21"]
        html = self.temp / f"{self.context}-distributions.html"
        result = self.cli("report", "distributions", *args, "--html", html)
        other = json.loads(self.run("corpospec-report", "distributions", *args, "--json"))
        require(result == other == explorer(html) and not result["passed"],
                "Unconfirmed declarations must stay open in every interface")
        if self.context != "roastery":
            require(not result["distributions"], "Distribution attributed to the wrong company")
            return 0
        row, = result["distributions"]
        recipient, = row["recipients"]
        require(row["currency"] == "USD" and row["per_unit"] == "20"
                and row["total"] == {"units": "100", "gross": "2000", "withholding": "0", "net": "2000"}
                and row["vote"] == "recorded" and row["approval_confirmation"] == "unconfirmed"
                and row["ownership"] == "no_snapshot" and recipient["current_units"] == "matches"
                and recipient["timing"] == "overdue" and row["dated_net"] == row["confirmed_net"] == "0",
                "Current holdings or a recorded vote incorrectly established payment or entitlement")
        return 1

    def collections(self, scope):
        # Independent invoice totals at the fixed cutoff. No payroll or
        # grant transfers count towards ordinary customer/supplier cash.
        expected = {
            "acme": ("EUR", "3000", "0", "0"),
            "creator-acme": ("USD", "18500", "0", "0"),
            "fieldwork": ("USD", "0", "54000", "0"),
            "forge": ("USD", "29520", "6600", "0"),
            "relay": ("USD", "1710", "0", "0"),
            "roastery": ("USD", "7680", "8550", "0"),
            "studio": ("USD", "24000", "7200", "38400"),
            "swim": ("EUR", "1320", "0", "0"),
        }
        args = [*scope, "--as-of", REVIEW_DATE]
        result = self.cli("report", "collections", *args)
        other = json.loads(self.run("corpospec-report", "collections", *args, "--json"))
        require(result == other and len(result["books"]) == 1, "Collections disagree on invoice scope")
        book = result["books"][0]
        ar, ap = book["receivables"], book["payables"]
        require((book["currency"], ar["supported"], ap["supported"], ar["outstanding"]) == expected[self.context]
                and ap["outstanding"] == "0" and result["passed"] == (self.context != "studio")
                and book["inflows"]["supported"] == ar["supported"]
                and book["outflows"]["supported"] == ap["supported"],
                "Unexpected cash support or open balance")
        return {"currency": book["currency"], "receipts": ar["supported"], "payments": ap["supported"]}

    def training(self, scope):
        args = [*scope, "--as-of", "2026-06-01"]
        review = self.cli("report", "training", *args)
        other = json.loads(self.run("corpospec-report", "training", *args, "--json"))
        require(review == other and review["receipts_verified"] is False
                and review["basis"] == "recorded_training_coverage"
                and review["passed"] == (self.context in ("swim", "fieldwork")),
                "Training coverage differs or treats recorded receipts as verified")
        active = review["current"]
        history = review["delivered"]
        if self.context == "swim":
            require(active["required"] == active["completed"] == 4
                    and review["delivered_sessions"] == history["required"] == history["completed"] == 12
                    and len(review["days"]) == 7 and review["days"]["2026-05-16"]["completed"] == 1,
                    "Check the replacement class, original cancellation and all four training records")
        elif self.context == "fieldwork":
            require(active["required"] == active["completed"] == active["outside_scope"] == 2,
                    "Only the two specified roles require this module")
        elif self.context == "acme":
            require(active["missing"] == 18 and active["unassessed"] == 5,
                    "An active mandatory policy still needs training receipts and employer scope")
        if self.context != "swim":
            require(not review["days"] and not history["subjects"],
                    "Training assignments alone cannot establish service delivery")
        return {"required": active["required"], "completed": active["completed"],
                "delivered": history["completed"]}

    def sessions(self, scope):
        args = [*scope, "--as-of", "2026-05-18"]
        report = self.cli("report", "sessions", *args)
        other = json.loads(self.run("corpospec-report", "sessions", *args, "--json"))
        require(report == other, "Session reports disagree")
        totals = report["totals"]
        if self.context == "swim":
            require(report["passed"] and len(report["series"]) == 2 and totals == {
                "booked_places": 11, "booked_visits": 66, "delivered_sessions": 12,
                "cancelled_sessions": 1, "replacements_delivered": 1, "capacity_at_delivery": 72,
                "delivered_visits": 66, "attended": 64, "absent": 2, "outstanding_visits": 0,
            }, "Spring bookings, replacements or attendance differ")
        else:
            require(not report["passed"] and not report["series"] and not any(totals.values()),
                    "Absent service registers cannot establish delivery")
        return totals["delivered_sessions"]

    def disclosure(self, scope):
        # Quantities and kg CO2e factors from the three synthetic inventories.
        cases = {
            "fieldwork": ("2026-04-09", [(300, "2.4"), (800, "0.3"), (400, "0.6")]),
            "forge": ("2026-06-04", [(300, "5.3"), (6400, "0.35"), (1200, "2.4")]),
            "roastery": ("2026-10-05", [(95, "5.3"), (1250, "0.24"), (900, "3.2")]),
        }
        day, sources = cases.get(self.context, (REVIEW_DATE, []))
        args = [*scope, "--as-of", day]
        if self.context == "fieldwork":
            args.extend(["--sum-impact", "metrics/observations/volunteer-hours-march"])
        if sources:
            args.append("--check")
        html = self.temp / f"{self.context}-disclosure.html"
        review = self.cli("report", "disclosure", *args, "--html", html)
        other = json.loads(self.run("corpospec-report", "disclosure", *args, "--json"))
        require(review == other == explorer(html), "Disclosure reports disagree")
        if not sources:
            require(not review["passed"] and not review["disclosures"],
                    "An absent inventory cannot establish period coverage")
            return None
        require(review["passed"] and len(review["disclosures"]) == 1, "Expected one scoped estimate")
        sheet = review["disclosures"][0]
        expected = [n * Fraction(factor) / 1000 for n, factor in sources]
        require([Fraction(sheet["totals"][k]) for k in ("scope1", "location", "scope3")] == expected
                and Fraction(sheet["location_total"]) == sum(expected)
                and sheet["market_total"] is None and sheet["assurance"]["level"] == "none",
                "Scope estimates, reporting method or declared assurance differ")
        if self.context == "fieldwork":
            hours = review["impact"]
            require(hours["unit"] == "hours" and hours["recorded_on"] == day
                    and [(p["start"], p["end"], Fraction(p["value"])) for p in hours["parts"]] ==
                    [(f"2026-03-{d:02}", f"2026-03-{d:02}", 24 * 3) for d in (7, 14, 21, 28)]
                    and Fraction(hours["recorded"]) == Fraction(hours["sum"]) == 4 * 24 * 3,
                    "The field shifts and March aggregate disagree")
        return sheet["location_total"]

    def link_cases(self, company):
        yield from LINK_CASES.get(company, ())
        if company == "acme":
            # The published release predates the survey. An empty selection
            # must fail there. Current examples must supply the fourth reading.
            older = is_v020(self.examples)
            yield LinkCase("metric-observation", "calculation=survey_response_rate",
                           "evidence", "engagement-survey", 0 if older else 1, 3 if older else 4,
                           unspecified=3, qualifying=0 if older else None)

    def pillars(self, scope):
        rule = {
            "acme": "journal=coa",
            "creator-acme": "video=channel",
            "fieldwork": "impact-observation=sustainability-disclosure",
            "forge": "customer-return=trade-order",
            "relay": "metric-observation=invoice-issued",
            "roastery": "stock-movement=item-revision",
            "studio": "bank-transaction=bank-account",
            "swim": "training-completion=training-module",
        }[self.context]
        # Batch by company and expected exit. Include the same unconditional
        # requirement in both runs so an unmet condition must block the review.
        for blocked in (False, True):
            cases = [case for case in self.link_cases(self.context) if (case.qualifying is not None) == blocked]
            if blocked and not cases:
                break
            checks = [pair for case in cases for pair in case.rules()]
            flags = [*scope, "--require-link", rule]
            for name, _ in checks:
                flags.extend(["--require-link", name])
            graph = self.temp / f"{self.context}-pillars{'-blocked' if blocked else ''}.html"
            combined = json.loads(self.run("corpospec", "report", "pillars", *flags, "--format", "json",
                                           "--html", graph, expected_exit=int(blocked)))
            audit = json.loads(self.run("corpospec-report", "pillars", *flags, "--json", expected_exit=int(blocked)))
            require(audit == combined == explorer(graph) and len(audit["pillars"]) == 15
                    and audit["validation_errors"] == audit["invalid_records"] == 0
                    and audit["model_present"] and audit["requirements_met"] is not blocked
                    and all(p["mode"] and set(p["gaps"]) <= {"planned"} for p in audit["pillars"].values()),
                    "Pillar reports differ, contain invalid records or return the wrong verdict")
            claims = list(audit["connections"]["requirements"])
            for name, expected in checks:
                require(expected in claims, f"Check selected, unspecified and linked records for {name}")
                claims.remove(expected)
            claim, = claims
            require("selection" not in claim and claim["passed"] and claim["records"] == claim["qualifying"] > 0
                    and f'{claim["source"]}={claim["target"]}' == rule, "Direct coverage does not match the policy")
            if not blocked:
                approved = audit
        return approved

    def company(self, name):
        self.context = name
        scope = self.scope(name)
        insights = self.validate(*scope)
        tree = self.cli("tree", *scope)
        audit = self.pillars(scope)
        ledger = self.cli("report", "trial-balance", *scope)
        standalone_ledger = json.loads(self.run("corpospec-report", "trial-balance", *scope, "--json"))
        require(ledger == standalone_ledger and ledger["validation_errors"] == 0,
                "Trial-balance reports differ or include validation errors")
        if name == "acme":
            trial = ledger["trials"][0]
            require(ledger["reconciled"] and len(ledger["trials"]) == 1
                    and trial["as_of"] == "2026-03-31" and trial["currency"] == "USD"
                    and trial["journals"] == 5 and len(trial["accounts"]) == 12
                    and trial["totals"] == {"debit": "9765300.00", "credit": "9765300.00", "net": "0.00"},
                    "The March ledger no longer reproduces the closing trial balance")
        else:
            require(not ledger["reconciled"] and ledger["trials"] == [],
                    "An absent trial balance cannot be reported as reconciled")
        review = [*scope, "--as-of", "2026-04-07"]
        if name == "acme":
            review.append("--check")
        hires = self.cli("report", "workforce", *review)
        other = json.loads(self.run("corpospec-report", "workforce", *review, "--json"))
        require(hires == other and hires["passed"] == (name == "acme")
                and hires["ready"] == hires["active"] == (2 if name == "acme" else 0)
                and hires["unlinked_contracts"] == hires["unmatched_seats"] == 0,
                "Workforce entry reports differ or misstate active mandatory completion")
        fields = self.cli("report", "fields", *scope)
        standalone = json.loads(self.run("corpospec-report", "fields", *scope, "--json"))
        require(standalone == fields and fields["records"] > 0 and not fields["invalid"],
                "Field inventories differ or contain invalid records")
        self.register(scope, fields)
        sources = self.cli("report", "fields", *scope, "--sources")
        self.local_records(name, sources, fields)
        require(tree["files_total"] == len(sources) == fields["records"] + fields["unmapped"],
                "Tree, source and field counts differ")
        html = self.temp / f"{name}.html"
        lifecycle = self.cli("lifecycle", *scope, "--html", html)
        require(lifecycle["stages"] and explorer(html) == [lifecycle, fields],
                "Offline explorer differs from lifecycle or fields output")
        expected = EXPECTED_ERRORS.get(name, [])
        gate = [] if expected else ["--deny-errors"]
        consistency = self.cli("consistency", *scope, "--as-of", REVIEW_DATE, *gate)
        findings = sorted((v["check"], v["description"]) for v in consistency["violations"]
                          if v["severity"] == "error")
        require(consistency["as_of"] == REVIEW_DATE and consistency["errors"] == len(expected)
                and findings == expected, f"Unexpected consistency findings on {REVIEW_DATE}")

        readiness = {}
        for framework in ("soc2", "gdpr"):
            report = self.cli("compliance", *scope, "--framework", framework)
            require(report["framework"] == framework
                    and 0 <= report["controls_present"] <= report["controls_total"] == len(report["controls"])
                    and report["controls"], f"Invalid {framework} control counts")
            readiness[framework] = report["readiness_score"]

        # Only these fixture/command pairs may exit with a missing prerequisite.
        statement = NO_STATEMENT if name in ("relay", "swim") else None
        runway = self.cli("runway", *scope, missing=statement)
        simulation = self.cli("simulate", *scope, "--horizon", "12", missing=statement)
        if statement is None:
            require(len(simulation["months"]) == 12 and simulation["source"] == runway["source"]
                    and simulation["opening_cash"] == runway["opening_cash"]
                    and math.isclose(simulation["months"][-1]["cash_position"],
                                     runway["cash_in_12_months"], abs_tol=0.01),
                    "Runway and simulation baselines differ")
        dilution = self.cli("dilution", *scope, "--investment", "100000", "--pre-money", "1000000",
                            missing=None if name in ("acme", "roastery") else NO_EQUITY)
        if name == "roastery":
            require(dilution["issued_shares"] == 100 and dilution["new_investor_shares"] == 10
                    and "share authorization" not in consistency["skipped"],
                    "Expected the direct shareholder's 100 issued membership units")
        if name == "acme":
            stressed = self.cli("runway", *scope, "--cash-basis", "operating", "--extra-burn", "100000")
            require(stressed["cash_scope"] == "operating"
                    and stressed["opening_cash"] == runway["operating_cash"]
                    and stressed["opening_cash"] + runway["restricted_cash"] == runway["opening_cash"]
                    and math.isclose(stressed["cash_in_12_months"],
                                     runway["cash_in_12_months"] - runway["restricted_cash"] - 1_200_000,
                                     abs_tol=0.01), "Restricted cash or additional burn counted incorrectly")
            require(dilution["issued_shares"] == 13_250_000 and dilution["reserved_shares"] == 2_142_858
                    and dilution["existing_authorization_deficit"] == 250_000
                    and dilution["additional_authorization_needed"] == 1_575_000,
                    "Check class authorizations, historical register and unissued reserves")
        divergence = self.cli("divergence", *scope)
        require((divergence["status"] == "no_comparable_periods") == (not divergence["periods"]),
                "Divergence status and periods disagree")
        self.render(scope)
        return {
            "files": tree["files_total"], "records": fields["records"],
            "connections": self.connections(scope, fields["records"], audit["connections"]),
            "stock_positions": self.stock(scope),
            "training": self.training(scope),
            "delivered_sessions": self.sessions(scope),
            "distributions": self.distributions(scope),
            "invoice_cash": self.collections(scope),
            "follow_up": self.follow_up(scope),
            "location_tco2e": self.disclosure(scope),
            "scope_checks": sum(len(p["checks"]) for p in audit["pillars"].values()),
            "unmapped": fields["unmapped"], "validation_insights": insights,
            "fields_used": fields["usage"]["fields_used"], "stages": len(lifecycle["stages"]),
            "consistency": {k: consistency[k] for k in ("as_of", "checks_run", "errors", "warnings")},
            "expected_errors": findings,
            "readiness": readiness, "runway": runway["runway_status"] if runway else None,
            "simulation_months": len(simulation["months"]) if simulation else None,
            "dilution": dilution is not None, "divergence": divergence["status"],
        }

    def check(self):
        for name in COMPANIES:
            require((self.examples / name / "manifest.yaml").is_file(), f"Missing {name}/manifest.yaml")
        registry = self.registry()
        self.context = "init"
        fresh = self.temp / "init"
        self.run("corpospec", "init", fresh, "--company-id", "starter")
        self.validate(fresh)
        companies = {name: self.company(name) for name in COMPANIES}
        self.context = "relationship coverage"
        declared = {slug for pair in self.declared for slug in pair}
        observed = {slug for pair in self.observed for slug in pair}
        require(self.observed <= self.declared, "Observed a link between undeclared record types")
        require(declared == self.types, "A registered type has no declared relationship")
        require(declared == observed,
                f"Missing connected example for {sorted(declared - observed)}")
        gaps = {key: Counter() for key in ISOLATION}
        for company in companies.values():
            for key, counts in company["connections"]["isolated_without_directory"].items():
                gaps[key].update(counts)
        self.context = "combined inventory"
        scope = self.scope(COMPANIES[0])
        for name in COMPANIES[1:]:
            scope.extend(["--also", f"{self.examples.name}/{name}"])
        html = self.temp / "combined.html"
        combined = self.cli("report", "fields", *scope, "--html", html)
        covered = {combined["roots"][case.source]["pillar"] for name in companies
                   for case in self.link_cases(name) if case.qualifying is None}
        require(len(covered) == 15, "Exercise conditional links from each source pillar")
        require(combined["directories"] == len(COMPANIES) and explorer(html)[1] == combined
                and combined["usage"]["fields"] == registry["fields"]
                and combined["usage"]["schemas_used"] == registry["schemas"]
                and all(v["records"] > 0 and not v["invalid"] for v in combined["roots"].values())
                and combined["records"] == sum(c["records"] for c in companies.values()),
                "Combined inventory differs from the individual company reports")
        return {
            "passed": True, "commands": self.commands, "pdfs": self.pdfs, "profiles": PROFILES,
            "registry": registry, "usage": combined["usage"],
            "connections": {"linked_types": len(observed), "no_declared_links": sorted(self.types - declared),
                            "declared_type_pairs": len(self.declared), "observed_type_pairs": len(self.observed),
                            "isolated_without_directory": gaps},
            "records": combined["records"], "unmapped": combined["unmapped"],
            "companies": companies,
            "expected_missing_count": len(self.missing), "expected_missing": self.missing,
            "without_comparable_periods": sum(
                c["divergence"] == "no_comparable_periods" for c in companies.values()),
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    parser.add_argument("--site-indexes", type=Path,
                        help="Also compare every link and source digest with dist/agents/examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-check-") as directory:
        matrix = Matrix(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory), args.site_indexes)
        try:
            result = matrix.check()
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = {"passed": False, "where": matrix.context, "error": str(error)}
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
