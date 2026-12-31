"""Prepare the next version, verify the workspace or build its schema archive."""
import argparse
import gzip
import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path


STABLE = re.compile(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}")


def version(root):
    value = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not STABLE.fullmatch(value):
        raise ValueError("Expected a stable workspace version")
    return "v" + value


def collect(root, tag):
    if tag != version(root):
        raise ValueError("Tag and workspace version differ")
    directory = root / "schemas"
    if directory.is_symlink():
        raise ValueError("Unexpected schema directory symlink")
    files = {}
    for path in sorted(directory.iterdir()):
        name = path.name
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"Expected a regular file for {name}")
        if name != "context.jsonld" and not re.fullmatch(r"[a-z0-9][a-z0-9-]*\.schema\.json", name):
            raise ValueError(f"Unexpected schema file {name}")
        content = path.read_bytes()
        doc = json.loads(content)
        if name != "context.jsonld" and doc.get("$id") != f"https://corpospec.com/schemas/{tag}/{name}":
            raise ValueError(f"Incorrect schema ID for {name}")
        files[name] = content
    if "context.jsonld" not in files or len(files) < 2:
        raise ValueError("Expected a schema set and context.jsonld")
    return files


def verify(root, files):
    with tempfile.TemporaryDirectory() as output:
        subprocess.run(["cargo", "run", "--locked", "-p", "corpospec-validate", "--",
                        "generate-schemas", output], check=True, cwd=root)
        generated = {p.name: p.read_bytes() for p in (Path(output) / "schemas").iterdir()}
        expected = {name: data for name, data in files.items() if name != "context.jsonld"}
        changed = sorted(name for name in set(generated) | set(expected)
                         if generated.get(name) != expected.get(name))
        if changed:
            raise ValueError(f"Regenerate schemas before releasing. Changed files {changed}")


def bundle(dest, tag, files):
    checksums = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                        for name, data in sorted(files.items()))
    dest.mkdir(exist_ok=True)
    path = dest / f"corpospec-schemas-{tag}.tar.gz"
    with path.open("wb") as stream, gzip.GzipFile(filename="", fileobj=stream, mode="wb", mtime=0) as zipped:
        with tarfile.open(fileobj=zipped, mode="w") as archive:
            for name, data in sorted({**files, "SHA256SUMS": checksums.encode()}.items()):
                info = tarfile.TarInfo(f"{tag}/{name}")
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    (dest / f"{path.name}.sha256").write_text(f"{digest}  {path.name}\n")


def release_manifest(text, target):
    """Edit just the workspace version and exact pins to workspace members."""
    parsed = tomllib.loads(text)
    workspace = parsed["workspace"]
    current = workspace["package"]["version"]
    if not STABLE.fullmatch(target) or not STABLE.fullmatch(current):
        raise ValueError("Expected stable X.Y.Z versions")
    parts = tuple(map(int, target.split(".")))
    if max(parts) >= 2**64 or parts <= tuple(map(int, current.split("."))):
        raise ValueError(f"Choose a stable version higher than {current}")
    workspace["package"]["version"] = target
    text = re.sub(rf'^version = "{re.escape(current)}"', f'version = "{target}"', text, flags=re.M)
    for name, dep in workspace["dependencies"].items():
        if not isinstance(dep, dict) or dep.get("path") not in workspace["members"]:
            continue
        if dep.get("version") != "=" + current:
            raise ValueError(f"Expected an exact pin for {name} at {current}")
        dep["version"] = "=" + target
        text = re.sub(rf'^({re.escape(name)} = .*?version = ")={re.escape(current)}"',
                      rf'\1={target}"', text, flags=re.M)
    if tomllib.loads(text) != parsed:
        raise ValueError("Review the workspace manifest format before preparing a release")
    return text


def prepare(root, target):
    manifest = root / "Cargo.toml"
    revised = release_manifest(manifest.read_text(), target)
    paths = root / "schema-paths.json"
    schemas = root / "schemas"
    examples = root / "examples"
    files = [manifest, root / "Cargo.lock", paths, *schemas.glob("*.schema.json"),
             *examples.rglob("*.yaml"), *examples.rglob("*.md")]
    if schemas.is_symlink() or examples.is_symlink() or any(p.is_symlink() for p in files):
        raise ValueError("Expected regular release files")
    original = {p: p.read_bytes() for p in files}
    try:
        manifest.write_text(revised)
        subprocess.run(["cargo", "update", "--workspace"], cwd=root, check=True)
        cargo = ["cargo", "run", "--locked", "-p"]
        subprocess.run([*cargo, "corpospec-validate", "--", "generate-schemas", "."],
                       check=True, cwd=root)
        index = subprocess.check_output([*cargo, "corpospec-cli", "--", "schema", "paths",
                                         "--format", "json"], cwd=root)
        registry = json.loads(index)
        expected = {r["slug"] + ".schema.json" for r in registry["rules"]}
        if (registry["version"] != "v" + target or
                expected != collect(root, "v" + target).keys() - {"context.jsonld"}):
            raise ValueError("Generated path rules and schemas differ")
        paths.write_bytes(index)
        subprocess.run([sys.executable, "scripts/update_examples.py"],
                       check=True, cwd=root)
    except (Exception, KeyboardInterrupt):
        for path in schemas.glob("*.schema.json"):
            if path not in original:
                path.unlink()
        for path, content in original.items():
            if not path.exists() or path.read_bytes() != content:
                path.write_bytes(content)
        raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--tag", help="Require a matching vX.Y.Z tag and build an archive in dist/")
    mode.add_argument("--prepare", metavar="X.Y.Z", help="Refresh release files for review")
    args = parser.parse_args()
    base = Path(__file__).resolve().parents[1]
    if args.prepare is not None:
        try:
            prepare(base, args.prepare)
        except (ValueError, OSError, subprocess.CalledProcessError) as error:
            parser.error(str(error))
        print(f"Prepared v{args.prepare}. Review the diff and run scripts/check.sh.")
    else:
        release_files = collect(base, args.tag if args.tag is not None else version(base))
        verify(base, release_files)
        if args.tag:
            bundle(base / "dist", args.tag, release_files)
        print(f"Verified {len(release_files)-1} schemas for {version(base)}")
