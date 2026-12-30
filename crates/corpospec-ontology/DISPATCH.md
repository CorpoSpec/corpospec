# Approved actions v1

A shipment can pass inspection before a customer pays. A payment alone cannot authorise release.
The [pick ticket](../../examples/flows/pick-ticket.json) requires both checks and a separate operator approval.
The ticket asks a warehouse to create one work item. A receipt proves the adapter reported that operation complete.
Physical shipment needs its own evidence.

## Exercise the complete path

From the workspace root on Unix, run the conformance test with a temporary operator directory and test receiver.

```sh
cargo test --locked -p corpospec-cli --test dispatch
cargo run --locked -p corpospec-cli -- dispatch --schema
```

The example binds the store's USD 8 receipt on day two to the reviewed order.
It verifies the [whole owner ledger](RECONCILE.md), including two separate payments on day three.
Changing an inflow and an outflow by equal amounts leaves net cash unchanged and blocks release.
The [parallel process](../corpospec-bridge/PROCESS.md) must end at `released` with the expected final evidence.
A mismatched acknowledgement leaves the outcome unknown. A lookup can resolve it.

## Trust boundary

The operator selects a stable, private control directory outside the company checkout.
Use a separate operating system account and control directory per tenant.
Only trusted operators and the reviewed adapter may access them.
Keep the parent path stable and protect backups and journal storage.
Do not accept directory arguments, socket paths, commands or grants from an untrusted program.
The CLI checks filesystem modes, ownership consistency, file types and exact data.
The host must authenticate people, verify source evidence, restrict write access and obtain approval.
A role in a history or a name in a grant cannot authenticate its author.

An authorised operator installs the following snapshot. Keep the underlying record revisions with it.

```text
control/
  grants/pick-42/
    grant.json
    map.yaml
    history.json
    group.json
    ledger.json
  journal/
  adapters/
    warehouse.sock
```

All directories must have one owner and no group or other permissions. Use mode 0700.
Use regular, single-link files with the same owner and no group or other write access.
The adapter owns a Unix stream socket under the protected adapter directory.
Use a local filesystem with exclusive file creation and durable file and directory sync.
The operator must prevent concurrent changes to the approval snapshot and its parent directories.

- The grant contains the entire approved `action`, a person PathRef `approved_by`, and Unix seconds `valid_from` (inclusive) and `expires_at` (exclusive).
  Review the action independently. Never generate the grant automatically from the request.
- The proposed action must equal the approved action in every field. Its version is `corpospec.action/v1`.
  Use a unique action ID for each business intent. IDs and adapter names use lowercase ASCII letters, digits and internal hyphens.
  Declare the entity, operation, resource PathRef, positive integer quantity and unit.
- The map and history must pass replay for the exact process, revision, entity, end node and final evidence.
  Place an explicit decision after a join when the final evidence must be unique.
- When the action includes `settlement`, install a [group program](GROUP.md) and its observed ledger.
  The selected owner, group, scenario, account, stock, unit, expected line, period and signed amount must agree.
  All postings must reconcile. Omit these two files for actions without settlement.
  This check establishes a condition at a snapshot. Enforce any exclusive allocation of funds or stock at the receiver.

The example inputs are `parallel-release.yaml`, `parallel-release.json`, `group-distribution.json` and
`group-store-ledger.json` under [examples/flows](../../examples/flows/).
No executable approval ships with the examples.

## Operation

```sh
corpospec dispatch request.json --control "$CONTROL" --format json
```

The default command verifies the action without opening a socket or creating a journal entry.
Add `--execute` only for an explicitly approved operation. A keyed intent in the journal precedes any apply request.
A successful reply produces a receipt in the same journal. Subsequent requests for that action return the receipt.
Another action with that ID fails. Never delete or reuse the intent to force a retry.

After an interrupted delivery or unconfirmed response, inspect the journal and use `--recover` with the same action.
It can send only a lookup. A renewed grant can permit lookup of the exact old action after expiry.
If the adapter has no record, investigate the original intent and external state before approving any replacement.
Partial, corrupt or missing journal records require operator review.
The protocol does not guarantee exactly-once execution across independent systems.

## Receiver contract

Use `dispatch --schema` for the four JSON object contracts. The SDK types live in [dispatch.rs](src/dispatch.rs).
One connection carries one request followed by a write shutdown, then one response followed by EOF.
Use UTF-8 JSON with unique keys, at most 16 KiB per direction. The CLI uses a five-second transport deadline.
Discard empty connections. A competing client can lose its journal claim before sending.

1. Accept `method` equal to `apply` or `lookup` and the complete `grant`.
   Restrict the socket to the trusted operator. Verify the grant independently against the configured authority and the action's exact scope.
2. Enforce an operation allowlist. Reject unknown entities, units, resources and expired grants.
   On apply, deduplicate by entity and ID and reject different content under the same key.
   Persist the business result and its identity atomically before responding.
3. On lookup, read the existing result without initiating any mutation.
   Return a receipt only for a completed action. Echo the complete `action`, `status` equal to `applied`, and a stable identifier `reference`.
   Close without a receipt on rejection, ambiguity or missing results. Never echo secrets in errors.
4. Keep receipts and evidence private. Record adapter-side timestamps and the accountable operator with each business event.
   Reconcile the outcome with a later observation before inferring downstream effects.
