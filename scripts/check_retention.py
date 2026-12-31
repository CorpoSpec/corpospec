#!/usr/bin/env python3
"""Replay Swim's synthetic retention history in isolated copies, without provider calls."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_companies import ROOT, require
from example_release import CURRENT, header, manifest_version


ACTION = "privacy/retention-actions/withdrawal-evidence"
ASSET = "legal/security/assets/permission-ledger"
SCHEDULE = "privacy/retention/withdrawal-evidence"
ENTITY = "entity/company"
SCENARIO = ROOT / "examples/flows/retention/withdrawal-evidence.yaml"
PLACED, RELEASED, DONE = "2027-04-08", "2027-04-13", "2027-04-14"
TRIGGER, DUE = "2026-04-10", "2027-04-10"
SECRET_MARKERS = ("guardian-17", "receipt-042", "ella-reed", "evidence/simulated", "Review the withdrawal")


def replace(text, old, new):
    require(text.count(old) == 1, f"Update the retention fixture at {old[:36]}")
    return text.replace(old, new)


class Review:
    def __init__(self, binary_dir, source, tmp):
        self.binary_dir = binary_dir
        self.source = source
        self.tmp = tmp
        self.commands = 0
        self.rejected = 0

    def company(self, name, action):
        destination = self.tmp / name
        shutil.copytree(self.source, destination, symlinks=True)
        path = destination / f"{ACTION}.yaml"
        require(path.resolve(strict=True) == path, "Expected a local retention action")
        path.write_text(action, encoding="utf-8")
        return destination

    def invoke(self, *args, status=0):
        self.commands += 1
        result = subprocess.run(
            [self.binary_dir / args[0], *args[1:]], cwd=self.tmp, timeout=60,
            text=True, capture_output=True, env={**os.environ, "NO_COLOR": "1"},
        )
        require(result.returncode == status,
                f"Unexpected exit {result.returncode} for {' '.join(map(str, args))}: {result.stderr[:250]}")
        return result.stdout

    def validate(self, company, completed):
        scope = (self.tmp, "--corpospec-dir", company.name, "--format", "json")
        validation = json.loads(self.invoke("corpospec", "validate", *scope))
        require(validation["passed"] and len(validation["layers"]) == 7, "Expected all validation layers")
        pillars = json.loads(self.invoke("corpospec", "report", "pillars", *scope, "--check"))
        require(pillars["requirements_met"], "Missing operating evidence")
        graph = json.loads(self.invoke("corpospec", "report", "links", *scope, "--require-connected"))
        edges = {(e["target"], k) for e in graph["links"] if e["source"] == f"{ACTION}.yaml" for k in e["fields"]}
        expected = {(f"{ENTITY}.yaml", "entity"), (f"{ASSET}.yaml", "asset"), (f"{SCHEDULE}.yaml", "schedule"),
                    ("privacy/consents/guardian-17.yaml", "consent"),
                    ("privacy/processing-records/progress-notes.yaml", "processing_record")}
        if completed:
            expected.add(("people/team/ella-reed.yaml", "completion.performed_by"))
        require(edges == expected, "Unexpected retention dependencies")
        boundaries = {b["field"] for b in graph["boundaries"]
                      if b["source"] == f"{ACTION}.yaml" and b["kind"] == "artifact"}
        expected = {"holds[0].evidence", "holds[0].release_evidence", "completion.evidence"} if completed else set()
        require(boundaries == expected, "Unexpected retention evidence references")

    def snapshot(self, company, date, state, elapsed=0, unheld=0, completed=None):
        expected = state not in (None, "due") and not unheld
        args = (self.tmp, "--corpospec-dir", company.name, "--as-of", date, "--check")
        reports = []
        for cmd in (("corpospec", "report", "retention", "--format", "json"),
                    ("corpospec-report", "retention", "--json")):
            raw = self.invoke(*cmd, *args, status=0 if expected else 1)
            require(not any(marker in raw for marker in SECRET_MARKERS), "Unexpected private detail")
            reports.append(json.loads(raw))
        result = reports[0]
        require(result == reports[1], "Different reports from the two CLIs")
        require(result["basis"] == "operational_review" and result["as_of"] == date
                and result["passed"] is expected, f"Unexpected review on {date}")
        if state is None:
            require(not result["actions"], "Disclosed a future action")
            return result
        require(len(result["actions"]) == 1, "Expected one triggered action")
        entry = result["actions"][0]
        require((entry["id"], entry["entity"], entry["asset"], entry["schedule"]) == (ACTION, ENTITY, ASSET, SCHEDULE),
                "Incorrect retention scope")
        require((entry["state"], entry["triggered_on"], entry["due_on"], entry["scheduled_disposition"])
                == (state, TRIGGER, DUE, "secure_wipe"), f"Unexpected state on {date}")
        require((entry["days_after_due"], entry["unheld_days"], entry["completed_on"])
                == (elapsed, unheld, completed), f"Incorrect elapsed time on {date}")
        return result

    def reject(self, name, action, error, alternate=False):
        company = self.company(name, action)
        if alternate:
            # Give the incorrect asset a real same-entity record so resolution
            # succeeds and the schedule coverage check must catch the swap.
            path = company / f"{ASSET}.yaml"
            require(path.resolve(strict=True) == path, "Expected a local asset")
            other = path.with_name("alternate.yaml")
            require(not other.exists() and not other.is_symlink(), "Unexpected alternate asset")
            other.write_text(replace(path.read_text(encoding="utf-8"), f"id: {ASSET}",
                                     "id: legal/security/assets/alternate"), encoding="utf-8")
        scope = (self.tmp, "--corpospec-dir", name)
        validation = json.loads(self.invoke("corpospec", "validate", *scope, "--format", "json", status=1))
        issues = [e for layer in validation["layers"] if layer["layer"] == 4 for e in layer["errors"]]
        require(any(error in issue for issue in issues), f"Missing validation failure for {name}")
        # A broken checkout must not produce even an earlier, partial report.
        raw = self.invoke("corpospec", "report", "retention", *scope, "--as-of", "2026-06-01",
                          "--format", "json", status=1)
        require(not raw, f"Unexpected report from {name}")
        self.rejected += 1


def run(review):
    original = (review.source / f"{ACTION}.yaml").read_text(encoding="utf-8")
    timeline = SCENARIO.read_text(encoding="utf-8")
    # Only the generated schema comment changes between these releases.
    # Keep every byte of the actual batch under comparison.
    previous = header("retention-action", manifest_version(review.source))
    current = header("retention-action", CURRENT)
    require(original.startswith(previous) and timeline.startswith(current + original[len(previous):])
            and "batch: receipt-042" in original,
            "The simulation must extend the unchanged acknowledgement batch")
    for suffix in ("placement", "release", "completion"):
        require(timeline.count(f"evidence/simulated/retention/042-{suffix}") == 1, "Missing simulation evidence")
    asset = (review.source / f"{ASSET}.yaml").read_text(encoding="utf-8")
    require("disposal_method: secure_wipe" in asset, "The fixture expects a secure-wipe ledger")
    base = review.company("baseline", original)
    held = review.company("hold", timeline.split("    released_on:")[0])
    released = review.company("release", timeline.split("completion:")[0])
    complete = review.company("complete", timeline)
    review.validate(base, False)
    review.validate(complete, True)
    review.snapshot(complete, "2026-04-09", None)
    history = (
        ("2026-06-01", "pending", 0, base),
        ("2027-04-07", "pending", 0, base),
        (PLACED, "held", 0, held),
        (DUE, "held", 0, held),
        ("2027-04-12", "held", 2, held),
        (RELEASED, "due", 3, released),
    )
    for date, state, elapsed, source in history:
        result = review.snapshot(complete, date, state, elapsed)
        require(result == review.snapshot(source, date, state, elapsed), f"Future evidence changed {date}")
        holds = [] if date < PLACED else [{"placed_on": PLACED, "released_on": RELEASED if date >= RELEASED else None}]
        require(result["actions"][0]["holds"] == holds, f"Incorrect visible holds on {date}")
    closed = review.snapshot(complete, DONE, "completed", 4, 1, DONE)["actions"][0]
    require(closed["intervals"] == [
        {"start": DUE, "end": RELEASED, "held": True, "days": 3},
        {"start": RELEASED, "end": DONE, "held": False, "days": 1},
    ], "Incorrect hold and gap intervals")
    exports = []
    for i, cmd in enumerate((("corpospec", "report", "retention"), ("corpospec-report", "retention"))):
        path = review.tmp / f"timeline-{i}.html"
        args = (*cmd, review.tmp, "--corpospec-dir", complete.name, "--as-of", DONE, "--html", path)
        review.invoke(*args, "--check", status=1)
        original_html = path.read_text(encoding="utf-8")
        require(not any(marker in original_html for marker in SECRET_MARKERS), "Unexpected private HTML detail")
        payload = original_html.split('id="data">', 1)[1].split("</script>", 1)[0]
        require(json.loads(payload)["actions"] == [closed], "Unexpected HTML timeline")
        review.invoke(*args, status=1)
        require(path.read_text(encoding="utf-8") == original_html, "Report overwritten")
        exports.append(original_html)
    require(exports[0] == exports[1], "Different HTML from the two CLIs")
    review.snapshot(complete, "2028-04-10", "completed", 4, 1, DONE)
    review.snapshot(released, DONE, "due", 4, 1)
    review.snapshot(base, DUE, "due")
    prompt = review.company("same-day", replace(timeline, DONE, RELEASED))
    review.snapshot(prompt, DONE, "completed", 3, 0, RELEASED)

    review.reject("no-release-evidence", replace(timeline,
                  "    release_evidence: evidence/simulated/retention/042-release", ""), "release needs")
    review.reject("empty-reason", replace(timeline,
                  "Review the withdrawal acknowledgement before closing the batch.", '"\\u200b"'), "visible reason")
    review.reject("hidden-batch", replace(timeline, "receipt-042", '"receipt-\\u200b042"'), "visible batch")
    review.reject("held-at-completion", replace(timeline, "completion:", """  - placed_on: "2027-04-12"
    reason: Separate inquiry
    evidence: evidence/simulated/retention/042-second
completion:"""), "every hold")
    review.reject("early", replace(timeline, DONE, "2027-04-09"), "predates the retention deadline")
    review.reject("during-hold", replace(timeline, DONE, "2027-04-11"), "every hold")
    review.reject("asset", replace(timeline, ASSET, "legal/security/assets/alternate"), "outside schedule", True)
    review.reject("method", replace(timeline, "secure_wipe", "transfer_out"), "disposition differs")
    review.reject("shifted-due", replace(timeline, DUE, RELEASED), "calendar months")
    require((review.source / f"{ACTION}.yaml").read_text(encoding="utf-8") == original, "Baseline changed")
    return {"passed": True, "commands": review.commands, "history_comparisons": len(history),
            "rejected_copies": review.rejected, "nominal_days_to_completion": closed["days_after_due"],
            "unheld_days_to_completion": closed["unheld_days"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="corpospec-retention-") as directory:
        try:
            result = run(Review(args.bin_dir.resolve(), args.examples_root.resolve() / "swim", Path(directory).resolve()))
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = {"passed": False, "error": str(error)}
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
