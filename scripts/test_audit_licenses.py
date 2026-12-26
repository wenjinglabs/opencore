"""Negative cases for the dependency and source audit. No network access."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase, main
from unittest.mock import patch

import audit_licenses as audit


class LicenseAuditTest(TestCase):
    def test_explicit_reviewed_alternatives(self):
        self.assertEqual(audit.select("MIT OR Apache-2.0 OR LGPL-2.1-or-later"), "Apache-2.0")
        self.assertEqual(audit.select("MIT/Apache-2.0"), "Apache-2.0")
        self.assertEqual(audit.select("Unlicense OR MIT"), "MIT")

    def test_mandatory_licenses_survive_selection(self):
        self.assertEqual(audit.select("(MIT OR Apache-2.0) AND Unicode-3.0"),
                         "Apache-2.0 AND Unicode-3.0")
        self.assertEqual(audit.select("Apache-2.0 AND ISC"), "Apache-2.0 AND ISC")

    def test_unreviewed_and_missing_licenses_are_blocked(self):
        for value in [None, "", "MIT OR unknown", "GPL-3.0-only", "AGPL-3.0-or-later",
                      "MIT AND LGPL-2.1-only", "(MIT OR Apache-2.0) AND GPL-2.0-only",
                      "MIT OR BSD-4-Clause", "LicenseRef-Proprietary"]:
            with self.subTest(value=value), self.assertRaises(ValueError):
                audit.select(value)

    def test_no_fallback_to_unreviewed_local_or_git_packages(self):
        for source in [None, "git+https://example.invalid/example", "registry+https://example.invalid"]:
            pkg = dict(name="fixture", version="1.0", license="Apache-2.0", source=source,
                       manifest_path=str(audit.ROOT / "external" / "Cargo.toml"))
            with self.subTest(source=source), self.assertRaises(ValueError):
                audit.notices({"packages": [pkg]})

    def test_source_markers_and_prebuilt_binaries_are_blocked(self):
        with TemporaryDirectory() as root, patch.object(audit, "ROOT", Path(root)):
            for name, data in [("x.rs", "// SPDX-License-Identifier: AGPL-3.0-only"),
                               ("x.kt", "import com.tungsten.example"),
                               ("x.cpp", "GNU LESSER GENERAL PUBLIC LICENSE"),
                               ("lib.so", ""), ("cache.jar", ""), ("archive.tar.xz", "")]:
                (Path(root) / name).write_text(data, encoding="utf-8")
                with self.subTest(file=name), patch.object(audit.subprocess, "check_output",
                                                           return_value=name.encode() + b"\0"):
                    with self.assertRaises(ValueError):
                        audit.check_source()

    def test_missing_mit_notice_is_rejected(self):
        with TemporaryDirectory() as root:
            pkg = dict(name="fixture", version="1.0", license="MIT",
                       source="registry+https://github.com/rust-lang/crates.io-index",
                       manifest_path=str(Path(root) / "Cargo.toml"))
            with self.assertRaisesRegex(ValueError, "missing license text"):
                audit.notices({"packages": [pkg]})


if __name__ == "__main__":
    main()
