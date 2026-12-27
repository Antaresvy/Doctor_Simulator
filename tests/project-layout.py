#!/usr/bin/env python3
"""Guard the active project layout without inspecting/removing user-local files."""
import json
import subprocess
import sys
import unittest
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class Scripts(HTMLParser):
    def __init__(self):
        super().__init__()
        self.paths = []
    def handle_starttag(self, tag, attrs):
        if tag == "script" and dict(attrs).get("src"):
            self.paths.append(dict(attrs)["src"])


class ProjectLayoutTests(unittest.TestCase):
    def test_tracked_root_is_only_entry_config_and_responsibility_directories(self):
        listed = subprocess.check_output(
            ["git", "-C", str(ROOT), "ls-files", "-z", "--"], text=True)
        tracked = [Path(name) for name in listed.split("\0") if name]
        files = {p.name for p in tracked if len(p.parts) == 1}
        dirs = {p.parts[0] for p in tracked if len(p.parts) > 1}
        self.assertEqual(files, {".assetsignore", ".gitignore", "index.html",
                                 "LICENSE", "README.md", "wrangler.jsonc"})
        self.assertEqual(dirs, {".github", "web", "engine", "database", "tools", "tests", "docs"})
        # Read the version-controlled paths only; ignored or untracked local
        # dependencies and player files are not part of the layout contract.
        for name in ("tests/legacy/index.html", "tests/legacy/data/cases.js",
                     "tests/legacy/README.md", "tests/legacy/值班医生模拟器.zip",
                     "tests/legacy/package.json", "web/generated/engine.js"):
            self.assertIn(Path(name), tracked)
            self.assertTrue((ROOT / name).is_file())

    def test_classic_entry_and_single_ordered_bootstrap(self):
        parser = Scripts()
        parser.feed((ROOT / "index.html").read_text(encoding="utf-8"))
        self.assertTrue(parser.paths)
        self.assertEqual(len(parser.paths), len(set(parser.paths)))
        self.assertTrue(all(path.startswith("web/") for path in parser.paths))
        self.assertIn("web/generated/engine.js", parser.paths)
        self.assertEqual(parser.paths[-1], "web/state/bootstrap.js")
        for group, upstream in [
            ("runtime", "web/generated/engine.js"),
            ("state", "web/runtime/bootstrap.js"),
        ]:
            scripts = [path for path in parser.paths if path.startswith("web/" + group + "/")]
            self.assertTrue(scripts)
            self.assertEqual(scripts[-1], f"web/{group}/bootstrap.js")
            self.assertLess(parser.paths.index(upstream), parser.paths.index(scripts[0]))

    def test_release_contains_only_root_entry_and_linked_web_assets(self):
        result = subprocess.run(
            [sys.executable, "tools/published_assets.py", "--json"], cwd=ROOT,
            text=True, capture_output=True, check=True)
        assets = json.loads(result.stdout)
        self.assertEqual(assets["published"], assets["required"])
        self.assertTrue(all(name == "index.html" or name.startswith("web/")
                            for name in assets["published"]))
        for name in ("web/generated/engine.js", "web/styles/styles.css",
                     "web/styles/game-ui.css", "web/styles/responsive.css",
                     "web/assets/images/hospital-morning.png",
                     "web/assets/images/loading-corridor.png"):
            self.assertIn(name, assets["published"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
