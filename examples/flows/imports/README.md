# Which imports can a reviewer account for?

A provider reports that an import succeeded. The company expected a
reading for each of three customers. A receipt with two accepted rows and
zero rejections is internally consistent. It still leaves a customer out.

Compare the finished attempts with a separately prepared manifest. Run from
the repository root on a stable checkout with the matching tools.

```sh
corpospec report imports --schema
corpospec report imports . --corpospec-dir examples/acme \
  --manifest examples/flows/imports/acme.json --check --html usage.html
corpospec-report imports . --corpospec-dir examples/creator-acme \
  --manifest examples/flows/imports/creator-acme.json --json --check
```

[ACME](acme.json) imports 64, 19 and 3 workflow runs. The source key is a
customer ID followed by the last day of the month. Switching two readings
can preserve the total of 86. It changes each affected record's revision.
[Creator ACME](creator-acme.json) keys an audience reading by platform
channel ID. The example check compares the reported 73,524 subscribers with
the channel statistics.

## Prepare a manifest

1. Obtain the expected population from a separately reviewed source. Agree
   which account, dataset, target type and finish dates it covers. The CLI
   reads explicit files locally and makes no provider requests.
2. Set `version` to 1. Set `binding` to the canonical binding ID. Anchor
   the binding and provider using `binding_hash` and `integration_hash`.
   Use `corpospec content-hash FILE` on each reviewed revision. Never include
   tokens or account credentials. Select `from` and `as_of` as inclusive
   finish dates in YYYY-MM-DD form.
3. For each expected row give its `key`, canonical local `record` ID and
   `content_hash`. A key is an array of strings ordered as in `key_fields`.
   Every key maps to one distinct record. Review this mapping with the
   provider extract. The CLI cannot infer foreign identifiers from local IDs.
4. For every run, including failed attempts, supply its `run_key`, the
   `receipt_hash` of the full run, and two lists of keys, `accepted` and
   `rejected`. A key can occur once per attempt. A run with two accepted
   records needs exactly the two keys mapped to those records. The record
   list itself has no ordering requirement. Rejected keys come from the
   supplied log. The local receipt only attests their count.
5. Check every discrepancy. Inspect the restricted source and original log
   locally. Keep the manifest private. Do not refresh hashes automatically
   to resolve a mismatch. Review the changed records first.

Use nonblank exact key components. Without a source contract they are
opaque. With a contract the review checks enumerated choices and supports
`string`, `boolean` (`true` or `false`), `integer` (base ten without extra
signs or leading zeroes) and `date` (YYYY-MM-DD). The manifest accepts
up to 8 MiB, 10,000 expected rows, 32 fields per key, 1,024 attempts and
1,024 UTF-8 bytes per key component. Choose a narrower window for larger
populations. Each window is independent.

## Read the result

| Attempt | Receipt | Accepted keys | Rejected keys | Unique rows matched so far |
| --- | --- | --- | --- | ---: |
| 2 March | Failed | None | A | 0 |
| 3 March | Partial | A, B | C | 2 |
| 4 March | Succeeded | C | None | 3 |

The company has three matched rows, including two recoveries. A later
attempt that accepts A again blocks the review, even though all three rows
remain present. A later rejection also needs review. A failed batch with
zero rows supplies no identities to reconcile.

A retry must start after the previous rejection finished. Same-day and
overlapping dates cannot establish that order. Repeated rejections add to
the attempt totals. The eventual acceptance counts once. Reports sort by
finish date, start date and run key. Only the ordinal appears in the review.

`--check` exits unsuccessfully on any unresolved import. An invalid manifest,
ambiguous identity, wrong scope or invalid checkout can stop the command
before it creates a report. A valid review with missing or disputed rows
keeps its findings available as JSON, text and optional offline HTML. A
new HTML filename is required. The report withholds identifiers and hashes.
Counts and dates can still reveal business activity.

## Scope of the evidence

Dates cover the event being imported. An order must have been placed, an
execution completed, a stock movement dated and an invoice issued or
received by the finish day. Bank records use the booking date and inherit
their issuer from the account. Audiences inherit the channel owner. Channel
publication, first sync and audience events must occur in sequence where
applicable. Timestamps use UTC. A measurement period must end by import.
The review cutoff also applies to the observation's recording date and to
the current channel or audience sync timestamp.

The command compares **current revisions** against supplied hashes. Keep
the original checkout and manifest for a historical review. The calculation
cannot establish earlier contents from mutable documents, completeness of
the source, independence of the manifest or execution of a payment. Use
[confirmations](../confirmations/) for separately authorized observation
receipts. Check source totals and commercial terms before billing.

Run `python3 scripts/check_imports.py` to reproduce the public examples and
the temporary invoice and bank cases. It compares both CLI adapters and
checks the reviewed mapping independently of the import report.
