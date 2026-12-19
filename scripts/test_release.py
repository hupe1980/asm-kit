"""Offline release checks with synthetic Cargo metadata."""
from pathlib import Path
import runpy
import unittest

release = runpy.run_path(str(Path(__file__).with_name("check-release.py")))
candidate = release["candidate"]


class Release(unittest.TestCase):
    def setUp(self):
        self.runtime = dict(name="asm-kit", version="1.2.3", manifest_path="runtime/Cargo.toml")
        self.dep = dict(name="asm-kit", path="runtime", kind=None, req="=1.2.3")
        self.macros = dict(name="asm-kit-macros", version="1.2.3", dependencies=[self.dep])
        self.metadata = dict(packages=[self.runtime, self.macros])

    def test_tag(self):
        self.assertEqual(candidate(self.metadata, "v1.2.3"), "1.2.3")
        for tag in ["v1.2.2", "1.2.3", "v1.2.3-dev", ""]:
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                candidate(self.metadata, tag)

    def test_members(self):
        for member in self.metadata["packages"]:
            with self.assertRaises(ValueError):
                candidate(dict(packages=[member]))
        self.macros["version"] = "1.2.4"
        with self.assertRaises(ValueError):
            candidate(self.metadata)

    def test_dependency(self):
        for change in [dict(path="elsewhere"), dict(req="^1.2.3"), dict(kind="dev")]:
            self.macros["dependencies"] = [{**self.dep, **change}]
            with self.subTest(change=change), self.assertRaises(ValueError):
                candidate(self.metadata)

    def test_rehearsal(self):
        command = release["rehearsal"]("fresh")
        self.assertEqual(command[:2], ["cargo", "publish"])
        self.assertIn("--dry-run", command)
        self.assertIn("--locked", command)
        self.assertNotIn("--workspace", command)
        self.assertEqual([command[i+1] for i, arg in enumerate(command) if arg == "-p"],
                         ["asm-kit", "asm-kit-macros"])
        self.assertEqual(command[command.index("--target-dir")+1], "fresh")


if __name__ == "__main__":
    unittest.main()
