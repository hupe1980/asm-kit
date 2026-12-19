"""Measure repeatability on one unchanged binary or replay saved reports."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import subprocess

BASE = {"oneshot", "builder_single", "builder_split", "builder_origin"}
CURRENT = BASE | {"mapped"}
SUBMISSIONS = {name: 4 if name == "builder_split" else 1 for name in sorted(CURRENT)}
SPLIT = {"builder_single": 1, "builder_presplit": 4, "builder_split": 4}
UNITS = {"ns": 1, "µs": 1000, "us": 1000, "ms": 1_000_000, "s": 1_000_000_000}


def parse(log):
    values = {}
    groups = re.findall(r"^((?:api|split)_comparison)/", log, re.M)
    if len(set(groups)) != 1:
        raise ValueError("missing or mixed benchmark groups")
    group = groups[0]
    records = re.findall(rf"^{group}/(\w+)\s+time:\s+\[([^\]\n]+)\][ \t]*$", log, re.M)
    if len(records) != len(groups):
        raise ValueError("malformed benchmark record")
    for case, interval in records:
        if case in values:
            raise ValueError(f"duplicate result for {case}")
        fields = interval.split()
        if len(fields) != 6 or any(unit not in UNITS for unit in fields[1::2]):
            raise ValueError(f"invalid units or interval for {case}")
        triple = [float(fields[i]) * UNITS[fields[i + 1]] for i in (0, 2, 4)]
        low, estimate, high = triple
        if not (0 < low <= estimate <= high and math.isfinite(high)):
            raise ValueError(f"invalid interval for {case}")
        values[case] = triple
    valid = (set(SPLIT),) if group == "split_comparison" else (BASE, CURRENT)
    if set(values) not in valid:
        raise ValueError(f"unexpected case set {sorted(values)}")
    return values


def declared_cases(out):
    path = out / "environment.json"
    if not path.exists():
        return None  # Standalone logs predate the metadata contract.
    data = json.loads(path.read_text())
    counts = data.get("submissions") if isinstance(data, dict) else None
    if counts == [1, 1, 4, 1] and all(type(n) is int for n in counts):
        return BASE
    if counts in (SUBMISSIONS, SPLIT) and all(type(n) is int for n in counts.values()):
        return set(counts)
    raise ValueError("invalid workload metadata in environment.json")


def replay(out):
    expected = declared_cases(out)
    rows = []
    for pair in range(1, 4):
        left, right = [parse((out / f"{pair}{side}.log").read_text()) for side in "AB"]
        if expected is None:
            expected = set(left)
        if set(left) != expected or set(right) != expected:
            raise ValueError("case sets differ between runs")
        for case in sorted(expected):
            a, b = left[case], right[case]
            change = (b[1] - a[1]) / a[1] * 100
            if not math.isfinite(change):
                raise ValueError(f"nonfinite change for {case}")
            verdict = "investigate" if abs(change) > 5 else "within threshold"
            rows.append(dict(pair=pair, case=case, a_ns=a, b_ns=b,
                             change_percent=change, verdict=verdict))
    return rows


def collect(out, split):
    out.mkdir(parents=True, exist_ok=False)
    os.chdir(Path(__file__).resolve().parents[1])
    artifacts = subprocess.check_output([
        "cargo", "bench", "--locked", "-p", "asm-kit", "--bench", "throughput",
        "--no-run", "--message-format=json"
    ], text=True)
    binary, = [a["executable"] for a in map(json.loads, artifacts.splitlines())
               if a.get("executable") and a["target"]["name"] == "throughput"]
    metadata = dict(host=platform.platform(), cpu=platform.machine(),
                    rustc=subprocess.check_output(["rustc", "-Vv"], text=True),
                    revision=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
                    dirty=bool(subprocess.check_output(["git", "status", "--porcelain"])),
                    rustflags=os.getenv("RUSTFLAGS", ""), features="default",
                    binary_sha256=hashlib.sha256(Path(binary).read_bytes()).hexdigest(),
                    input_bytes=15, output_bytes=4,
                    submissions=SPLIT if split else SUBMISSIONS)
    (out / "environment.json").write_text(json.dumps(metadata, indent=2))
    for pair in range(1, 4):
        for side in "AB":
            with (out / f"{pair}{side}.log").open("w") as log:
                subprocess.run([
                    binary, "--bench", "split_comparison" if split else "api_comparison", "--noplot", "--discard-baseline",
                    "--warm-up-time", "1", "--measurement-time", "2", "--sample-size", "30",
                ], stdout=log, stderr=subprocess.STDOUT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--split", action="store_true", help="isolate four submissions with and without splitting")
    mode.add_argument("--replay", action="store_true", help="read six saved logs without writing")
    args = parser.parse_args()
    out = args.directory.resolve()
    try:
        if not args.replay:
            collect(out, args.split)
        rows = replay(out)
        if not args.replay:
            (out / "summary.json").write_text(json.dumps(rows, indent=2))
    except (OSError, ValueError, subprocess.CalledProcessError) as err:
        parser.exit(2, f"Inconclusive — {err}\n")
    for row in rows:
        print(row["pair"], row["case"], *[f"{row[key][1]:.2f}" for key in ("a_ns", "b_ns")],
              f"{row['change_percent']:+.2f}%", row["verdict"])
    flags = sum(row["verdict"] == "investigate" for row in rows)
    print(f"{flags}/{len(rows)} pairs exceed 5%.",
          "Inconclusive." if flags else "Within threshold on this host.")


if __name__ == "__main__":
    main()
