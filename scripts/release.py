"""Verify the workspace schema set and optionally build a reproducible release artifact."""
import argparse
import gzip
import hashlib
import io
import json
import re
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path


def version(root):
    value = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", value):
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


def require_tag(root, tag):
    """Only stage files from the exact published source tag."""
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

    if git("status", "--porcelain"):
        raise ValueError("Check out a clean working tree before staging schemas")
    ref = f"refs/tags/{tag}"
    upstream = "https://github.com/CorpoSpec/corpospec.git"
    refs = {name: sha for sha, name in (line.split() for line in
            git("ls-remote", "--tags", upstream, ref, ref + "^{}").splitlines())}
    if git("rev-parse", "HEAD") != refs.get(ref + "^{}", refs.get(ref)):
        raise ValueError(f"HEAD does not match the official {tag} tag")


def stage_site(site, tag, files):
    # Never merge into a published directory or follow a link out of this checkout.
    output = site / "public" / "schemas"
    if output.is_symlink() or output.parent.is_symlink() or not output.is_dir():
        raise ValueError("Expected a site checkout containing public/schemas/")
    target = output / tag
    target.mkdir(exist_ok=False)
    for name, data in files.items():
        with (target / name).open("xb") as stream:
            stream.write(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="Require a matching vX.Y.Z tag and build an archive in dist/")
    parser.add_argument("--site", type=Path, help="Stage a new version in a site checkout for review")
    args = parser.parse_args()
    if args.site and not args.tag:
        parser.error("--site requires --tag")
    base = Path(__file__).resolve().parents[1]
    release_files = collect(base, args.tag if args.tag is not None else version(base))
    if args.site:
        require_tag(base, args.tag)
    verify(base, release_files)
    if args.tag:
        bundle(base / "dist", args.tag, release_files)
    if args.site:
        stage_site(args.site, args.tag, release_files)
    print(f"Verified {len(release_files)-1} schemas for {version(base)}")
