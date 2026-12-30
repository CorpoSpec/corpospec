# corpospec-cli

Unified `corpospec` CLI for the [CorpoSpec](https://corpospec.com)
Company as Code standard.

## Subcommands

```
corpospec validate <root>                    # full 7-layer validation
corpospec report generate <root> [-o out.pdf]
corpospec report coverage <root>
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
corpospec simulate <root>                    # financial simulation
corpospec runway <root>                      # cash-runway projection
corpospec dilution <root> --investment <eur> --pre-money <eur>
corpospec compliance <root> --framework {soc2,gdpr}
corpospec consistency <root>
corpospec divergence <root>
corpospec schema generate <root>             # regenerate `schemas/`
corpospec schema list                        # list registered slugs
corpospec schema paths --format json         # export ordered file path rules
corpospec init <path> --company-id <id>
corpospec tree <root>                        # list files by pillar
corpospec tui <root>                         # launch interactive TUI
```

Global flag `--format {text,json,yaml}` returns machine-readable
output where the subcommand supports it.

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
