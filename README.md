# asm-kit

A pure Rust assembler for x86, x86-64, ARM, Thumb, AArch64 and RISC-V. Turn assembly text into machine code at runtime or compile time without a system assembler.

[Guide](https://hupe1980.github.io/asm-kit/docs/getting-started/) · [Instruction reference](https://hupe1980.github.io/asm-kit/docs/reference/) · [Rust API](https://docs.rs/asm-kit) · [Changelog](https://github.com/hupe1980/asm-kit/blob/main/CHANGELOG.md)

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

## Configuration

Rust 1.75 or later. For `no_std` with `alloc`, disable default features and select a backend, for example `cargo add asm-kit --no-default-features --features arm`.

### Cargo Features

| Feature | Default | Description |
|:---|:---:|:---|
| `std` | ✅ | Standard library support |
| `x86` | ✅ | x86 (32-bit) backend |
| `x86_64` | ✅ | x86-64 backend |
| `arm` | ✅ | ARM32 + Thumb/Thumb-2 backend |
| `aarch64` | ✅ | AArch64 backend |
| `riscv` | ✅ | RISC-V backend |
| `avx` | ✅ | AVX/AVX2/FMA |
| `avx512` | ✅ | AVX-512/EVEX |
| `neon` | ✅ | AArch64 NEON/AdvSIMD |
| `sve` | ❌ | AArch64 SVE |
| `riscv_f` | ✅ | RISC-V F/D floating-point |
| `riscv_v` | ❌ | RISC-V V vector |
| `serde` | ❌ | Serialize/Deserialize for supported data types |

## License

MIT or Apache-2.0, at your option.
