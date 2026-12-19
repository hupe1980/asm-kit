+++
title = "API Overview"
description = "Choose a Rust assembly API, inspect results and trace diagnostics to the original source."
weight = 3
+++

See [docs.rs](https://docs.rs/asm-kit) for all types and methods.

## Choose an entry point

| Goal | Entry point | Result |
|---|---|---|
| Assemble a single string | [`assemble`](https://docs.rs/asm-kit/latest/asm_kit/fn.assemble.html) | Owned bytes |
| Inspect labels or listings and set limits | [`Assembler`](https://docs.rs/asm-kit/latest/asm_kit/assembler/struct.Assembler.html) | Final image and metadata |
| Highlight an error in the original input | [`DiagnosticSession`](#diagnostic-locations) | Final image or source-aware diagnostics |
| Assemble a constant at compile time | [`asm_bytes!`](https://docs.rs/asm-kit-macros/) | Static byte slice |

### One-shot

```rust
use asm_kit::{assemble, assemble_at, Arch, AsmError};

fn main() -> Result<(), AsmError> {
    let code = assemble("nop", Arch::X86_64)?;
    assert_eq!(code, [0x90]);

    let at_addr = assemble_at("entry:\n.quad entry", Arch::X86_64, 0x40_1000)?;
    assert_eq!(at_addr, 0x40_1000_u64.to_le_bytes());
    Ok(())
}
```

### Builder

`Assembler` is the full pipeline. `emit()` may be called repeatedly — each call
appends — and `finish()` consumes the assembler to resolve labels, relax
branches and produce the output.

```rust
use asm_kit::{Arch, Assembler, AsmError};

fn main() -> Result<(), AsmError> {
    let mut asm = Assembler::new(Arch::X86_64);
    asm.base_address(0x40_1000).enable_listing();
    asm.emit("entry:")?;
    asm.emit("nop")?;
    let result = asm.finish()?;
    assert_eq!(result.label_address("entry"), Some(0x40_1000));
    assert!(result.listing().contains("entry:"));
    Ok(())
}
```

Configuration is set before emitting: `base_address`, `syntax`, `optimize`,
`limits`, `enable_listing`, `define_constant`, `define_external` and
`define_preprocessor_symbol`. There are also builder methods for emitting data
directly — `db`, `dw`, `dd`, `dq`, `ascii`, `asciz`, `align`, `org`, `fill`,
`space` — for when it is easier to call a method than to format a directive.

`reset()` clears the assembled state while keeping configuration, so one
assembler can be reused across independent jobs.

### Writing a listing

`AssemblyResult::write_listing` appends to a `core::fmt::Write` sink. For an owned string, use `listing()`. Both include up to eight bytes per row and split at labels and captured source lines.

```rust
use asm_kit::{Arch, Assembler};

let mut asm = Assembler::new(Arch::X86_64);
asm.enable_listing().emit("entry:\nnop").unwrap();
let result = asm.finish().unwrap();
let mut buffer = String::new();
result.write_listing(&mut buffer).unwrap();
assert_eq!(buffer, result.listing());
```

A rejected write returns `fmt::Error` immediately. Discard any partial output before retrying. Source capture is optional and can include user input. Leave it disabled when the destination should contain only addresses, labels and bytes.

A Thumb function can have a symbol value of 1 while the listing places its first byte at 0. The low bit marks Thumb state. Ordinary labels at odd addresses keep their position. Reassemble old serialized results to recover this distinction.

## What comes back

[`AssemblyResult`](https://docs.rs/asm-kit/latest/asm_kit/assembler/struct.AssemblyResult.html)
holds the bytes plus everything the linker learned while producing them:

```rust
use asm_kit::{Arch, Assembler, AsmError};

fn main() -> Result<(), AsmError> {
    let mut asm = Assembler::new(Arch::X86_64);
    asm.emit("item:\n.quad item")?;
    let result = asm.finish()?;
    assert_eq!(result.label_address("item"), Some(0));
    assert_eq!(result.bytes(), &[0; 8]);
    assert_eq!(result.relocations()[0].label, "item");
    for (name, addr) in result.labels() {
        println!("{name} = {addr:#x}");
    }
    Ok(())
}
```

`into_bytes()` takes ownership when the metadata is not needed.

## Errors

The one-shot functions and ordinary builder return `AsmError`. Many variants carry a `Span` in the text seen by the parser, which can differ from the original after expansion. Limits and some generated errors have no source range. `AsmError` implements `Display` and, with the std feature, `std::error::Error`.

The variants distinguish causes worth handling differently: an unknown
mnemonic, invalid operands, an out-of-range immediate, an undefined or
duplicate label, a branch that is out of range or misaligned for its encoding,
a relaxation that did not converge, and an exceeded resource limit. `Multiple`
carries several at once when a single `emit()` produced more than one.

```rust
use asm_kit::{assemble, Arch, AsmError};

match assemble("mov rax, rbx, rcx", Arch::X86_64) {
    Ok(bytes) => println!("{} bytes", bytes.len()),
    Err(AsmError::InvalidOperands { detail, span }) => {
        eprintln!("line {}: {detail}", span.line);
    }
    Err(e) => eprintln!("{e}"),
}
```

## Diagnostic locations

`DiagnosticSession::new(arch, max_lines)` enables original-source reporting. Use `assemble(id, text)` for a single input or the last buffer. It consumes the session. For earlier inputs call `emit(id, text)`. If every buffer is already submitted, call `finish()`. Use strictly increasing `u32` IDs. Repeated or decreasing IDs are rejected before processing. A failed submission consumes its ID once processing starts. Use `reset()` for a new image and ID sequence. The configured origin and resource limits survive reset.

```rust
use asm_kit::{Arch, DiagnosticSession};

let mut session = DiagnosticSession::new(Arch::X86_64, 16);
session.emit(3, "wrongop").unwrap();
let errors = session.assemble(8, "wrongop").unwrap_err();
assert_eq!(errors[0].primary.unwrap().source, 3);
let location = errors[1].primary.unwrap();
assert_eq!(location.source, 8);
let context = location.line_context(8, "wrongop").unwrap();
assert_eq!(&context.line[context.highlight], "wrongop");
```

A failed submission stops the final call immediately. If submission succeeds, the session reports deferred errors from all buffers in order.

For example, after `session.emit(7, "nop\nwrongop")`, the first error from `finish()` displays a message beginning with `source 7:2:1:`. Generated output carries an annotation and may include a related definition. An unmapped error omits the source ID.

For a whole line, use `location.line_context(id, input)`. Its `highlight` byte range is relative to the returned line, which excludes LF or CRLF. For just the token, call `location.excerpt(7, "nop\nwrongop")` on its primary location. The result is `Some("wrongop")` borrowed from the input. Wrong IDs, invalid UTF-8 boundaries, overflow and out-of-bounds ranges return `None`. Keep the exact original buffer with the diagnostic. An ID alone cannot distinguish edits or a later session that reuses it.

Each failure returns a vector of owned diagnostics. Inspect `error` for the category, `primary` for the original location and `related` for a prior label or macro definition. Lines and byte columns start at one. Slice the matching buffer with the zero-based byte offset and byte length. Calculate visual columns separately for tabs or Unicode.

When `generated` is true the range covers the invocation. A missing location means the source is unknown or the budget was exhausted. Never guess a buffer from a bare line number. The session keeps at most `max_lines` output rows and indexes at most the remaining budget of input lines per call. Set zero to keep errors without line mappings. Ordinary `Assembler` calls skip mapping.

## Compile-time macros

`asm-kit-macros` runs the assembler during compilation and emits a constant, so
there is no runtime cost — and no runtime failure mode, because a bad
instruction is a compile error.

```rust
use asm_kit_macros::{asm_array, asm_bytes};

const SHELLCODE: &[u8] = asm_bytes!(x86_64, "xor eax, eax; inc eax; ret");
const NOP: [u8; 1] = asm_array!(x86_64, "nop");

// An optional base address may precede the source.
const AT_ADDR: &[u8] = asm_bytes!(x86_64, 0x400000, "nop; ret");
```

The architecture token is one of `x86`, `x86_64`, `arm`, `thumb`, `aarch64`,
`rv32` or `rv64`. Use `asm_array!` when the length must be known in the type —
it produces `[u8; N]` rather than a slice.

## Feature gates

Each architecture backend is a Cargo feature, so a build only pays for the
targets it uses. See [Configuration](@/docs/configuration.md#cargo-features)
for the full list and the defaults.
