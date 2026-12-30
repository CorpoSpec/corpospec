# Process replay

Check one case against a specific revision of an approved [process map](../../schemas/process-map.schema.json).
Each observation cites evidence and the role recorded for that step.
Use history version 1 for a single path, [version 2](#parallel-work-in-version-2) for independent work that must converge,
or [version 3](#communication-and-procedure-evidence-in-version-3) for communication records,
procedure calls, exclusive merges and [bounded rework](#bounded-rework-in-version-3).

```sh
cargo run --locked -p corpospec-cli -- process release.yaml events.json --format json --require-complete
cargo test --locked -p corpospec-cli --test process
```

## Single path in version 1

Save this batch inspection map as `release.yaml`.

```yaml
id: operations/processes/release
entity: entity/sample
name: Release inspection
description: Route an inspected batch to dispatch or rework.
status: approved
owner: people/team/owner
version: 1.0.0
lanes:
  - {id: line, label: Production, role: people/roles/operator}
  - {id: quality, label: Quality, role: people/roles/inspector}
nodes:
  - {id: start, label: Ready, kind: start_event, lane: line}
  - {id: inspect, label: Inspect batch, kind: manual_task, lane: line}
  - {id: route, label: Within tolerance, kind: exclusive_gateway, lane: quality}
  - {id: release, label: Dispatch, kind: end_event, lane: line}
  - {id: hold, label: Rework, kind: end_event, lane: quality}
flows:
  - {id: begin, from: start, to: inspect, is_message_flow: false}
  - {id: submit, from: inspect, to: route, is_message_flow: false}
  - {id: pass, from: route, to: release, is_message_flow: false, condition: "within tolerance"}
  - {id: fail, from: route, to: hold, is_message_flow: false}
control_basis: Batch inspection
last_modeled_on: "2026-03-01"
next_review_due: "2027-03-01"
```

Save the observations for one batch as `events.json`.

```json
{
  "version": 1,
  "process": "operations/processes/release",
  "revision": "1.0.0",
  "events": [
    {
      "node": "inspect",
      "role": "people/roles/operator",
      "evidence": "knowledge/artefacts/batch-1"
    },
    {
      "node": "route",
      "role": "people/roles/inspector",
      "flow": "pass",
      "evidence": "knowledge/artefacts/review-1"
    }
  ]
}
```

The example ends at `release`. Changing `pass` to `fail` ends at `hold`.
Both histories are complete. Add `--require-end release` to fail on a pending history or a batch routed to rework. Removing the second event leaves `route` pending with two choices, `fail` and `pass`.

## Version 1 contract

- Supply two regular files, each at most 1 MiB. The CLI rejects duplicate and unknown fields. It bounds YAML expansion.
- Use an `approved` map under `operations/processes/` with a local `entity/` reference. Match its PathRef and numeric `MAJOR.MINOR.PATCH` version exactly in the history.
- Give lanes, nodes and flows unique IDs within each group. IDs use ASCII letters, digits, dots, underscores or hyphens.
- Connect every node to one start through sequence flows. The start has no incoming flows and exactly one outgoing flow.
  Every path includes a recorded step and reaches an end. Ends have no outgoing flows.
- Record one observation per `manual_task`, `user_task`, `service_task`, `business_rule_task` and `exclusive_gateway`, in traversal order.
  Start and end are automatic. Other node kinds, cycles and message flows fail validation, even on unselected branches.
- Match the node's lane role exactly. Use a `people/roles/` or `people/team/` reference.
  Evidence and roles use local PathRefs with lowercase kebab segments separated by slashes.
- Each task has one outgoing flow. Omit `flow` on its observation.
  An exclusive gateway has at least two outgoing flows. Record the chosen outgoing flow ID.
  Conditions may describe gateway branches. The engine never evaluates their text.

## Version 1 results

JSON and YAML include `version`, `process`, `revision`, `status`, `trace`, `next` and `end`.
Each trace entry carries the node, role, evidence and traversed flow, including automatic task transitions.
A `pending` result includes the next node, role and sorted flow choices, with `end` set to null.
A `complete` result identifies the terminal node and sets `next` to null.

The default text output summarizes the same route.
Valid prefixes succeed unless `--require-complete` requests a nonzero exit after rendering a pending result.
Invalid histories fail without a partial trace. Rust applications can call [`corpospec_bridge::process::replay`](src/process.rs) with typed inputs.

Replay checks the order and shape of recorded claims. It cannot verify identities, open evidence, authorize work or dispatch tasks.
Keep source records and histories in a trusted, versioned store. Review evidence separately and inspect the terminal outcome before making a decision.

## Parallel work in version 2

The [shipment map](../../examples/flows/parallel-release.yaml) and [observations](../../examples/flows/parallel-release.json)
demonstrate a release that depends on both paperwork and inspection.
Replay them from the workspace root.

```sh
cargo run --locked -p corpospec-cli -- process examples/flows/parallel-release.yaml \
  examples/flows/parallel-release.json --format json --require-end released
cargo test --locked -p corpospec-cli --test process_parallel
```

Set the history's `version` to `2`. Keep `revision` equal to the map's own semantic version.
All version 1 rules apply, with the following additions.

- Limit each lane's role PathRef to 256 bytes. A pending report repeats that role for every enabled node.
- The `parallel_gateway` node kind has two forms. A fork has one incoming flow and at least two outgoing flows.
  A join has at least two incoming flows and one outgoing flow.
- A fork enables every branch. A join waits for one arrival from each sibling of exactly one fork.
  Nest forks inside branches and close the inner fork first. Every branch requires a recorded step.
- Exclusive choices inside a branch must converge before the join, for example at a shared review task.
  Branches cannot cross, skip a join or reach an end while a fork remains open.
  Replay checks the complete graph, including choices absent from the history.
- Parallel gateways transition automatically. Record only tasks and exclusive decisions.
  Events on independent branches may interleave. Each observation must name a currently enabled node and match its lane.
  Repeated events fail even if another branch is still active.
- `next` is an array of enabled observations in ascending node ID order. Each entry contains `node`, `role` and `flows`.
  Only exclusive gateways offer flow choices. A complete case has an empty array and a terminal `end`.
  The trace keeps the recorded order. A valid partial history never counts as completion.

| Recorded observations in the example | Enabled next |
| --- | --- |
| None | `papers`, `seal`, `weigh` |
| `weigh` | `papers`, `seal` |
| `weigh`, `papers` | `seal` |
| `weigh`, `papers`, `seal` | `record` |
| All four tasks | `route` with `dispatch` and `rework` choices |

Place a recorded decision after the join when the final evidence must identify one specific review.
A join alone identifies no reviewer. Either sibling may arrive last.
Rust callers use [`replay_v2`](src/process/parallel.rs) for version 2. The original `replay` entry point accepts version 1 only.

## Communication and procedure evidence in version 3

Use version 3 to record a `send_task`, `receive_task` or `call_activity`.
Each requires one observation with a distinct evidence reference and the lane role.
As with other tasks, declare one outgoing sequence flow and omit `flow` on the event.
A call must name a local `procedure_ref` under `operations/sops/`, even on a branch
that was never taken. The engine checks its syntax only. Replay never sends or receives
a message, loads a procedure, runs code or verifies the procedure's internal steps.

An exclusive gateway may merge two or more incoming alternatives into one outgoing
flow. Record the chosen outgoing `flow` explicitly, including at a merge. For
example, after either exposure decision in the [incident response drill](../../examples/acme/operations/processes/incident-response-drill.yaml),
record a `merge` observation from `people/roles/ciso` with `flow-10` and its own
evidence. The parallel join still waits for the separate notification task.
Message flows, script tasks and unbounded cycles remain unsupported.

## Bounded rework in version 3

A reviewer can request a correction, then check the revised work before releasing it.
The [shipment map](../../examples/flows/rework-release.yaml) allows one new measurement
and up to two repacking requests. The [history](../../examples/flows/rework-release.json)
records both kinds of correction.

```sh
cargo run --locked -p corpospec-cli -- process examples/flows/rework-release.yaml \
  examples/flows/rework-release.json --format json --require-end released
cargo test --locked -p corpospec-cli --test process_rework
```

Set the history's `version` to `3`. Reuse the version 2 observation format.
The approved map names a local person under `people/team/` as its `owner`.
Declare each return as a sequence flow from an exclusive gateway.

```yaml
- id: repack
  from: review
  to: pack
  condition: "corpospec.rework/v1:2"
  is_message_flow: false
```

- Version 3 reserves conditions beginning with `corpospec.rework`. Use exactly
  `corpospec.rework/v1:N` with a decimal limit from 1 through 16 and no leading zeros.
  The marker declares a bound. Every other condition remains descriptive.
  Record an explicit decision at the gateway even when only one choice remains.
- Remove all marked returns to obtain an acyclic graph with the version 2 parallel
  structure and the version 3 node kinds above. A gateway with a return may have
  just one forward exit. Allow at most one return per gateway
  and 32 per map. Versions 1 and 2 continue to reject cycles.
- Return to a task on every forward route from the start to the gateway.
  Both endpoints must be in the same parallel branch or both outside parallel work.
  Returning within a branch preserves sibling progress. Returning from after a join
  to before its fork repeats the entire region, including nested work and every join.
- Count traversals of each return across the whole case. The initial task does not consume a return.
  Starting another round of parallel work does not replenish these limits.
  Record a distinct local evidence PathRef of at most 256 bytes for **every** observation.
  Replay compares references only. It cannot verify the underlying evidence.
- Limit lane, node and flow IDs to 128 bytes each. A map can contain up to 2,048
  nodes and 8,192 flows. Supply at most 8,192 observations within the CLI file limits.

The result adds a `rework` array sorted by flow ID to the version 2 report.
Every return appears with its `flow`, `limit` and `used` count, including unused returns.
Exhausted returns disappear from `next` and selecting one fails replay.
Rust applications call [`replay_v3`](src/process/rework.rs).

| Observations recorded | What remains |
| --- | --- |
| 4 | Repeat `weigh`. The first manifest remains on file. |
| 5 | Record `inspect`. Only `verified` remains available. |
| 7 | Repeat `pack`. The reviewer requested new packaging. |
| 10 | Record `papers`. The first manifest cannot satisfy the new join. |
| 12 | The shipment reached `released`. Each return was used once. |

A dispatch grant must match the final observation's evidence.
Here that is `knowledge/artefacts/review-42-final`. The earlier repacking decision
cannot authorize delivery. The alternate end `held` completes the case without release.
