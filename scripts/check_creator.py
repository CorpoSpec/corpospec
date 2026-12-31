#!/usr/bin/env python3
"""Replay Creator ACME's Q3 campaign against the company and signed test fixtures."""

import argparse
from contextlib import contextmanager
from datetime import date, timedelta
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_programs import ACCOUNT, FLOWS, ROOT, Matrix, check, example, require, write

FLOW = FLOWS / "creator-q3/flow.json"
DEAL = "creator/sponsorships/2026-q3-pipeline-deal"
STREAM = "creator/revenue-streams/pipeline-campaign"
CONTRACT = "legal/contracts/agreements/pipelineco"
CUSTOMER = "commercial/customers/pipelineco"
SERIES = "creator/content-series/weekly-deepdive"
CHANNEL = "creator/channels/main-channel"
OUTLET = "creator/outlets/main-video"
VIEWS = "metrics/definitions/video-views"
READING = "metrics/snapshots/pipelineco-october"
OWNER = "entity/creator-acme"
INVOICE = "financials/subledger/invoices-issued/pipelineco-q3"
BANK = "financials/subledger/bank-transactions/pipelineco-q3"
NUMBER = "CA-2026-091"
START, END, PAID = "2026-07-01", "2026-09-30", "2026-10-12"
SNAPSHOT = "2026-10-01T03:14:00Z"
# Each cumulative video counter is observed once, on October 1.
EPISODES = {
    "creator/videos/warehouse-lag": ("2026-07-08", "LagTrace07a", 34128),
    "creator/videos/refund-ledger": ("2026-08-12", "BooksAug12b", 42107),
    "creator/videos/trial-cohorts": ("2026-09-09", "TrialSep09c", 29814),
}


def placement(video):
    return f"creator/publications/{video.rsplit('/', 1)[-1]}"


def plan():
    last_release = max(day for day, _, _ in EPISODES.values())
    due = (date.fromisoformat(last_release) + timedelta(days=45)).isoformat()
    agreement = [
        check("customer", CUSTOMER, master_subscription_agreement=CONTRACT),
        check("contract", CONTRACT, counterparty=CUSTOMER, effective_date=START, expiration_date=END),
        check("sponsorship", DEAL, status="closed", contract=CONTRACT, channel=CHANNEL,
              associated_revenue_stream=STREAM, **{"period.start": START, "period.end": END,
                                                   "deal_value.currency": "USD"}),
    ]
    published = [
        check("channel", CHANNEL, entity_id=OWNER, platform="youtube"),
        check("publication-outlet", OUTLET, entity=OWNER, medium="video",
              channel=CHANNEL, platform="youtube", opened_on="2025-04-20"),
        check("content-series", SERIES, channel=CHANNEL),
    ]
    audience = [
        check("metric", VIEWS, unit="count", **{"source.integration": "integrations/sources/youtube"}),
        check("metric-snapshot", READING, period=SNAPSHOT[:7], recorded_at=SNAPSHOT[:10],
              provenance="derived", **{"values.metric": VIEWS, "values.unit": "count",
                                      "values.value": sum(v for _, _, v in EPISODES.values())}),
    ]
    for video, (day, platform_id, views) in EPISODES.items():
        published.append(check(
            "video", video, channel=CHANNEL, content_series=SERIES, published_at=f"{day}T16:00:00Z",
            platform_video_id=platform_id, has_paid_product_placement=True,
            privacy_status="public", upload_status="processed",
        ))
        published.append(check(
            "publication", placement(video), work=video, outlet=OUTLET, entity=OWNER,
            published_on=day, sponsorship=DEAL, revenue_stream=STREAM, invoice=INVOICE,
        ))
        audience.append(check(
            "video", video,
            **{"provenance.synced_at": SNAPSHOT, "statistics.view_count": views},
        ))
        audience.append(check(
            "publication", placement(video),
            **{"measurements.definition": VIEWS, "measurements.evidence": f"{video}.yaml",
               "measurements.period_start": day, "measurements.period_end": SNAPSHOT[:10],
               "measurements.value.units": views, "measurements.value.scale": 0,
               "measurements.value.unit": "count"},
        ))
    settlement = [
        check("invoice-issued", INVOICE, customer=CUSTOMER, entity=OWNER, currency="USD",
              invoice_number=NUMBER, status="paid", issued_at=last_release, due_at=due,
              **{"payments.bank_transaction": BANK}),
        check("bank-account", ACCOUNT, entity=OWNER),
        check("bank-transaction", BANK, bank_account=ACCOUNT, account_key="operating",
              currency="USD", counterparty=CUSTOMER, reference=NUMBER, booking_date=PAID,
              value_date=PAID, reconciliation_status="reconciled", reconciled_to=INVOICE),
    ]
    return dict(version="corpospec.lifecycle/v1", stages=[
        dict(id="agree", title="Identify the sponsor and contract window", checks=agreement),
        dict(id="publish", title="Match the three introductions to their releases", after=["agree"],
             checks=published),
        dict(id="audience", title="Compare view counters on the same day", after=["publish"],
             checks=audience),
        dict(id="settle", title="Locate the invoice and its payment", after=["publish"],
             checks=settlement),
    ])


def targets(links, source, field):
    # Keep one occurrence per array index, including repeated references.
    return sorted(edge["target"] for edge in links["links"] if edge["source"] == f"{source}.yaml"
                  for path in edge["fields"] if path == field or path.startswith(field + "["))


def campaign_matches(links):
    return targets(links, DEAL, "associated_videos") == sorted(f"{video}.yaml" for video in EPISODES)


def placements_match(links):
    # Resolve canonical filenames. A single invoice referenced by three
    # publications contributes to the receivable only once.
    credited = {edge["source"] for edge in links["links"]
                if edge["target"] == f"{DEAL}.yaml" and "sponsorship" in edge["fields"]
                and edge["source"].startswith("creator/publications/")}
    if credited != {f"{placement(video)}.yaml" for video in EPISODES}:
        return False
    invoices = set()
    for video in EPISODES:
        release = placement(video)
        if any(targets(links, release, field) != [f"{target}.yaml"] for field, target in [
            ("work", video), ("outlet", OUTLET), ("revenue_stream", STREAM),
            ("measurements[0].definition", VIEWS),
        ]):
            return False
        billed = targets(links, release, "invoice")
        if len(billed) != 1:
            return False
        invoices.update(billed)
    return invoices == {f"{INVOICE}.yaml"}


def check_links(links):
    require(campaign_matches(links), "Campaign deliverables differ")
    require(placements_match(links), "Expected three distinct placements on one invoice")
    require(targets(links, OUTLET, "channel") == [f"{CHANNEL}.yaml"] and
            targets(links, READING, "values") == [f"{VIEWS}.yaml"],
            "Outlet or aggregate measurement lost its source")
    series = targets(links, SERIES, "episodes")
    require(all(series.count(f"{video}.yaml") == 1 for video in EPISODES),
            "Series is missing an episode or repeats it")
    require(targets(links, INVOICE, "payments") == [f"{BANK}.yaml"] and
            targets(links, BANK, "reconciled_to") == [f"{INVOICE}.yaml"],
            "Expected one receipt applied to one invoice")


def balances(report):
    require(report["period_unit"] == "month" and report["units"]["video-views"] == "views" and
            all(report["units"][key] == "USD" for key in ("unbilled", "receivable", "cash")),
            "Campaign units differ")
    facts = {(f["document"], f["pointer"]): f["value"] for f in report["facts"]}
    fee = facts[DEAL, "/deal_value/amount"]
    invoice = facts[INVOICE, "/total_gross"]
    paid = facts[BANK, "/amount"]
    require(fee == invoice == facts[INVOICE, "/payments/0/amount"] == paid > 0, "USD totals differ")
    require([facts[STREAM, f"/monthly_amounts/{i}/amount/amount"] for i in range(2)] == [0, paid],
            "Cash basis differs")
    views = [facts[video, "/statistics/view_count"] for video in EPISODES]
    require(views == [count for _, _, count in EPISODES.values()], "Video snapshot differs")
    runs = {run["scenario"]: run for run in report["runs"]}
    for name, count in [("recorded", 3), ("final-episode-held", 2)]:
        run = runs[name]
        require(len(run["periods"]) == 4 and not run["pending"], "Unexpected time horizon")
        for month, period in enumerate(run["periods"], 1):
            # Independent roll-forward, in July through October order.
            placements = min(count, month)
            cash = paid if placements == 3 and month == 4 else 0
            unbilled = fee if placements < 3 else 0
            expected = {"placements": placements, "unbilled": unbilled, "cash": cash,
                        "receivable": fee - cash - unbilled, "collection-window": int(month == 4),
                        "video-views": sum(views[:count]) if month == 4 else 0}
            require(period["period"] == month and period["balances"] == expected,
                    f"Wrong {name} balances for month {month}")
    return invoice, paid, sum(views)


def replay(matrix, company):
    cli = matrix.cli
    scope = ["--corpospec-dir", company]
    matrix.context = "company"
    require(cli("validate", *scope)["passed"], "Invalid company")
    require(cli("report", "pillars", *scope, "--check")["requirements_met"],
            "The company's declared requirements are unmet")
    check_links(cli("report", "links", *scope, "--require-connected"))
    fields = cli("report", "fields", *scope)["roots"]
    for schema, paths, count in [
        ("publication-outlet", ["platform", "channel"], 1),
        ("publication", ["sponsorship", "invoice", "measurements.definition"], len(EPISODES)),
        ("metric-snapshot", ["period", "recorded_at", "values.metric", "values.value"], 1),
    ]:
        require(all(fields[schema]["fields"][key] == count for key in paths),
                f"Expected {count} campaign records with {schema} fields")
    controls = write(matrix.temp / "plan.json", plan())
    review = cli("lifecycle", *scope, "--plan", controls, "--require", "settle")
    require(all(c["matched"] == c["selected"] == 1 for stage in review["stages"]
                for c in stage["checks"]), "Expected one matching record for each check")

    matrix.context = "campaign"
    invoice, paid, views = balances(cli("flow", "compare", FLOW, *scope))
    # Lifecycle checks traverse all array members. Compare this complete small
    # fixture canonically to bind each indexed amount to its actual month.
    stream = dict(id=STREAM, name="PipelineCo campaign receipts", kind="sponsorship",
                  channel=CHANNEL, sponsorship=DEAL, currency="USD", monthly_amounts=[
                      dict(month=month, amount=dict(amount=value, currency="USD"))
                      for month, value in [("2026-09-01", 0), ("2026-10-01", paid)]])
    expected_stream = write(matrix.temp / "stream.json", stream)
    require(cli("content-hash", company / f"{STREAM}.yaml") == cli("content-hash", expected_stream),
            "Check campaign stream fields and cash months")

    matrix.context = "settlement"
    account = dict(entity=OWNER, unit="USD", account=ACCOUNT)
    ledger = dict(version="corpospec.reconcile/v1", flow="pipelineco-q3", scenario="recorded",
                  stock="cash", **account, expected=[dict(id=NUMBER, period=4, amount=invoice)],
                  recorded=[dict(id="pipeline-paid", expected_id=NUMBER, period=4, amount=paid,
                                 evidence=BANK, **account)])
    require(cli("reconcile", FLOW, "-", *scope, data=ledger)["passed"], "Cash did not reconcile")

    # The two existing demonstration signers cover completion at the end of
    # the campaign window and one payment. They make no statement about views.
    matrix.context = "signed events"
    events = example("close/creator-events.json")
    require(events["start"] == START and events["end"] == PAID and events["events"] == [
        dict(type="activity", id="pipeline-delivered", entity=OWNER, date=END,
             action="campaign-completed", subject=DEAL, quantity=len(EPISODES), unit="integrations"),
        dict(type="cash", posting=dict(id="pipeline-paid", entity=OWNER, account="operating-usd",
                                       date=PAID, currency="USD", amount=paid * 100)),
    ], "Signed fixture scope or units differ from company records")
    signed = cli("verify-events", FLOWS / "close/creator-events.json",
                 "--policy", FLOWS / "close/creator-trust.json",
                 "--evidence", FLOWS / "close/creator-observations.json", "--as-of", "2026-10-14")
    require(signed["passed"] and signed["quorum"] == 2, "Unconfirmed campaign or payment")
    return dict(placements=len(EPISODES), snapshot=SNAPSHOT, video_views=views,
                september_receivable_usd=invoice, october_cash_usd=paid,
                verified_events=[c["id"] for c in signed["checks"]])


def challenges(matrix, company, paid):
    """Perturb one source at a time, keeping the complete company intact."""
    root = matrix.temp / "changed"
    shutil.copytree(company, root, symlinks=True)
    scope = ["--corpospec-dir", root]
    matrix.context = "challenge cases"

    @contextmanager
    def replace(document, before, after):
        path = root / f"{document}.yaml"
        require(path.resolve(strict=True).is_relative_to(root), "Challenge must stay in the copy")
        original = path.read_text(encoding="utf-8")
        require(original.count(before) == 1, f"Update challenge for {document}")
        path.write_text(original.replace(before, after), encoding="utf-8")
        try:
            yield
        finally:
            path.write_text(original, encoding="utf-8")

    final = "creator/videos/trial-cohorts"

    def drift(field, stage="settle"):
        held = matrix.cli("lifecycle", *scope, "--plan", matrix.temp / "plan.json",
                          "--require", stage, code=1)
        require(any(field in c["failed_fields"] for s in held["stages"] for c in s["checks"]),
                f"Did not detect {field} drift")
        if stage == "audience":
            require(any(s["id"] == "settle" and s["status"] == "observed" for s in held["stages"]),
                    "A change in view counts affected the fixed-price settlement")

    for document, field, before, after in [
        (DEAL, "deal_value.currency", "currency: USD", "currency: EUR"),
        (BANK, "account_key", "account_key: operating", "account_key: tax-reserve"),
        (INVOICE, "due_at", "2026-10-24", "2026-10-25"),
        (placement(final), "published_on", 'published_on: "2026-09-09"', 'published_on: "2026-09-08"'),
        (final, "has_paid_product_placement", "has_paid_product_placement: true",
         "has_paid_product_placement: false"),
    ]:
        with replace(document, before, after):
            drift(field)

    for document, field, before, after in [
        (final, "provenance.synced_at", SNAPSHOT, "2026-10-02T03:14:00Z"),
        (placement(final), "measurements.value.unit", "unit: count", "unit: hours"),
        (READING, "values.value", "value: 106049", "value: 106050"),
    ]:
        with replace(document, before, after):
            drift(field, "audience")

    # A plausible number with the wrong dimension must fail even without
    # a campaign plan or a second reading of the same metric.
    for document in (READING, placement(final)):
        with replace(document, "unit: count", "unit: USD"):
            invalid = matrix.cli("validate", *scope, code=1)
            require(any("unit must match the linked metric" in e
                        for layer in invalid["layers"] for e in layer["errors"]),
                    "A view count was accepted as a currency amount")
            held = matrix.cli("report", "pillars", *scope, "--check", code=1)
            require(not held["requirements_met"] and held["validation_errors"] > 0,
                    "The company review ignored a metric unit mismatch")

    # Swapping observations preserves the sum but breaks both work-level checks.
    with replace(placement(final), "units: 29814", "units: 42107"), \
            replace(placement("creator/videos/refund-ledger"), "units: 42107", "units: 29814"):
        drift("measurements.value.units", "audience")

    with replace(placement(final), DEAL, "creator/sponsorships/2026-q2-techbrand"):
        invalid = matrix.cli("validate", *scope, code=1)
        require(any("associated videos" in e for layer in invalid["layers"] for e in layer["errors"]),
                "Unrelated sponsor accepted a placement")

    with replace(placement(final), f"work: {final}", "work: creator/videos/refund-ledger"):
        require(not placements_match(matrix.cli("report", "links", *scope, "--check")),
                "A repeated placement completed the campaign")
        drift("work")

    # The newsletter needs no invoice. The three sponsored placements do.
    with replace(placement(final), f"invoice: {INVOICE}\n", ""):
        report = matrix.cli("report", "pillars", *scope, "--check", code=1)
        require(any(c["schema"] == "publication" and "invoice" in c["fields"]
                    and not c["passed"] and c["qualifying"] == 2
                    for c in report["pillars"]["creator"]["checks"]),
                "The required placement-to-invoice link was optional")

    # A billed amount per publication would triple the shared invoice.
    with replace(INVOICE, f"total_gross: {paid}", f"total_gross: {paid * len(EPISODES)}"):
        result = matrix.cli("flow", "compare", FLOW, *scope, code=1)
        require(any(c["stock"] == "receivable" and not c["passed"] for c in result["runs"][0]["checks"]),
                "The same invoice was billed for each placement")

    for document, field, amount, stock in [
        (BANK, "amount", paid, "cash"),
        (INVOICE, "total_gross", paid, "receivable"),
        (final, "view_count", EPISODES[final][-1], "video-views"),
    ]:
        with replace(document, f"{field}: {amount}", f"{field}: {amount - 1}"):
            result = matrix.cli("flow", "compare", FLOW, *scope, code=1)
            require(any(c["stock"] == stock and not c["passed"] for c in result["runs"][0]["checks"]),
                    f"Did not detect {stock} discrepancy")

    # A third valid video link alone does not establish a Q3 placement.
    with replace(DEAL, final, "creator/videos/q1-livestream-ama"):
        links = matrix.cli("report", "links", *scope, "--check")
        require(not campaign_matches(links), "An unrelated episode completed the campaign")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="creator-q3-") as directory:
        matrix = Matrix(args.bin_dir.resolve() / "corpospec", args.examples_root.resolve(), Path(directory))
        try:
            company = matrix.examples / "creator-acme"
            result = replay(matrix, company)
            challenges(matrix, company, result["october_cash_usd"])
            result.update(passed=True, commands=matrix.commands, expected_cli_failures=matrix.negatives)
        except (ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as error:
            result = dict(passed=False, where=matrix.context, error=str(error))
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
