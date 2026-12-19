#!/usr/bin/env bash
# Run a host consumer and compile an isolated no_std consumer.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
runtime="$PWD/crates/asm-kit"
macros="$PWD/crates/asm-kit-macros"
readme="$PWD/README.md"
case ${1:-} in
    --packaged)
        version=$(python3 scripts/check-release.py --version-only)
        cargo package --locked --workspace --allow-dirty --target-dir "$work/build"
        # Cargo verifies unpacked, normalized sources in this fresh target directory.
        runtime="$work/build/package/asm-kit-$version"
        macros="$work/build/package/asm-kit-macros-$version"
        readme="$runtime/README.md"
        ;;
    "")
        python3 scripts/test_recipes.py
        python3 scripts/test_controls.py
        cargo test --locked -p asm-kit-macros --doc
        ;;
    *) echo "Usage: $0 [--packaged]" >&2; exit 2 ;;
esac
for recipe in desktop embedded; do
    mkdir -p "$work/$recipe/src"
    manifest="$work/$recipe/Cargo.toml"
    cat > "$manifest" <<TOML
[workspace]
[package]
name = "$recipe"
version = "0.0.0"
edition = "2021"
[dependencies.asm-kit]
path = '$runtime'
TOML
    if [[ $recipe = desktop ]]; then
        cat >> "$manifest" <<TOML
[dependencies.asm-kit-macros]
path = '$macros'
[patch.crates-io]
asm-kit = { path = '$runtime' }
TOML
        cat > "$work/$recipe/src/main.rs" <<'RS'
fn main() {
    use asm_kit::{Arch, DiagnosticSession};
    let bytes = asm_kit_macros::asm_bytes!(x86_64, "nop");
    assert_eq!(bytes, &[0x90]);
    assert_eq!(asm_kit::assemble("nop", Arch::X86_64).unwrap(), bytes);
    let mut asm = asm_kit::Assembler::new(Arch::X86_64);
    asm.enable_listing().emit("nop").unwrap();
    let result = asm.finish().unwrap();
    assert_eq!(result.bytes(), bytes);
    let mut buffer = String::new();
    result.write_listing(&mut buffer).unwrap();
    assert_eq!(buffer, result.listing());
    assert!(buffer.contains("90                nop"));
    let errors = DiagnosticSession::new(Arch::X86_64, 8)
        .assemble(7, "nop\nwrongop").unwrap_err();
    let loc = errors[0].primary.unwrap();
    assert_eq!(loc.span.line, 2);
    assert_eq!(loc.line_context(7, "nop\nwrongop").unwrap().line, "wrongop");
    let errors = DiagnosticSession::new(Arch::X86_64, 8)
        .assemble(8, ".if").unwrap_err();
    assert_eq!(errors[0].primary.unwrap().line_context(8, ".if").unwrap().line, ".if");
}
RS
        cargo run --quiet --offline --manifest-path "$manifest"
        python3 scripts/public_examples.py "$work/desktop/src/lib.rs" "$readme" "$macros/README.md"
        cargo test --offline --locked --manifest-path "$manifest" --doc
        cargo tree --locked --offline --manifest-path "$manifest" -i asm-kit >/dev/null
    else
        printf 'default-features = false\nfeatures = ["arm"]\n' >> "$manifest"
        cat > "$work/$recipe/src/lib.rs" <<'RS'
#![no_std]
pub fn highlight(location: asm_kit::Location, input: &str) -> Option<&str> {
    let context = location.line_context(1, input)?;
    context.line.get(context.highlight)
}
pub fn empty() -> bool {
    asm_kit::DiagnosticSession::new(asm_kit::Arch::Arm, 0)
        .assemble(1, "").unwrap().bytes().is_empty()
}
RS
        target=thumbv7em-none-eabihf
        cargo check --offline --manifest-path "$manifest" --target "$target"
        graph=$(cargo tree --offline --manifest-path "$manifest" --target "$target" -e features)
        if grep -Fq 'asm-kit feature "std"' <<< "$graph"; then
            echo "Unexpected std feature" >&2
            exit 1
        fi
    fi
done

# Confirm deferred macro errors point to the original assembly line.
cat > "$work/desktop/src/main.rs" <<'RS'
fn main() {
    let _ = asm_kit_macros::asm_bytes!(x86_64, ".rept 2\nnop\n.endr\ninvalid_mnemonic");
}
RS
if cargo check --offline --manifest-path "$work/desktop/Cargo.toml" >"$work/errors" 2>&1; then
    echo "Expected macro input to fail" >&2
    exit 1
fi
grep -Fq "4:1: unknown mnemonic 'invalid_mnemonic'" "$work/errors" || { cat "$work/errors" >&2; exit 1; }
