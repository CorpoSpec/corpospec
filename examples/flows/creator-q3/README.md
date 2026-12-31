# Creator ACME’s PipelineCo campaign

When does the [Q3 sponsorship](../../creator-acme/creator/sponsorships/2026-q3-pipeline-deal.yaml)
turn into cash? Run from the repository root with a debug build of the CLI.

```sh
cargo build --locked -p corpospec-cli
target/debug/corpospec flow compare examples/flows/creator-q3/flow.json \
  --corpospec-dir examples/creator-acme
python3 scripts/check_creator.py
```

## Trace a placement to the bank

The [video outlet](../../creator-acme/creator/outlets/main-video.yaml) identifies the
[channel](../../creator-acme/creator/channels/main-channel.yaml). Each publication
links one video to the sponsorship, revenue stream and shared invoice. Start with
the [September placement](../../creator-acme/creator/publications/trial-cohorts.yaml)
and follow its invoice to the receipt.

```sh
target/debug/corpospec report links . --corpospec-dir examples/creator-acme \
  --from creator/publications/trial-cohorts \
  --to financials/subledger/bank-transactions/pipelineco-q3 --check
target/debug/corpospec report fields . --corpospec-dir examples/creator-acme \
  --schema publication
```

Three publications reference invoice CA-2026-091. Count the invoice once.
The [course newsletter](../../creator-acme/creator/publications/week-one.yaml)
shares the publication format and reports message deliveries without claiming
a sponsor or a separate invoice.

## Reproduce the balances

[The flow](flow.json) starts in July 2026. Each paid introduction adds one placement.
The fixed price becomes billable after the third. The model assumes full collection
of any billed amount in October, then checks that prediction against the records.
The separate [TechBrand example](../sponsorship.json) models a Q2 advance.

| Month | Placements to date | Unbilled USD | Receivable USD | Campaign cash USD |
| --- | ---: | ---: | ---: | ---: |
| July | 1 | 18,500 | 0 | 0 |
| August | 2 | 18,500 | 0 | 0 |
| September | 3 | 0 | 18,500 | 0 |
| October | 3 | 0 | 0 | 18,500 |

The [invoice](../../creator-acme/financials/subledger/invoices-issued/pipelineco-q3.yaml)
was issued on September 9, the final publication date. Its 45-day term ran to
October 24. The [operating account](../../creator-acme/financials/subledger/bank-transactions/pipelineco-q3.yaml)
received payment on October 12. The [cash-basis stream](../../creator-acme/creator/revenue-streams/pipeline-campaign.yaml)
records zero for September and the full receipt for October. These balances cover
only this campaign.

## Read the audience measure separately

The three cumulative video counters were sampled on October 1 at 03:14 UTC.

| Publication | Source video | Views |
| --- | --- | ---: |
| [July 8](../../creator-acme/creator/publications/warehouse-lag.yaml) | [Warehouse lag](../../creator-acme/creator/videos/warehouse-lag.yaml) | 34,128 |
| [August 12](../../creator-acme/creator/publications/refund-ledger.yaml) | [Refund ledger](../../creator-acme/creator/videos/refund-ledger.yaml) | 42,107 |
| [September 9](../../creator-acme/creator/publications/trial-cohorts.yaml) | [Trial cohorts](../../creator-acme/creator/videos/trial-cohorts.yaml) | 29,814 |

The [October 1 snapshot](../../creator-acme/metrics/snapshots/pipelineco-october.yaml)
adds the three [cumulative counts](../../creator-acme/metrics/definitions/video-views.yaml)
to **106,049 video views**. Each window starts at publication. The snapshot
draws on the same video records and counts repeat views. These counters
establish neither unique viewers nor ad impressions. Earlier zeroes in the flow
mean the snapshot had yet to arrive. Views never determine payment.

In `final-episode-held`, the first two episodes retain their recorded views
(76,235 combined). The third stays unpublished. The model assumes no partial
billing, so USD 18,500 remains unbilled and campaign cash stays at zero.

## Check the records

[The check](../../../scripts/check_creator.py) validates the company, follows
typed references, checks each video's identity and placement flag, and recomputes
both monthly histories. It reconciles the invoice and bank posting in whole USD.
The existing [signed example](../close/creator-events.json) maps the operating
account to `operating-usd` and reports 1,850,000 US cents. Its two test sources
cover campaign completion on September 30 and payment on October 12. They
provide no independent measurement of views or verification of ad playback.

The check also changes temporary copies to test rejection. It swaps two view
counters without changing their sum, substitutes another sponsor, repeats a
video and triples the invoice. The audience and settlement checks run
separately so an incorrect view count can leave the fixed payment intact. Use
`--examples-root PATH` to check a matching example export containing
`creator-acme/`. This is a fixed fixture test. It checks the complete campaign
stream, including month order, and expects the published YAML spelling for
the fields it changes. No provider access or signing keys are needed.
