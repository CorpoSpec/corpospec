# Confirm the recorded measurements

A calculation can balance even when two customers' usage figures have been
exchanged. This offline review compares the individual records with signed
observations from separately configured sources. The examples, authorities
and statements here are synthetic. Never use these trust policies for real
companies.

## A field survey

Run from the checkout root with the default report features enabled.

```sh
dir=examples/flows/confirmations/fieldwork
corpospec report confirmations . --corpospec-dir examples/fieldwork \
  --plan examples/flows/measures/fieldwork.json --as-of 2026-04-07 \
  --policy "$dir/policy.json" --evidence "$dir/evidence.json" \
  --check --html survey.html
```

The plan checks the award, bills, budget, cash and acreage. The two
confirmations apply to the **one** observation of 6.0 acres planted. They
cannot establish plant survival, the bill amounts, or whether the underlying
map is accurate. Its reference is included in the observed record. Map bytes
are outside this comparison.

Replace `evidence.json` with `disagreement.json` and choose a new output
file. The landholder recorded 5.9 acres. The calculation still passes and
the observation is contradicted. The command writes the review and exits
unsuccessfully with `--check`. Omit `--evidence` to see the unconfirmed state.

## Recurring services

```sh
dir=examples/flows/confirmations/acme
corpospec-report confirmations . --corpospec-dir examples/acme \
  --subscriptions --as-of 2026-04-01 --policy "$dir/policy.json" \
  --evidence "$dir/evidence.json" --check --json
```

The three customers recorded 64, 19 and 3 runs in March. Swap the first two
in a disposable copy. The sum remains 86 and billing coverage can still
pass. Two out of three records now disagree. This mode requires both
billing and observation coverage on active days and an active subscription
in each selected entity during the policy window. Payment, revenue
recognition and service quality remain separate reviews.

The January survey participation rate is a separate workforce observation.
The March policy cannot confirm that reading, even for the same entity.

## Select records and compare an inventory

Use a complete, stable checkout. Supply a verifier-controlled policy from
an independent channel. The reviewer must establish organization and key
ownership, revocation status, scope and the independence of the sources.
Different names, organizations and keys alone cannot establish independence.
Keep signed statements separate from the company directory.

```sh
dir=examples/flows/confirmations/fieldwork
corpospec report confirmations . --corpospec-dir examples/fieldwork \
  --record sustainability/observations/planted-area --as-of 2026-04-07 \
  --policy "$dir/policy.json" --inventory expected.json
corpospec verify-events expected.json --as-of 2026-04-07 \
  --policy "$dir/policy.json" --evidence "$dir/evidence.json"
```

The exported inventory contains expected events only. Independent sources
must create observations from their own controlled records. Never sign a
provided inventory on trust. The generic `verify-events` command compares
events. Run `confirmations` again with the evidence to enforce recording
dates and the plan or subscription checks against the current checkout.

Choose one selection.

- Repeat `--record` for canonical observation IDs without filenames or
  extensions. This tests only the listed readings. Source checks are null.
- Use `--plan` to check the plan and all its direct metric or impact
  observation inputs at `/value`. Targets, assumptions and derived results
  never add independent observations. Match the review date and the
  complete measurement window to the policy.
- Use `--subscriptions` for coverage on the policy window as described above.

The selection must resolve to 1–128 distinct readings. Use a completed
policy window. An unexpected event, contradiction, missing quorum or failed
source review prevents a pass. Invalid inputs stop the review. The JSON
inputs for policy and evidence are each bounded at 16 MiB. The review only
reads local files. Keep output private. It contains record and entity IDs,
source names, values, units and dates. HTML and inventory exports each
require a new filename.

## Event representation

Each `corpospec.events/v1` activity represents one recorded observation.
The action is `observe-reading`, the quantity is 1, the unit is `record`,
the entity is the canonical owner, and the date is the observation's
period end. The measured value stays inside the record, preserving zero,
negative quantities and the stated scale.

Use the same compact sorted UTF-8 JSON encoding as
[`content_hash`](../../../crates/corpospec-validate/src/integrity.rs).
Array order is significant. The two inputs below illustrate the structure
with placeholders for the decoded values.

```text
{"version":"corpospec.reading-id/v1","record":<canonical ID>}
{"version":"corpospec.reading/v1","schema":<registered slug>,"record":<whole observation>,"definition":<whole referenced metric or null>}
```

The event ID is `reading-` followed by the lowercase hexadecimal digest of
the first object. The subject is `reading/v1/sha256:` followed by the
lowercase hexadecimal digest of the second object. Correcting a value,
method, dimension, evidence reference or metric definition changes the
subject under the same ID. A dated metric reading must be recorded no
later than the statement that confirms it. Impact observations without a
recording date have no comparable recording cutoff.

Run `python3 scripts/check_confirmations.py` after building the workspace.
The test decodes the YAML independently, checks inventories and compares
both commands on 22 readings across six companies. Two more companies
exercise the empty-selection failure. No private signing keys are included.
