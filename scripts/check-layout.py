"""Reassemble fixed layout references with rustup's llvm-tools. Never run output."""
from pathlib import Path
import subprocess
import tempfile

CASES = Path(__file__).resolve().parents[1] / "crates/asm-kit/tests/layout_cases.txt"
TARGETS = {
    "X86_64": ("x86_64-unknown-linux-gnu", [".intel_syntax noprefix"]),
    "Arm": ("armv7-none-eabi", [".syntax unified", ".arm"]),
    "Thumb": ("thumbv7-none-eabi", [".syntax unified", ".thumb"]),
    "Aarch64": ("aarch64-none-elf", []),
    "Rv64": ("riscv64-unknown-elf", [".option norelax", ".option rvc"]),
}


def rustc(*args):
    return subprocess.check_output(["rustc", *args], text=True).strip()


host = next(line.split()[1] for line in rustc("-vV").splitlines() if line.startswith("host:"))
tools = Path(rustc("--print", "sysroot")) / "lib/rustlib" / host / "bin"


def reference(work, arch, offset, code, size):
    triple, directives = TARGETS[arch]
    lines = directives + code.split(";") + [f".org {int(offset)}", "target:"]
    module = "".join(f'module asm "{line}"\n' for line in lines)
    subprocess.run([tools / "llc", "-filetype=obj", f"-mtriple={triple}", "-o", "case.o", "-"],
                   input=module, text=True, cwd=work, check=True)
    subprocess.run([tools / "rust-lld", "-flavor", "gnu", "--image-base=0", "-Ttext=0", "--no-relax",
                    "--oformat=binary", "-o", "case.bin", "case.o"], cwd=work, check=True)
    with (Path(work) / "case.bin").open("rb") as binary:
        return binary.read(size).hex()


seen = set()
with tempfile.TemporaryDirectory() as work:
    for row in CASES.read_text().splitlines():
        kind, arch, offset, source, alternate, expected = row.split("|")
        if kind in seen or not expected:
            raise SystemExit(f"{kind}: duplicate or empty reference")
        seen.add(kind)
        code = source if alternate == "=" else alternate
        actual = reference(work, arch, offset, code, len(bytes.fromhex(expected)))
        if actual != expected:
            raise SystemExit(f"{kind}: LLVM produced {actual}, expected {expected}")
if len(seen) != 23:
    raise SystemExit(f"expected 23 rows, found {len(seen)}")
print("23 layout references match LLVM")
