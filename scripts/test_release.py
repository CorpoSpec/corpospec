import hashlib
import json
import subprocess
import tarfile
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest.mock import patch

import example_release
import update_examples
from release import bundle, collect, prepare, release_manifest


class ExampleExportTest(unittest.TestCase):
    def test_only_a_complete_matching_set_selects_release_expectations(self):
        def manifest(release):
            return (example_release.header("manifest", release)
                    + f'corpospec_version: "{release}"\nschema_version: "{release}"\n')

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            paths = [root / name / "manifest.yaml" for name in example_release.COMPANIES]
            for path in paths:
                path.parent.mkdir()
                path.write_text(manifest(example_release.CURRENT))
            self.assertFalse(example_release.is_v020(root))
            for path in paths:
                path.write_text(manifest("0.21.0"))
            self.assertFalse(example_release.is_v020(root))
            paths[0].write_text(manifest(example_release.CURRENT))
            with self.assertRaisesRegex(ValueError, "same release"):
                example_release.is_v020(root)
            old = manifest("0.20.0")
            paths[0].write_text(old)
            with self.assertRaisesRegex(ValueError, "same release"):
                example_release.is_v020(root)
            for path in paths:
                path.write_text(old)
            self.assertTrue(example_release.is_v020(root))
            for bad in [old.replace("v0.20.0/", "v0.19.0/"),
                        old.replace('schema_version: "0.20.0"', 'schema_version: "0.19.0"'),
                        old + 'schema_version: "0.20.0"\n', manifest("0.19.0")]:
                paths[0].write_text(bad)
                with self.assertRaisesRegex(ValueError, "metadata"):
                    example_release.is_v020(root)


class BundleTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.schemas = self.root / "schemas"
        self.schemas.mkdir()
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n')
        (self.schemas / "context.jsonld").write_text("{}")
        self.schema = self.schemas / "demo.schema.json"
        self.schema.write_text(json.dumps({"$id": "https://corpospec.com/schemas/v1.2.3/demo.schema.json"}))

    def test_scenario_overlays_follow_the_example_schema_version_without_a_manifest(self):
        overlay = self.root / "examples/flows/retention/evidence.yaml"
        overlay.parent.mkdir(parents=True)
        original = "# yaml-language-server: $schema=https://corpospec.com/schemas/v1.2.2/demo.schema.json\nid: demo\n"
        overlay.write_text(original)
        with patch.object(update_examples, "ROOT", self.root):
            with self.assertRaises(SystemExit):
                update_examples.refresh(check=True)
            self.assertEqual(overlay.read_text(), original)
            update_examples.refresh()
            self.assertEqual(overlay.read_text(), original.replace("v1.2.2", "v1.2.3"))
            update_examples.refresh(check=True)

    def test_reproducible_archive(self):
        tag = "v1.2.3"
        files = collect(self.root, tag)
        bundle(self.root, tag, files)
        path = self.root / "corpospec-schemas-v1.2.3.tar.gz"
        data = path.read_bytes()
        bundle(self.root, tag, dict(reversed(list(files.items()))))
        self.assertEqual(data, path.read_bytes())
        self.assertEqual(Path(str(path) + ".sha256").read_text(),
                         f"{hashlib.sha256(data).hexdigest()}  {path.name}\n")
        with tarfile.open(path) as archive:
            checksums = archive.extractfile(f"{tag}/SHA256SUMS").read().decode()
            self.assertEqual(len(archive.getnames()), len(files) + 1)
            for name, content in files.items():
                self.assertIn(f"{hashlib.sha256(content).hexdigest()}  {name}\n", checksums)
                self.assertEqual(archive.extractfile(f"{tag}/{name}").read(), content)

    def test_prepare_scopes_version_changes(self):
        manifest = (Path(__file__).resolve().parents[1] / "Cargo.toml").read_text()
        old = tomllib.loads(manifest)["workspace"]["package"]["version"]
        manifest += f'outside = {{ version = "={old}" }}\n'
        major = int(old.split(".")[0])
        target = f"{major + 1}.0.0"
        updated = tomllib.loads(release_manifest(manifest, target))["workspace"]
        self.assertEqual(updated["package"]["version"], target)
        self.assertEqual(updated["dependencies"]["outside"]["version"], "=" + old)
        pins = [dep["version"] for dep in updated["dependencies"].values()
                if isinstance(dep, dict) and "path" in dep]
        self.assertEqual(pins, ["=" + target] * (len(updated["members"]) - 1))
        with self.assertRaises(ValueError):
            release_manifest(manifest.replace(f'"={old}"', '"=1.2.3-bad"', 1), target)

    @patch("release.subprocess.run")
    def test_prepare_rejects_bad_versions_before_writes(self, run):
        manifest = self.root / "Cargo.toml"
        before = manifest.read_bytes()
        for target in ("v1.2.4", "1.2", "1.2.4-beta", "01.2.4", "1.2.3", "0.9.9", "1.2.4\n"):
            with self.subTest(target=target), self.assertRaises(ValueError):
                prepare(self.root, target)
            self.assertEqual(manifest.read_bytes(), before)
        run.assert_not_called()

    @patch("release.subprocess.run", side_effect=subprocess.CalledProcessError(1, ["cargo"]))
    def test_prepare_failed_resolution_does_not_change_checkout(self, run):
        manifest = self.root / "Cargo.toml"
        manifest.write_text('[workspace]\nmembers = ["crates/demo"]\n[workspace.package]\n'
                            'version = "1.2.3"\n[workspace.dependencies]\n'
                            'demo = { path = "crates/demo", version = "=1.2.3" }\n')
        (self.root / "Cargo.lock").write_text("unchanged")
        (self.root / "schema-paths.json").write_text("{}")
        (self.root / "examples").mkdir()
        before = manifest.read_bytes()
        with self.assertRaises(subprocess.CalledProcessError):
            prepare(self.root, "1.10.0")
        self.assertEqual(run.call_args.args[0], ["cargo", "update", "--workspace"])
        self.assertEqual(manifest.read_bytes(), before)
        self.assertEqual((self.root / "Cargo.lock").read_text(), "unchanged")

    def test_malformed_manifest_identifies_the_file_before_writing(self):
        manifest = self.root / "examples/acme/manifest.yaml"
        manifest.parent.mkdir(parents=True)
        with patch.object(update_examples, "ROOT", self.root):
            for key in ("schema_version", "corpospec_version"):
                for count in (1, 2):
                    original = (key + ': "1.0.0"\n') * count
                    manifest.write_text(original)
                    with self.assertRaisesRegex(ValueError, "examples/acme/manifest.yaml"):
                        update_examples.refresh()
                    self.assertEqual(manifest.read_text(), original)

    def test_preparation_refreshes_workflow_headers_and_company_versions(self):
        company = self.root / "examples/acme"
        flow = self.root / "examples/flows/transition.yaml"
        company.mkdir(parents=True)
        flow.parent.mkdir()
        header = "# yaml-language-server: $schema=https://corpospec.com/schemas/v1.0.0/demo.schema.json\n"
        flow.write_text(header + "id: flow\n")
        manifest = company / "manifest.yaml"
        manifest.write_text(header + 'corpospec_version: "1.0.0"\nschema_version: "1.0.0"\n')
        with patch.object(update_examples, "ROOT", self.root):
            update_examples.refresh()
        self.assertEqual(flow.read_text(), header.replace("1.0.0", "1.2.3") + "id: flow\n")
        self.assertEqual(manifest.read_text().count("1.2.3"), 3)

    def test_exact_files(self):
        self.assertEqual(set(collect(self.root, "v1.2.3")), {"demo.schema.json", "context.jsonld"})

    def test_tag_mismatch(self):
        for tag in ["v2.0.0", "v1.2.3-rc1", "1.2.3", "v1.2.3/extra"]:
            with self.assertRaises(ValueError):
                collect(self.root, tag)

    def test_wrong_id(self):
        self.schema.write_text('{"$id":"https://example.com/demo.schema.json"}')
        with self.assertRaises(ValueError):
            collect(self.root, "v1.2.3")

    def test_empty(self):
        self.schema.unlink()
        with self.assertRaises(ValueError):
            collect(self.root, "v1.2.3")

    def test_unrelated_file(self):
        (self.schemas / "note.md").write_text("Notes")
        with self.assertRaises(ValueError):
            collect(self.root, "v1.2.3")

    def test_symlink(self):
        self.schema.unlink()
        self.schema.symlink_to("../Cargo.toml")
        with self.assertRaises(ValueError):
            collect(self.root, "v1.2.3")


if __name__ == "__main__":
    unittest.main()
