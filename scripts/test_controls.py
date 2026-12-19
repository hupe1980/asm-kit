"""Regression cases for reading saved Criterion reports."""
from pathlib import Path
import json
import runpy
import tempfile
import unittest

controls = runpy.run_path(str(Path(__file__).with_name("benchmark-controls.py")))
parse = controls["parse"]
cases = "oneshot builder_single builder_origin builder_split".split()
report = "".join(f"api_comparison/{name}  time:   [900 ns 1 µs 1.1 µs]\n" for name in cases)


class Controls(unittest.TestCase):
    def test_units_and_replay(self):
        self.assertEqual(parse(report)["oneshot"], [900, 1000, 1100])
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            with self.assertRaises(FileNotFoundError):
                controls["replay"](path)
            for pair in range(1, 4):
                for side in "AB":
                    (path / f"{pair}{side}.log").write_text(report)
            rows = controls["replay"](path)
            self.assertEqual(len(rows), 12)
            self.assertTrue(all(row["change_percent"] == 0 for row in rows))
            self.assertEqual(len(list(path.iterdir())), 6)
            (path / "3B.log").write_text(report + "api_comparison/mapped time: [1 ns 2 ns 3 ns]\n")
            with self.assertRaises(ValueError):
                controls["replay"](path)

    def test_truncated_archive(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            for pair in range(1, 4):
                for side in "AB":
                    (path / f"{pair}{side}.log").write_text(report)
            metadata = path / "environment.json"
            metadata.write_text(json.dumps({"submissions": [1, 1, 4, 1]}))
            self.assertEqual(len(controls["replay"](path)), 12)
            for bad in [None, {}, {"submissions": {**dict.fromkeys(cases, 1), "builder_split": 4, "mapped": 1}},
                        {"submissions": [1, 1, 1, 1]}]:
                metadata.write_text(json.dumps(bad))
                with self.subTest(bad=bad), self.assertRaises(ValueError):
                    controls["replay"](path)

    def test_focused_reports(self):
        counts = {"builder_single": 1, "builder_presplit": 4, "builder_split": 4}
        lines = [f"split_comparison/{name} time: [1 ns 2 ns 3 ns]\n" for name in counts]
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            (path / "environment.json").write_text(json.dumps({"submissions": counts}))
            for pair in range(1, 4):
                for side in "AB":
                    (path / f"{pair}{side}.log").write_text("".join(lines))
            self.assertEqual(len(controls["replay"](path)), 9)
            for bad in ["".join(lines[1:]), report, report + "".join(lines),
                        "".join(lines).replace("split_comparison", "api_comparison")]:
                (path / "2A.log").write_text(bad)
                with self.subTest(bad=bad), self.assertRaises(ValueError):
                    controls["replay"](path)

    def test_nonfinite_change(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            for side, value in [("A", "1e-300"), ("B", "1e300")]:
                interval = " ".join([value + " ns"] * 3)
                (path / f"1{side}.log").write_text(report.replace("900 ns 1 µs 1.1 µs", interval))
            with self.assertRaisesRegex(ValueError, "nonfinite"):
                controls["replay"](path)

    def test_reject_duplicate(self):
        with self.assertRaises(ValueError):
            parse(report + report)

    def test_invalid_input(self):
        for bad in [report + "api_comparison/mapped time: [", report.split("\n", 1)[1], report.replace("900 ns", "2 µs"),
                    report.replace("900 ns", "0 ns"), report.replace("µs", "xs"),
                    report.replace("1.1 µs", "nan µs")]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                parse(bad)


if __name__ == "__main__":
    unittest.main()
