"""Local publication checks use no user Maven settings or real Android builds."""
import importlib.util
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

SPEC = importlib.util.spec_from_file_location("publish_android", Path(__file__).with_name("publish_android.py"))
publisher = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(publisher)


class LocalAndroidTest(unittest.TestCase):
    def test_command_targets_isolated_repository_and_includes_transitive_modules(self):
        with tempfile.TemporaryDirectory(prefix="host sdk ") as path:
            repo = Path(path)
            args = publisher.command(repo, "x86_64", True)
            self.assertIn(f"-Dmaven.repo.local={repo.resolve()}", args)
            self.assertIn("-PopencoreDevX64Only=true", args)
            self.assertIn("--offline", args)
            self.assertNotIn("-PopencoreDevX64Only=true", publisher.command(repo, "arm64-v8a", False))
            for name in ("opencore", "opencore-plugins", "opencore-agent", "opencore-controls",
                         "opencore-compose", "openbridge-api", "openbridge"):
                self.assertIn(f":{name}:publishReleasePublicationToMavenLocal", args)

    def test_fails_for_missing_plugin_or_wrong_architecture(self):
        with tempfile.TemporaryDirectory() as path:
            repo = Path(path)
            for name in publisher.MODULES:
                root = repo / "io/opencore" / name / "1.0.0"
                root.mkdir(parents=True)
                stem = root / f"{name}-1.0.0"
                Path(f"{stem}.pom").write_text("<project/>")
                with ZipFile(f"{stem}.{'jar' if name == 'openbridge-api' else 'aar'}", "w") as out:
                    out.writestr("classes.jar", b"example")
                    if name == "opencore":
                        out.writestr("jni/arm64-v8a/libopencore.so", b"arm")
            publisher.verify(repo, "arm64-v8a")
            with self.assertRaisesRegex(ValueError, "x86_64"):
                publisher.verify(repo, "x86_64")
            (repo / "io/opencore/opencore-plugins/1.0.0/opencore-plugins-1.0.0.aar").unlink()
            with self.assertRaisesRegex(FileNotFoundError, "opencore-plugins"):
                publisher.verify(repo, "arm64-v8a")


if __name__ == "__main__":
    unittest.main()
