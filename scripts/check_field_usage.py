#!/usr/bin/env python3
"""Compare report fields with an independent walk of the public companies.

Run after building the CLI, with Typst on PATH. Use --sites for the object
alternatives, --check to compare with the reviewed examples. A change in
usage calls for a review of the scenario, never a quota for optional data.

Required means the key is guaranteed on every record. Conditional means
required only inside a particular parent, list item or variant. Optional
means never required by the schema. Presence alone does not count as use.
"""

import argparse
from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import subprocess

from check_companies import COMPANIES, ROOT, require


REVIEWED = dict(
    schemas=198, records=991, paths=4822, paths_required=1805, paths_conditional=1008,
    paths_optional=2009, unused=1154, unused_required=2, unused_required_explicit_empty=2,
    unused_conditional=229, unused_conditional_no_active_owner=229,
    unused_optional=923, unused_typed_custom_paths=284,
    unused_explicit_empty=42, unused_no_active_owner=571, unused_omitted_in_active_owner=541,
    enum_sites=565, literals=3650, unused_literals=2700,
    object_sites=15, object_arms=87, unused_object_arms=61,
)
# Each location counts once. Repeating MarketUnit at three locations does
# not imply three different kinds of evidence. Discriminators also count
# as literals, so these two inventories must never be added together.
# Pin the selected alternatives and total choices. Counts alone miss a swap.
REVIEWED_SITES = {
    "brand-asset-catalog.assets.kind": ("font logo wordmark", 9),
    "integration.input_port.protocols": ("git postgres rest webrtc websocket", 13),
    "integration.secret_bindings.source": ("environment vault-ref", 4),
    "integration.typed_config": ("appstoreconnect", 6),
    "integration.typed_config.auth_model": ("", 6),
    "job-requisition.posted_locations": ("remote", 2),
    "market-sizing.sam.value.unit": ("currency", 7),
    "market-sizing.som.value.unit": ("currency", 7),
    "market-sizing.tam.value.unit": ("currency", 7),
    "metric-snapshot": ("MetricMonth MetricSample", 2),
    "monetization.referral_program.tiers.reward": ("badge discount trial-extension", 9),
    "privacy-classification.age_gate.verification": ("", 5),
    "product-feature-flags.flags.backend": ("env-var other", 5),
    "sponsorship.sponsor": ("external", 2),
    "stakeholder": ("organization organization_name person", 3),
}
READ = r'''json(bytes(sys.inputs.paths)).map(p => {
    if p.ends-with(".md") {
        yaml(bytes(read(p).trim().split(regex("(?m)^---[ \t]*\r?$")).at(1)))
    } else { yaml(p) }
})'''


def run(cmd, cwd):
    return json.loads(subprocess.run(cmd, cwd=cwd, timeout=90, capture_output=True, check=True).stdout)


def examples(base, rules):
    """Use published path precedence. Only decisions have Markdown records."""
    docs = defaultdict(list)
    ordered = sorted(rules, key=lambda rule: -len(rule["path"]))
    for company in COMPANIES:
        root = base / company
        require(root.resolve(strict=True) == root, "Expected local company directories")
        sources = []
        for f in sorted(root.rglob("*")):
            require(not f.is_symlink(), "Use a public checkout without symlinks")
            if not f.is_file() or f.suffix not in (".yaml", ".md"):
                continue
            path = f.relative_to(root).as_posix()
            stem = path.removesuffix(f.suffix)
            for rule in ordered:
                prefix = rule["path"]
                matches = stem == prefix if rule["kind"] == "singleton" else stem.startswith(prefix)
                if matches:
                    if (f.suffix == ".md") == (rule["slug"] == "bdr"):
                        sources.append((path, rule["slug"]))
                    break
        for start in range(0, len(sources), 80):
            block = sources[start:start + 80]
            files = json.dumps([path for path, _ in block])
            data = run(["typst", "eval", "--root", ".", "--format", "json",
                        "--input", "paths=" + files, READ], root)
            for (_, slug), doc in zip(block, data, strict=True):
                docs[slug].append(doc)
    return docs


def populated(v):
    if isinstance(v, str):
        return bool(v.strip())
    if isinstance(v, (list, dict)):
        return any(map(populated, v.values() if isinstance(v, dict) else v))
    return v is not None  # Zero and false both carry information.


def lookup(value, parts):
    if not parts:
        yield value
    elif isinstance(value, list):
        for row in value:
            yield from lookup(row, parts)
    elif isinstance(value, dict) and parts[0] in value:
        yield from lookup(value[parts[0]], parts[1:])


def join(path, field):
    return f"{path}.{field}" if path else field


class Walk:
    """The CLI validates the input. Here we only need the active object arm."""

    def __init__(self, schema, documents):
        self.schema = schema
        self.leaves = set()
        self.required_somewhere = set()
        self.owners = set()
        self.keys = set()
        self.literals = set()
        self.observed = set()
        self.sites = {}
        self.required_always = self.visit(schema, "", documents)

    def ref(self, n):
        require(n["$ref"].startswith("#/$defs/"), "Review nonlocal reference")
        return self.schema["$defs"][n["$ref"].split("/")[-1]]

    def object_arm(self, n):
        return (n.get("type") == "object" or "properties" in n or "required" in n
                or ("$ref" in n and self.object_arm(self.ref(n))))

    def matches(self, n, value):
        # PostedLocation adds a discriminator alongside a reference.
        if not isinstance(value, dict) or ("$ref" in n and not self.matches(self.ref(n), value)):
            return False
        return (all(k in value for k in n.get("required", ()))
                and all(value[k] == prop["const"] for k, prop in n.get("properties", {}).items()
                        if "const" in prop and k in value))

    def alternatives(self, arms, path, values):
        # Nullable wrappers contribute a canonical path for the container
        # itself. A null value cannot witness any of its children.
        choices = [arm for arm in arms if arm.get("type") != "null"]
        if len(choices) != len(arms):
            self.visit({"type": "null"}, path, [])
            self.alternatives(choices, path, [v for v in values if v is not None])
            return set()
        if len(arms) == 1:
            return self.visit(arms[0], path, values)
        if not any(self.object_arm(arm) for arm in arms):
            for arm in arms:
                self.visit(arm, path, values)
            return set()
        require(all(self.object_arm(a) for a in arms), f"Review mixed object choice at {path}")
        buckets = [[] for _ in arms]
        for value in values:
            hits = [i for i, arm in enumerate(arms) if self.matches(arm, value)]
            require(len(hits) == 1, f"Ambiguous or unmatched object choice at {path or 'root'}")
            buckets[hits[0]].append(value)
        labels, required = {}, []
        for arm, selected in zip(arms, buckets, strict=True):
            tag = ".".join(str(p["const"]) for p in arm.get("properties", {}).values() if "const" in p)
            label = tag or arm.get("$ref", "").split("/")[-1] or "+".join(arm.get("required", []))
            require(label and label not in labels and label.split() == [label],
                    f"Review object labels at {path}")
            labels[label] = bool(selected)
            required.append(self.visit(arm, path, selected))
        require(path not in self.sites, f"Overlapping unions at {path}")
        self.sites[path] = labels
        return set.intersection(*required)

    def visit(self, n, path, values):
        """Return keys guaranteed across every applicable instance, including unions."""
        unsupported = {"if", "then", "else", "prefixItems", "allOf", "dependentRequired",
                       "dependentSchemas", "contains", "patternProperties"}
        require(not unsupported.intersection(n), f"Review new structural keyword at {path}")
        required = {join(path, k) for k in n.get("required", [])}
        self.required_somewhere.update(required)
        if "$ref" in n:
            required.update(self.visit(self.ref(n), path, values))
        for kind in ("oneOf", "anyOf"):
            if kind in n:
                required.update(self.alternatives(n[kind], path, values))
        objects = [v for v in values if isinstance(v, dict)]
        for field, child in n.get("properties", {}).items():
            p = join(path, field)
            selected = [v[field] for v in objects if field in v]
            if objects:
                self.owners.add(p)
            if selected:
                self.keys.add(p)
            children = self.visit(child, p, selected)
            if field in n.get("required", ()):
                required.update(children)
        if "items" in n:
            items = [i for v in values if isinstance(v, list) for i in v]
            children = self.visit(n["items"], path, items)
            if n.get("minItems", 0) > 0:
                required.update(children)
        if isinstance(n.get("additionalProperties"), dict):
            extra = [v for o in objects for k, v in o.items() if k not in n.get("properties", {})]
            self.visit(n["additionalProperties"], path + ".*", extra)
        nested = {"$ref", "properties", "items", "oneOf", "anyOf"}.intersection(n)
        if path and ".*" not in path and not nested:
            self.leaves.add(path)
        for literal in n.get("enum", []) + ([n["const"]] if "const" in n else []):
            self.literals.add((path, literal))
            if any(type(x) is type(literal) and x == literal for x in values):
                self.observed.add((path, literal))
        # A required nullable container must exist, but can have no children.
        types = n.get("type", [])
        return set() if isinstance(types, list) and "null" in types else required

    def counts(self, slug, meta, documents):
        fields = meta["fields"]
        require(self.leaves - {"custom"} == fields.keys(), f"Schema paths differ for {slug}")
        require(len(documents) == meta["records"], f"Record count differs for {slug}")
        c = Counter(schemas=1, records=len(documents), paths=len(fields))
        for path, number in fields.items():
            # Count once per document, even for multiple rows of a list.
            parts = path.split(".")
            found = sum(any(map(populated, lookup(doc, parts))) for doc in documents)
            require(found == number, f"Independent count differs for {slug}.{path}")
            role = ("required" if path in self.required_always else
                    "conditional" if path in self.required_somewhere else "optional")
            c[f"paths_{role}"] += 1
            if number:
                continue
            reason = ("explicit_empty" if path in self.keys else
                      "omitted_in_active_owner" if path in self.owners else "no_active_owner")
            c["unused"] += 1
            c[f"unused_{role}"] += 1
            c[f"unused_{reason}"] += 1
            c[f"unused_{role}_{reason}"] += 1
            if path.startswith("custom."):
                c["unused_typed_custom_paths"] += 1
        c["enum_sites"] = len({p for p, _ in self.literals})
        c["literals"] = len(self.literals)
        c["unused_literals"] = len(self.literals - self.observed)
        c["object_sites"] = len(self.sites)
        for labels in self.sites.values():
            c["object_arms"] += len(labels)
            c["unused_object_arms"] += len(labels) - sum(labels.values())
        return c


def review(totals, sites):
    counts = {p: (" ".join(sorted(k for k, seen in labels.items() if seen)), len(labels))
              for p, labels in sites.items()}
    changes = [f"{k}: {expected} -> {totals[k]}" for k, expected in REVIEWED.items()
               if totals[k] != expected]
    for path in sorted(counts.keys() | REVIEWED_SITES.keys()):
        if counts.get(path) != REVIEWED_SITES.get(path):
            changes.append(f"{path}: {REVIEWED_SITES.get(path)} -> {counts.get(path)}")
    require(not changes, "Public usage changed. Inspect --sites, report fields and the examples. "
            "Update PILLARS.md and the reviewed counts only after checking the scenario. "
            "Do not fill optional fields to meet a target.\n" + "\n".join(changes))


def audit(binary, base, check, show_sites):
    registry = json.loads((ROOT / "schema-paths.json").read_bytes())
    cli = [binary, "report", "fields", base.parent, "--format", "json"]
    for i, company in enumerate(COMPANIES):
        cli.extend(["--also" if i else "--corpospec-dir", f"{base.name}/{company}"])
    report = run(cli, ROOT)
    require(report["invalid"] == 0, "Review invalid records before interpreting coverage")
    docs = examples(base, registry["rules"])
    require(set(docs) == report["roots"].keys(), "Schema set mismatch")
    pillars, sites, totals = defaultdict(Counter), {}, Counter()
    for slug, meta in report["roots"].items():
        schema = json.loads((ROOT / "schemas" / f"{slug}.schema.json").read_bytes())
        walk = Walk(schema, docs[slug])
        counts = walk.counts(slug, meta, docs[slug])
        totals.update(counts)
        pillars[meta["pillar"]].update(counts)
        sites.update({join(slug, p) if p else slug: values for p, values in walk.sites.items()})
    require(report["usage"]["fields_used"] == totals["paths"] - totals["unused"]
            and report["usage"]["fields"] == totals["paths"]
            and report["records"] == totals["records"], "Usage mismatch")
    if check:
        review(totals, sites)
    if show_sites:
        return sites
    return dict(companies=report["directories"], unmapped=report["unmapped"], totals=totals,
                manifest=pillars.pop("root"), pillars=pillars)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    parser.add_argument("--bin-dir", type=Path, default=target / "debug")
    parser.add_argument("--examples-root", type=Path, default=ROOT / "examples")
    parser.add_argument("--check", action="store_true", help="Fail on changed totals or object choices")
    parser.add_argument("--sites", action="store_true", help="Show which object variants occur")
    args = parser.parse_args()
    try:
        data = audit(args.bin_dir.resolve() / "corpospec", args.examples_root.resolve(),
                     args.check, args.sites)
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f"Field usage review failed. {error}\n")
    print(json.dumps(data, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
