# corpospec-cli

Unified `corpospec` CLI for the [CorpoSpec](https://corpospec.com)
Company as Code standard.

## Check typed YAML documents

```sh
corpospec validate . --corpospec-dir examples/forge --roundtrip --min-typed 75
```

`--roundtrip` reads each `.yaml` document, serializes it in memory, then
reads it again and compares the values. Each registered path uses its Rust model.
The normal validation layers still run after this check. The check rejects
symbolic links inside the data directory.

Each unregistered path must appear in `--unclaimed-file <path>`. Supply a
text file with one slash-separated path per line, relative to the data
directory. Blank lines and lines starting with `#` are ignored. Extra,
duplicate and missing entries fail the check. Without this file the expected
list is empty. Extensions must survive a generic YAML round-trip and do
not count toward the optional `--min-typed` threshold.

## Check direct links across pillars

```sh
corpospec report pillars . --corpospec-dir examples/forge \
  --require-link customer-return=trade-order --html supply.html
```

Use a new private filename. Each requested pair implies `--check` and
requires all selected records to name a target directly. Use
`--require-link 'trade-order[side=sell].party=customer'` with
`examples/roastery` to check only sales. This requires at least one sale.
See [how selection works](../../PILLARS.md#require-a-link-for-one-kind-of-record).
The graph compares
the whole checkout with views that exclude entities, people and roles.
See [how to read the counts](../../PILLARS.md#which-connections-survive-a-change-in-scope).

## Subcommands

```
corpospec validate <root>                    # full 7-layer validation
corpospec report generate <root> [-o out.pdf]
corpospec report coverage <root>
corpospec report population [root] --plan <plan.json> [--check] [--require-schema <type>] [--require-all] [--require-mapped] [--html <new.html>]
corpospec report register [root] [--schema <type> | --pillar <name>] [--include-unused] [--fields] [--check] [--html <new.html>]
corpospec report pillars [root] [--corpospec-dir <dir>] [--check] [--html <new.html>]
corpospec report links [root] [--from <record>] [--to <record>] [--check] [--require-connected] [--html <new.html>]
corpospec report trial-balance [root] [--entity <id>] [--as-of <date>] [--check] [--html <new.html>]
corpospec report sessions [root] --as-of <date> [--entity <id>] [--check] [--html <new-file>]
corpospec report stock [root] --as-of <date> [--counts <sheet.json>] [--check] [--html <new.html>]
corpospec report workforce [root] --as-of <date> [--entity <id>] [--check] [--html <new-file>]
corpospec report meetings [root] --as-of <date> [--entity <id>] [--check]
corpospec report measures [root] --plan <plan.json> [--check] [--html <new.html>]
corpospec report measures --schema
corpospec report confirmations [root] (--record <id>... | --plan <plan.json> | --subscriptions) --policy <trust.json> --as-of <date> [--evidence <bundle.json>] [--check] [--inventory <new.json> | --html <new.html>]
corpospec report subscriptions [root] --from <date> --as-of <date> [--known-on <date>] [--entity <id>] [--check] [--html <new.html>]
corpospec report fields [root] [--schema <slug> | --sources]
corpospec report fields [root] --corpospec-dir <dir> [--also <dir> ...] [--html <new.html>]
corpospec lifecycle [root] [--plan <plan.json>] [--as-of <date>] [--require <id>] [--html <new.html>]
corpospec lifecycle --schema
corpospec finance <plan.json> | --schema
corpospec expand <plan.json> | --schema
corpospec consolidate <book.json> | --schema
corpospec ownership <plan.json> [--html <new.html>] [--events <new.json>] | --schema
corpospec adjust <plan.json> [--html <new.html>] [--events <new.json>] | --schema
corpospec monitor <events.json> --policy <trust.json> --state <checkpoint> [--initialize] (--update <bundle.json|-> | --tick) [--as-of <date>]
corpospec monitor --schema {frame,update}
corpospec verify-events <events.json> --policy <trust.json> --evidence <bundle.json> --as-of <date>
corpospec verify-events --schema {policy,expected,statement,evidence}
corpospec close --financing <plan.json> --expansion <scenario.json> --consolidation <book.json> --policy <trust.json> --evidence <bundle.json> --as-of <date> [--html <new.html>]
corpospec flow run <program.json|-> [--corpospec-dir <dir>]
corpospec flow compare <program.json|-> [--corpospec-dir <dir>]
corpospec flow schema
corpospec group run <group.json|->
corpospec group compile <group.json|->
corpospec group reconcile <group.json|-> <ledger.json|->
corpospec group schema
corpospec reconcile <flow.json|-> <ledger.json|-> [--corpospec-dir <dir>]
corpospec reconcile --schema
corpospec process <map.yaml> <events.json> [--require-complete] [--require-end <id>]
corpospec dispatch <action.json> --control <operator-dir> [--execute | --recover]
corpospec dispatch --schema
corpospec simulate [root] [--horizon <months>] [--events-file <events.yaml>]
corpospec runway [root] [--cash-basis {total,operating}] [--extra-burn <amount>]
corpospec dilution [root] --investment <amount> --pre-money <amount> [--option-pool <percent>]
corpospec compliance [root] --framework {soc2,gdpr}  # file presence only
corpospec consistency [root] [--as-of <date> [--metric-freshness]] [--deny-errors]
corpospec divergence [root]                  # exact forecast and actual periods
corpospec schema generate <root>             # regenerate `schemas/`
corpospec schema show <slug>                 # inspect one record type
corpospec schema list                        # list registered slugs
corpospec schema paths --format json         # export ordered file path rules
corpospec init <path> --company-id <id>
corpospec tree <root>                        # list files by pillar
corpospec tui <root>                         # launch interactive TUI
corpospec tui <root> --measure-plan <path>   # inspect comparisons and follow source fields
```

Global flag `--format {text,json,yaml}` returns machine-readable
output where the subcommand supports it.

New repositories store the entity at `entity/company.yaml` with ID
`entity/company`. If an older initializer wrote `entity/<slug>.yaml`,
inspect `report fields --sources` first. Migrate the record and references
together after checking for an existing singleton. Run `validate` afterwards.

See [lifecycle reviews](../corpospec-report/LIFECYCLE.md) for the field explorer,
evidence checks, baseline comparison and exit codes.
See [meeting follow-up](../corpospec-report/MEETINGS.md) for open work,
minutes approval and vote comparisons without names or motion text.
See [group close](../corpospec-ontology/CONSOLIDATION.md) and [signed observations](../corpospec-ontology/EVIDENCE.md) for executable cash controls.
See [ownership](../corpospec-ontology/OWNERSHIP.md), [adjustments](../corpospec-ontology/ADJUSTMENTS.md)
and [continuous reconciliation](../corpospec-ontology/MONITOR.md) for attribution, schedules and feed recovery.
See [analytics](ANALYTICS.md) for worked examples, financial assumptions and how to interpret missing evidence.
See [value flows](../corpospec-ontology/FLOW.md) for executable programs, data bindings and comparisons.
See [process replay](../corpospec-bridge/PROCESS.md) for role checks, decision branches and pending work.
See [groups](../corpospec-ontology/GROUP.md), [reconciliation](../corpospec-ontology/RECONCILE.md) and [dispatch](../corpospec-ontology/DISPATCH.md) for cross-entity operation, ledger checks and the adapter contract.

## Examples

From the workspace root, run `corpospec validate . --corpospec-dir examples/acme`
or `corpospec tree . --corpospec-dir examples/creator-acme`.

The CLI integration tests use `examples/acme` by default. To run them
against another dataset, set `CORPOSPEC_DIR` to the absolute path of
the directory containing `manifest.yaml`.

## License

Apache-2.0. See [LICENSE](../../LICENSE) at the workspace root.
