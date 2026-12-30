import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

import headless_modpack_fixture as fixture


class SyntheticPackFixtureTest(unittest.TestCase):
    def test_deterministic_fixture_real_receipt_and_inert_jars(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            a, b = root / "a", root / "b"
            info = fixture.create_fixture(a, 32)
            self.assertEqual(info, fixture.create_fixture(b, 32))
            ah, bh = fixture.tree_hashes(a), fixture.tree_hashes(b)
            self.assertEqual(ah, bh)
            self.assertEqual(fixture.tree_digest(ah), fixture.tree_digest(bh))
            self.assertEqual(info["top_level_mod_jars"], 32)
            self.assertEqual(info["nested_mod_jars"], 8)
            home = a / "instances" / fixture.INSTANCE
            receipt = json.loads((a / fixture.RECEIPT).read_bytes())
            self.assertEqual(len(receipt["files"]), 102)
            self.assertEqual(receipt["profile"],
                             hashlib.sha1((home / "launch-profile.json").read_bytes()).hexdigest())
            for row in receipt["files"]:
                data = (home / row["path"]).read_bytes()
                self.assertEqual(len(data), row["size"])
                self.assertEqual(hashlib.sha1(data).hexdigest(), row["sha1"])
                self.assertEqual(row["url"], "")
            nested = 0
            for path in sorted((home / ".minecraft/mods").glob("mod_*.jar")):
                with zipfile.ZipFile(path) as jar:
                    meta = json.loads(jar.read("fabric.mod.json"))
                    self.assertFalse("entrypoints" in meta)
                    self.assertFalse(any(name.endswith(".class") for name in jar.namelist()))
                    for child in meta.get("jars", []):
                        nested += 1
                        with zipfile.ZipFile(io.BytesIO(jar.read(child["file"]))) as inner:
                            self.assertIn("fabric.mod.json", inner.namelist())
                            self.assertFalse(any(name.endswith(".class") for name in inner.namelist()))
            self.assertEqual(nested, 8)

    def test_same_length_metadata_edit_and_missing_nested_fixture(self):
        first = fixture.mod_archive(1, 192)
        changed = fixture.mod_archive(1, 192, version="2.2.3")
        self.assertEqual(len(first), len(changed))
        self.assertNotEqual(first, changed)
        with zipfile.ZipFile(io.BytesIO(changed)) as jar:
            self.assertEqual(json.loads(jar.read("fabric.mod.json"))["version"], "2.2.3")
        with zipfile.ZipFile(io.BytesIO(fixture.mod_archive(0, 192, missing_nested=True))) as jar:
            self.assertIn({"file": "lib/missing.jar"}, json.loads(jar.read("fabric.mod.json"))["jars"])
            self.assertNotIn("lib/missing.jar", jar.namelist())

    def test_refuses_existing_output_and_excludes_only_cache_hints(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "keep").write_bytes(b"keep")
            with self.assertRaises(ValueError):
                fixture.create_fixture(root, 32)
            self.assertEqual((root / "keep").read_bytes(), b"keep")
            before = fixture.tree_hashes(root)
            fixture.write(root / fixture.STARTUP, b"generated startup hint")
            self.assertEqual(fixture.tree_hashes(root), before)
            fixture.write(root / "opencore/other", b"must be included")
            self.assertNotEqual(fixture.tree_hashes(root), before)

    def test_refuses_link_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = root / "target"
            target.mkdir()
            link = root / "linked"
            try:
                link.symlink_to(target, target_is_directory=True)
            except (OSError, NotImplementedError):
                self.skipTest("symlink unavailable")
            with self.assertRaises(ValueError):
                fixture.create_fixture(link, 32)
            self.assertEqual(list(target.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
