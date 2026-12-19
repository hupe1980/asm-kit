# asm-kit-macros

Assemble a string literal into a byte slice or fixed-size array during Rust compilation.

```sh
cargo add asm-kit-macros
```

```rust
use asm_kit_macros::{asm_array, asm_bytes};

const BYTES: &[u8] = asm_bytes!(x86_64, "nop");
const ARRAY: [u8; 1] = asm_array!(x86_64, "nop");
assert_eq!(BYTES, &ARRAY);
```

For input read at runtime, use [asm-kit](https://docs.rs/asm-kit).

## Supported Architectures

| Identifier | Architecture |
|------------|-------------|
| `x86` | x86 (32-bit) |
| `x86_64` | x86-64 (64-bit) |
| `arm` | ARM (32-bit) |
| `thumb` | ARM Thumb |
| `aarch64` | AArch64 (ARM 64-bit) |
| `rv32` | RISC-V 32-bit |
| `rv64` | RISC-V 64-bit |

## Error Handling

Assembly errors become compile-time errors at the macro call.

```rust,compile_fail
use asm_kit_macros::asm_bytes;

const BAD: &[u8] = asm_bytes!(x86_64, "invalid_mnemonic");
```

## License

MIT or Apache-2.0, at your option.
