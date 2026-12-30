# Verify external observations

A campaign manager records delivery and a bank import shows a payment. Did
independent sources observe the same events? A local record alone leaves
that question open. Ask each source to sign what it observed, compare the
results with the expected events and preserve disagreements.

## Try Creator ACME

```sh
d=examples/flows/close
corpospec verify-events "$d/creator-events.json" \
  --policy "$d/creator-trust.json" --evidence "$d/creator-observations.json" \
  --as-of 2026-10-14 --format json
```

The [campaign](../../examples/creator-acme/creator/sponsorships/2026-q3-pipeline-deal.yaml)
has three associated videos. The [bank record](../../examples/creator-acme/financials/subledger/bank-transactions/pipelineco-q3.yaml)
shows a USD 18,500 payment on October 12. The exercise assumes the campaign
completed at the end of the agreed window. Its two test sources sign the
delivery and 1,850,000 US cents separately within each batch. Keys and
statements here are synthetic. The test private keys were discarded.

Try a date after October 20. Both statements are then too old. Change the
quantity in a copy of the expected events and check again on October 14.
The payment still matches, the delivery has two contradictions and the
command reports a hold with exit code 1.

## Implement a source

1. An operator provisions `corpospec.trust/v1` independently. Bind each source
   ID and organization to a distinct Ed25519 public key (32 raw bytes,
   hexadecimal) and inclusive validity interval. Fix the book, period,
   permitted entities, required confirmations and maximum statement age.
   Use separate books and trust roots for each tenant, environment and
   reporting window. Choose unambiguous identifiers, including when source
   systems reuse transaction numbers. Reject unreviewed changes to that policy.
2. Keep the `corpospec.events/v1` expected inventory separate. A cash event
   has a posting ID, entity, account, date, currency and signed nonzero amount
   in native minor units. An activity has an ID, entity, date, action, subject,
   positive integer quantity and unit. Specify the meaning of dates, units and
   account mappings before collecting evidence. Numbers are limited to
   ±(2⁵³ − 1). References and subjects are opaque identifiers, never opened.
3. In each source's own trust domain, extract independently observed facts
   from the original provider records. Map each item to an agreed stable ID
   and a unique external reference for that source. Keep a private trace back
   to the original. Never copy expected events into production observations.
   Sources may see different subsets. For example, a carrier and receiving
   warehouse can attest to delivery while a processor and bank attest to cash.
4. Sign the exact UTF-8 bytes of one JSON `corpospec.observations/v1` statement
   per source with Ed25519. Include source, book, start, end, issued_on and
   observations. Each observation contains `reference` and `event`. Put the
   original UTF-8 string into `payload` and the 64-byte signature into
   `signature_hex` in an envelope with the same `source`. Deliver the envelopes
   in a `corpospec.evidence/v1` bundle. Preserve whitespace inside the string.
   Private signing keys stay with the providers.
5. The verifier obtains its own trusted policy, expected events, observation
   bundle and reference date. It checks signatures before interpreting payloads.
   The report lists confirming and contradicting sources per ID, plus any
   unexpected IDs. It omits original statements, keys and provider references.
   Store reports as private business data.

Inspect the input schemas with `corpospec verify-events --schema expected`
and repeat with `policy`, `statement` and `evidence`. Use regular JSON files
up to 16 MiB each and statements up to 4 MiB. For Rust enable the `evidence`
feature and call `Policy::verify` with typed inputs. An importer can call
`Policy::inventory(events)` to check dates, IDs and units against the scope
before exporting expectations. This step checks no signatures.

## Acceptance and limits

- Require 2–32 distinct trusted sources with distinct organizations and keys,
  1–128 entities and 1–10,000 expected events. Reject duplicate IDs, duplicate
  source envelopes and repeated external references inside a statement.
- An observation date must be in the period. Issuance must fall between the end
  of the period and the verifier's date, inclusive, within the configured age
  (0–366 days). Keys must remain valid from issuance through verification.
- Every event must independently meet quorum. Any submitted contradiction,
  even from a minority, or any unexpected event prevents a pass. A well-formed
  mismatch produces a report before the nonzero exit. Malformed, expired,
  wrongly scoped or unauthenticated input produces no verification report.
- Verify that the configured organizations really are independent and that all
  required feeds arrived. A verifier cannot discover withheld statements,
  collusion, compromised keys or false source records. Set quorum to all
  authorities when every one must agree. Rotate or revoke trust out of band.
- This offline, read-only check has no cross-run memory. Re-running the same
  inputs returns the same verdict. A system that acts on a result needs its
  own durable replay protection, approvals and reconciliation. Verification
  alone never issues securities, moves funds or authorizes a dispatch.

The [linked close](CONSOLIDATION.md) derives cash expectations directly from
journal lines. Matching cash does not establish legal compliance, cap table
rights, exchange rates, noncash classifications or accounting completeness.
