"""Keep public feature tables aligned with Cargo and macro examples runnable."""
import json
from pathlib import Path
import re
import subprocess
import unittest

from public_examples import rust_blocks


def check_defaults(text, features):
    rows = re.findall(r"^\| `(\w+)` \| (Yes|No|✅|❌) \|", text, re.M)
    actual = {name: flag in {"Yes", "✅"} for name, flag in rows}
    expected = {key: key in features["default"] for key in features if key != "default"}
    if actual != expected or len(rows) != len(expected):
        raise ValueError(f"Incorrect feature table. Expected {expected}, found {rows}")


def check_macros(source):
    fences = re.findall(r"^//[!/]\s*```([^\n]*)", source, re.M)
    if not fences or len(fences) % 2 or any(lang != "rust" for lang in fences[::2]):
        raise ValueError("Every macro example must be a runnable rust block")


class Recipes(unittest.TestCase):
    def test_published_tables(self):
        data = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"]))
        features = next(p["features"] for p in data["packages"] if p["name"] == "asm-kit")
        for path in ["README.md", "site/content/docs/configuration.md"]:
            with self.subTest(path=path):
                check_defaults(Path(path).read_text(), features)

    def test_reject_stale_default(self):
        with self.assertRaises(ValueError):
            check_defaults("| `std` | No |", {"default": ["std"], "std": []})

    def test_reject_ignored(self):
        with self.assertRaises(ValueError):
            check_macros("/// ```rust,ignore\n/// ```")

    def test_public_fences(self):
        self.assertEqual(rust_blocks("```rust\nlet n = 1;\n```\n```rust,compile_fail\n"), 2)
        for mode in ["rust,ignore", "rust,no_run", "rust,ignore-x86_64", "ignore", "no_run"]:
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                rust_blocks(f"```{mode}\ninvalid\n```")

    def test_examples(self):
        check_macros(Path("crates/asm-kit-macros/src/lib.rs").read_text())


if __name__ == "__main__":
    unittest.main()
