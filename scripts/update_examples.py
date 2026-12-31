"""Refresh release metadata in the public examples after generating schemas."""

import argparse
import json
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
HEADER = re.compile(
    r"^# yaml-language-server: \$schema=https://corpospec\.com/schemas/v[\d.]+/([a-z0-9-]+)\.schema\.json$",
    re.MULTILINE,
)


def refresh(check=False):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    urls = {
        file.name.removesuffix(".schema.json"): json.loads(file.read_text())["$id"]
        for file in (ROOT / "schemas").glob("*.schema.json")
    }

    def replace(match):
        slug = match[1]
        url = urls.get(slug)
        if url != f"https://corpospec.com/schemas/v{version}/{slug}.schema.json":
            raise ValueError(f"Generate schemas and review {slug} before updating the examples")
        return f"# yaml-language-server: $schema={url}"

    changes = {}
    examples = ROOT / "examples"
    # Scenario overlays extend company records without their own manifest.
    roots = {m.parent for m in examples.glob("*/manifest.yaml")} | {examples / "flows"}
    for root in sorted(roots):
        if root.is_symlink():
            raise ValueError(f"Unexpected symlink in examples: {root}")
        for path in root.rglob("*"):
            if path.suffix != ".yaml" and not path.relative_to(root).match("governance/decisions/*.md"):
                continue
            if path.is_symlink():
                raise ValueError(f"Unexpected symlink in examples: {path}")
            original = path.read_text()
            updated = HEADER.sub(replace, original, count=1)
            if path == root / "manifest.yaml":
                updated, count = re.subn(
                    r"^(corpospec_version|schema_version): .+$",
                    rf'\1: "{version}"',
                    updated,
                    flags=re.MULTILINE,
                )
                if count != 2:
                    raise ValueError(f"Missing example versions in {manifest}")
            if updated != original:
                changes[path] = updated

    if check:
        if changes:
            raise SystemExit(
                f"{len(changes)} files have outdated example metadata for v{version}. "
                "Run python3 scripts/update_examples.py and review the diff."
            )
        print(f"Example metadata matches v{version}.")
        return
    for path, text in changes.items():
        path.write_text(text)
    print(f"Updated {len(changes)} files for v{version}. Run scripts/check.sh to validate the records.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Fail on stale versions without writing files")
    refresh(parser.parse_args().check)
