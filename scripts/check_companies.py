#!/usr/bin/env python3
"""Exercise the published companies with both CLI interfaces and print a JSON audit.

Run cargo build --locked --workspace --bins first. Typst and the template packages
must be available as in CI. Use --examples-root to check a site export instead.
Temporary output is discarded. A passing run means the interfaces agree. It
does not certify any company's financial position, readiness or controls.
"""

import argparse
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
COMPANIES = ("acme", "creator-acme", "fieldwork", "forge", "relay", "roastery", "studio", "swim")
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


def explorer(path):
    html = path.read_text(encoding="utf-8")
    require("Content-Security-Policy" in html and "</html>" in html, f"Incomplete {path.name}")
    _, tag, data = html.partition('<script type="application/json" id="data">')
    require(tag and "</script>" in data, f"Missing data in {path.name}")
    return json.loads(data.split("</script>", 1)[0])


class Matrix:
    def __init__(self, binaries, examples, temp):
        self.bin = binaries
        self.temp = temp
        self.examples = examples
        self.commands = 0
        self.pdfs = 0
        self.missing = []
        self.context = "registry"

    def run(self, *args, missing=None):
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
        require(result.returncode == 0,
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
        for slug in slugs:
            expected = json.loads((published / f"{slug}.schema.json").read_bytes())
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
        for profile in PROFILES:
            pair = []
            for tool in [("corpospec-report", "generate"), ("corpospec", "report", "generate")]:
                target = self.temp / f"{self.context}-{profile}-{tool[0]}.pdf"
                self.run(*tool, *scope, "--profile", profile, "--output", target)
                pdf = target.read_bytes()
                require(pdf.startswith(b"%PDF-") and pdf.rstrip().endswith(b"%%EOF")
                        and b"startxref" in pdf, f"Incomplete {target.name}")
                pair.append(pdf)
                self.pdfs += 1
            require(pair[0] == pair[1], f"CLI outputs differ for {profile}")

    def company(self, name):
        self.context = name
        scope = self.scope(name)
        insights = self.validate(*scope)
        tree = self.cli("tree", *scope)
        pillars = self.cli("report", "pillars", *scope)
        audit = json.loads(self.run("corpospec-report", "pillars", *scope, "--json"))
        require(audit == pillars and len(audit["pillars"]) == 15
                and audit["validation_errors"] == audit["invalid_records"] == 0
                and audit["model_present"] and audit["requirements_met"] is True
                and all(p["mode"] and set(p["gaps"]) <= {"planned"} for p in audit["pillars"].values()),
                "Pillar reports differ, contain invalid records or miss a requirement")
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
        fields = self.cli("report", "fields", *scope)
        standalone = json.loads(self.run("corpospec-report", "fields", *scope, "--json"))
        require(standalone == fields and fields["records"] > 0 and not fields["invalid"],
                "Field inventories differ or contain invalid records")
        sources = self.cli("report", "fields", *scope, "--sources")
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
        self.context = "combined inventory"
        scope = self.scope(COMPANIES[0])
        for name in COMPANIES[1:]:
            scope.extend(["--also", f"{self.examples.name}/{name}"])
        html = self.temp / "combined.html"
        combined = self.cli("report", "fields", *scope, "--html", html)
        require(combined["directories"] == len(COMPANIES) and explorer(html)[1] == combined
                and combined["usage"]["fields"] == registry["fields"]
                and combined["usage"]["schemas_used"] == registry["schemas"]
                and all(v["records"] > 0 and not v["invalid"] for v in combined["roots"].values())
                and combined["records"] == sum(c["records"] for c in companies.values()),
                "Combined inventory differs from the individual company reports")
        return {
            "passed": True, "commands": self.commands, "pdfs": self.pdfs, "profiles": PROFILES,
            "registry": registry, "usage": combined["usage"],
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
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-check-") as directory:
        matrix = Matrix(args.bin_dir.resolve(), args.examples_root.resolve(), Path(directory))
        try:
            result = matrix.check()
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = {"passed": False, "where": matrix.context, "error": str(error)}
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
