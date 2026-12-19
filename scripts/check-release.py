"""Check the package pair and optionally a release tag. Never upload."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

RUNTIME = "asm-kit"
MACROS = "asm-kit-macros"


def candidate(metadata, tag=None):
    packages = {p["name"]: p for p in metadata["packages"]}
    if not {RUNTIME, MACROS} <= packages.keys():
        raise ValueError("both asm-kit and asm-kit-macros must be workspace members")
    runtime, macros = packages[RUNTIME], packages[MACROS]
    version = runtime["version"]
    if version != macros["version"]:
        raise ValueError("the two package versions differ")
    if tag is not None and tag != f"v{version}":
        raise ValueError(f"expected tag v{version}, got {tag!r}")
    deps = [dep for dep in macros["dependencies"]
            if dep["name"] == RUNTIME and dep["kind"] is None]
    if len(deps) != 1 or deps[0].get("path") != str(Path(runtime["manifest_path"]).parent):
        raise ValueError("macros must depend on the workspace runtime")
    if deps[0]["req"] != f"={version}":
        raise ValueError(f"pin the macro runtime dependency to ={version}")
    return version


def rehearsal(target):
    return ["cargo", "publish", "--dry-run", "--locked", "--allow-dirty",
            "-p", RUNTIME, "-p", MACROS, "--target-dir", target]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="require an exact v-prefixed release tag")
    parser.add_argument("--version-only", action="store_true", help="skip the packaging dry run")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"], cwd=root))
    try:
        version = candidate(metadata, args.tag)
    except ValueError as error:
        parser.error(str(error))
    print(version, flush=True)
    if not args.version_only:
        # Cargo's temporary registry can reuse an earlier same-version dependency.
        with tempfile.TemporaryDirectory() as target:
            subprocess.run(rehearsal(target), cwd=root, check=True)


if __name__ == "__main__":
    main()
