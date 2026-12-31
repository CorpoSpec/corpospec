"""Identify the reviewed public example set without inferring it from a missing record."""

from pathlib import Path
import re

from release import version

ROOT = Path(__file__).resolve().parents[1]
COMPANIES = ("acme", "creator-acme", "fieldwork", "forge", "relay", "roastery", "studio", "swim")
CURRENT = version(ROOT).removeprefix("v")
PREVIOUS = "0.20.0"


def header(slug, release):
    return f"# yaml-language-server: $schema=https://corpospec.com/schemas/v{release}/{slug}.schema.json\n"


def manifest_version(company):
    # These are generated fixtures with canonical metadata. The validator
    # remains responsible for parsing and checking the complete document.
    body = (company / "manifest.yaml").read_text(encoding="utf-8")
    fields = re.findall(r'^(?:corpospec_version|schema_version):.*$', body, re.MULTILINE)
    # The website may still serve the original v0.21 examples during a patch rollout.
    for release in (CURRENT, "0.21.0", PREVIOUS):
        expected = [f'{key}: "{release}"' for key in ("corpospec_version", "schema_version")]
        if fields == expected and body.startswith(header("manifest", release)):
            return release
    raise ValueError(f"Check the example release metadata in {company.name}/manifest.yaml")


def is_v020(examples):
    versions = {manifest_version(examples / name) for name in COMPANIES}
    if len(versions) != 1:
        raise ValueError("Use all eight example companies from the same release")
    return versions == {PREVIOUS}
