+++
title = "Getting started with Rust assembly"
description = "Convert assembly text to bytes, print a listing and highlight a source error in Rust."
weight = 1
+++

## Installation

```sh
cargo add asm-kit
```

## Assemble a string

```rust
use asm_kit::{assemble, Arch};

let bytes = assemble("nop", Arch::X86_64).unwrap();
assert_eq!(bytes, [0x90]);
```

## Build a listing

Use `Assembler` for multiple inputs, labels or a custom base address. Enable source annotations before the first `emit`.

```rust
use asm_kit::{Arch, Assembler};

let mut asm = Assembler::new(Arch::X86_64);
asm.enable_listing().emit("entry:\nnop").unwrap();
let result = asm.finish().unwrap();
let mut buffer = String::new();
result.write_listing(&mut buffer).unwrap();
assert_eq!(buffer, result.listing());
```

## Find the original line

```rust
use asm_kit::{Arch, DiagnosticSession};

let input = "nop\n  wrongop";
let session = DiagnosticSession::new(Arch::X86_64, 8);
let errors = session.assemble(7, input).unwrap_err();
let location = errors[0].primary.unwrap();
let context = location.line_context(7, input).unwrap();
assert_eq!(&context.line[context.highlight], "wrongop");
```

Here `7` identifies the input and `8` limits the number of mapped lines. Keep each original buffer. Handle missing locations when the mapping budget runs out.

## Assemble at compile time

For a fixed string, run `cargo add asm-kit-macros` and use a macro.

```rust
use asm_kit_macros::asm_bytes;

const NOP: &[u8] = asm_bytes!(x86_64, "nop");
assert_eq!(NOP, &[0x90]);
```

For several inputs, call `emit` with increasing source IDs and `assemble` for the last buffer. See [diagnostic locations](@/docs/api-reference.md#diagnostic-locations).

For `no_std`, provide an allocator and [select a backend](@/docs/configuration.md#cargo-features).
