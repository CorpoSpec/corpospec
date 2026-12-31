import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest

import distribution as dist


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.out = self.root / "dist"
        self.out.mkdir()
        self.tag = "v1.2.3"
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for tool in dist.TOOLS:
            path = self.bin / tool
            path.write_text("#!/bin/sh\necho '" + tool + " 1.2.3'\n")
            path.chmod(0o755)
        (self.root / "LICENSE").write_text("terms")
        for name in ("fonts", "template"):
            path = self.root / "crates/corpospec-report" / name
            path.mkdir(parents=True)
            (path / "file").write_text("resource")

    def test_native_layout_and_reproducibility(self):
        path = dist.native(self.root, self.out, self.tag, dist.TARGETS[0], self.bin)
        data = path.read_bytes()
        with tarfile.open(path) as archive:
            self.assertEqual(set(archive.getnames()), {*dist.TOOLS, "LICENSE", "fonts/file", "template/file"})
            for item in archive:
                self.assertTrue(item.isfile())
                self.assertEqual(item.mode, 0o755 if item.name in dist.TOOLS else 0o644)
        self.assertEqual(dist.native(self.root, self.out, self.tag, dist.TARGETS[0], self.bin).read_bytes(), data)
        (self.bin / "corpospec").unlink()
        with self.assertRaises(ValueError):
            dist.native(self.root, self.out, self.tag, dist.TARGETS[0], self.bin)

    def test_refuse_links_and_incomplete_distribution(self):
        (self.root / "crates/corpospec-report/fonts/link").symlink_to(self.bin)
        with self.assertRaises(ValueError):
            dist.native(self.root, self.out, self.tag, dist.TARGETS[0], self.bin)
        with self.assertRaises(ValueError):
            dist.finalize(self.out, self.tag, "a" * 40)

    def test_manifest_and_offline_installer(self):
        for name in dist.data_names(self.tag):
            (self.out / name).write_bytes(b"fixture")
        for target in dist.TARGETS:
            dist.native(self.root, self.out, self.tag, target, self.bin)
        dist.finalize(self.out, self.tag, "a" * 40)
        manifest = json.loads((self.out / "release.json").read_text())
        self.assertEqual(manifest["commit"], "a" * 40)
        self.assertEqual(manifest["version"], "1.2.3")
        for name, digest in manifest["assets"].items():
            self.assertEqual(hashlib.sha256((self.out / name).read_bytes()).hexdigest(), digest)
        prefix = self.root / "my tools"
        install = ["sh", self.out / "install.sh", "--prefix", prefix,
                   "--archive-dir", self.out, "--version", "1.2.3"]
        subprocess.run(install, check=True)
        subprocess.run(install, check=True)
        self.assertTrue(os.access(prefix / "bin/corpospec", os.X_OK))
        self.assertTrue((prefix / "bin/corpospec").resolve().with_name("fonts").is_dir())
        link = prefix / "bin/corpospec-report"
        link.unlink()
        link.symlink_to(self.bin / "corpospec-report")
        self.assertNotEqual(subprocess.run(install).returncode, 0)
        self.assertEqual(link.resolve(), self.bin / "corpospec-report")
        for archive in self.out.glob("corpospec-v*.tar.gz"):
            archive.write_bytes(b"changed")
        self.assertNotEqual(subprocess.run(install).returncode, 0)
        self.assertNotEqual(subprocess.run([*install[:-1], "1.2.4"]).returncode, 0)
        self.assertTrue(os.access(prefix / "bin/corpospec", os.X_OK))


if __name__ == "__main__":
    unittest.main()
