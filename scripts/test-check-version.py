#!/usr/bin/env python3

# SPDX-FileCopyrightText: Contributors to District AI for Linux
#
# SPDX-License-Identifier: Apache-2.0

"""Exercise check-version.py's argument handling as a command."""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class CheckVersionCliTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.script = self.root / "scripts" / "check-version.py"
        self.script.parent.mkdir()
        shutil.copyfile(Path(__file__).with_name(self.script.name), self.script)

    def run_cli(self, *args):
        return subprocess.run(
            [sys.executable, str(self.script), *args],
            cwd=self.root,
            capture_output=True,
            text=True,
            timeout=10,
        )

    def test_help_does_not_need_workspace_files(self):
        for option in ("-h", "--help"):
            with self.subTest(option=option):
                result = self.run_cli(option)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("usage:", result.stdout)
                self.assertIn("v0.1.0 or 0.1.0", result.stdout)
                self.assertEqual(result.stderr, "")

    def test_invalid_arguments_do_not_need_workspace_files(self):
        for args in (("--bogus",), ("-x",), ("-1",), ("v0.1.0", "--bogus"), ("v0.1.0", "0.1.0")):
            with self.subTest(args=args):
                result = self.run_cli(*args)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("usage:", result.stderr)
                self.assertIn(args[-1], result.stderr)
                self.assertNotIn("Traceback", result.stderr)
                self.assertEqual(result.stdout, "")

    def test_release_tag_checks(self):
        metainfo = self.root / "crates/district-app/data/com.distronode.DistrictAI.metainfo.xml"
        metainfo.parent.mkdir(parents=True)
        metainfo.write_text(
            '<component><releases><release version="0.1.0" date="2026-01-01"/>'
            '</releases></component>\n',
            encoding="utf-8",
        )
        (self.root / "Cargo.toml").write_text(
            '[workspace]\nmembers = []\n[workspace.package]\nversion = "0.1.0"\n',
            encoding="utf-8",
        )
        (self.root / "CHANGELOG.md").write_text("## [0.1.0] - 2026-01-01\n", encoding="utf-8")
        for name in ("README.md", "SECURITY.md"):
            (self.root / name).write_text("0.1.0 is the current release\n", encoding="utf-8")

        for args in ((), ("v0.1.0",), ("0.1.0",)):
            with self.subTest(args=args):
                result = self.run_cli(*args)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("version 0.1.0 is consistent", result.stdout)

        result = self.run_cli("v0.1.1")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("the tree says 0.1.0 but the tag says v0.1.1", result.stderr)


if __name__ == "__main__":
    unittest.main()
