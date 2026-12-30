# Test a marketplace handover

In this fictional exercise, Joa Tarn acquires a controlling interest in Relay
on 5 June 2026. The company remains active while it plans to retire its
one-day rental pilot. Existing hires, appeals and payments still need owners.

The [five additional records](../../examples/flows/lifecycle/transition) link
the ownership change to a resolution and the retention schedule to the working
copies of depot exports. The product checklist covers notice, returns, appeals,
settlement and access removal.

From the workspace root, use the [unified CLI](LIFECYCLE.md) on a temporary
copy. The original Relay records and [marketplace plan](../../examples/flows/lifecycle/marketplace.json)
stay unchanged.

```sh
work="$(mktemp -d)"
plan=examples/flows/lifecycle/marketplace.json
cp -R examples/relay "$work/.corpospec"
cp -R examples/flows/lifecycle/transition/. "$work/.corpospec/"
corpospec validate "$work"
corpospec lifecycle "$work" --plan "$plan" --as-of 2026-06-05 --require transfer
```

All seven validation layers pass and all ten stages show `observed`. The
plan checks that the records contain the specified evidence. It cannot verify
a real transfer, grant approval or establish that anyone completed the checklist.

Keep the review date fixed and withhold the retention schedule from the copy.

```sh
cp -R "$work/.corpospec" "$work/baseline"
mv "$work/.corpospec/legal/retention/pilot-exports.yaml" "$work/withheld.yaml"
corpospec lifecycle "$work" --plan "$plan" --as-of 2026-06-05 \
  --baseline "$work/baseline" --require transfer --format json
```

The last command exits 1. The report lists `retire` as missing and `transfer`
as blocked, even though the ownership record still matches. Run
`cargo test --locked -p corpospec-cli --test transition` to repeat the
exercise and test removal of the product plan or the ownership record separately.
