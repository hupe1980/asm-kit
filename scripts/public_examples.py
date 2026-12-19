"""Attach the actual public Markdown to the temporary desktop consumer."""
import json
from pathlib import Path
import re
import sys


def rust_blocks(text):
    blocks = re.findall(r"^ {0,3}(?:```|~~~)[ \t]*((?:rust|ignore|no_run|should_panic|compile_fail)\b[^\n]*)", text, re.M)
    for mode in blocks:
        if mode.strip() not in ("rust", "rust,compile_fail"):
            raise ValueError(f"unsupported Rust example mode {mode!r}")
    return len(blocks)


def attach(destination, runtime_readme, macro_readme):
    pages = [runtime_readme, macro_readme, *sorted(Path("site/content").rglob("*.md"))]
    modules = []
    count = 0
    for index, page in enumerate(pages):
        try:
            n = rust_blocks(page.read_text(encoding="utf-8"))
        except ValueError as error:
            raise ValueError(f"{page}: {error}") from error
        if n:
            count += n
            name = re.sub(r"\W", "_", page.stem.lower())
            path = json.dumps(str(page.resolve()), ensure_ascii=False)
            modules.append(f"#[doc = include_str!({path})] pub mod {name}_{index} {{}}")
    if not count:
        raise ValueError("no public Rust examples found")
    print(f"Checking {count} Rust blocks in {len(modules)} public pages")
    destination.write_text("\n".join(modules) + "\n", encoding="utf-8")


if __name__ == "__main__":
    attach(*map(Path, sys.argv[1:]))
