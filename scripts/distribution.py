"""Build the portable release assets, then seal the complete platform matrix."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tarfile

from release import bundle, collect, version

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ("corpospec", "corpospec-validate", "corpospec-report", "corpospec-tui")
TARGETS = ("x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl",
           "aarch64-apple-darwin", "x86_64-apple-darwin")


def data_names(tag):
    schemas = f"corpospec-schemas-{tag}.tar.gz"
    return (schemas, schemas + ".sha256", f"corpospec-examples-{tag}.tar.gz",
            f"corpospec-resources-{tag}.tar.gz", "schema-paths.json", "Cargo.lock")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def tree(base, name):
    root = base / name
    if not root.is_dir() or root.is_symlink():
        raise ValueError(f"Missing directory {name}")
    files = {}
    for item in root.rglob("*"):
        if item.is_symlink() or not (item.is_file() or item.is_dir()):
            raise ValueError(f"Invalid asset {item}")
        if item.is_file():
            files[item.relative_to(base).as_posix()] = item
    if not files:
        raise ValueError(f"Empty directory {name}")
    return files


def resources(root):
    base = root / "crates/corpospec-report"
    return tree(base, "fonts") | tree(base, "template") | {"LICENSE": root / "LICENSE"}


def archive(path, files):
    with path.open("wb") as stream, gzip.GzipFile(filename="", fileobj=stream, mode="wb", mtime=0) as zipped:
        with tarfile.open(fileobj=zipped, mode="w") as tar:
            for name, file in sorted(files.items()):
                if file.is_symlink() or not file.is_file() or not file.stat().st_size:
                    raise ValueError(f"Missing or invalid asset {name}")
                info = tarfile.TarInfo(name)
                info.size = file.stat().st_size
                if name in TOOLS:
                    if not file.stat().st_mode & stat.S_IXUSR:
                        raise ValueError(f"Expected executable {name}")
                    info.mode = 0o755
                with file.open("rb") as source:
                    tar.addfile(info, source)
    return path


def native(root, out, tag, target, binaries):
    if target not in TARGETS:
        raise ValueError("Unsupported target")
    return archive(out / f"corpospec-{tag}-{target}.tar.gz",
                   resources(root) | {name: binaries / name for name in TOOLS})


def data(root, out, tag):
    files = collect(root, tag)
    paths = json.loads((root / "schema-paths.json").read_bytes())
    if paths["version"] != tag or {rule["slug"] + ".schema.json" for rule in paths["rules"]} != (
            files.keys() - {"context.jsonld"}):
        raise ValueError("Path registry does not match schemas")
    bundle(out, tag, files)
    archive(out / f"corpospec-resources-{tag}.tar.gz", resources(root))
    archive(out / f"corpospec-examples-{tag}.tar.gz", tree(root, "examples"))
    for name in ("schema-paths.json", "Cargo.lock"):
        shutil.copyfile(root / name, out / name)


def finalize(out, tag, commit):
    expected = {*data_names(tag), *(f"corpospec-{tag}-{target}.tar.gz" for target in TARGETS)}
    if not re.fullmatch("[0-9a-f]{40}", commit) or {p.name for p in out.iterdir()} != expected:
        raise ValueError("Expected the complete release matrix and a full commit ID")
    if any(p.is_symlink() or not p.is_file() or not p.stat().st_size for p in out.iterdir()):
        raise ValueError("Expected non-empty regular release assets")
    assets = {name: digest(out / name) for name in sorted(expected)}
    installer = (ROOT / "scripts/install.sh.in").read_text().replace("@VERSION@", tag[1:])
    for target in TARGETS:
        installer = installer.replace(f"@{target}@", assets[f"corpospec-{tag}-{target}.tar.gz"])
    (out / "install.sh").write_text(installer)
    assets["install.sh"] = digest(out / "install.sh")
    manifest = dict(format_version=1, version=tag[1:], commit=commit, assets=assets)
    (out / "release.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    assets["release.json"] = digest(out / "release.json")
    (out / "SHA256SUMS").write_text("".join(f"{sha}  {name}\n" for name, sha in sorted(assets.items())))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("step", choices=("native", "data", "finalize"))
    parser.add_argument("--target", choices=TARGETS)
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    args.out.mkdir(exist_ok=True)
    tag = version(ROOT)
    if args.step == "data":
        data(ROOT, args.out, tag)
    elif args.step == "native":
        if not args.target:
            parser.error("--target is required for native")
        target_dir = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
        native(ROOT, args.out, tag, args.target, target_dir / args.target / "release")
    else:
        sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        finalize(args.out, tag, sha)
