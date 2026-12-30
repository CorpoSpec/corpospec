# corpospec-bridge

Translation layer between [CorpoSpec](https://corpospec.com) data
types (`corpospec-types`) and the ontology computation crate
(`corpospec-ontology`).

This crate is the glue: it extracts a baseline from a loaded
`.corpospec/` tree, packages it into the input shapes the ontology
expects, runs the chosen analytic, and surfaces typed results to
downstream consumers (TUI, CLI, report).

It exists so that the data types can stay schema-shaped and the
ontology can stay pure — neither needs to know how to read the
filesystem or compose with the other.

## License

Apache-2.0. See [LICENSE](../../LICENSE) at the workspace root.
