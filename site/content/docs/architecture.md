+++
title = "Architecture"
description = "How asm-kit works inside: the preprocessor, lexer, parser, IR, optimizer, per-architecture encoders and the fragment-based linker."
weight = 4
+++

## Pipeline Overview

```
Source Text
     │
     ▼
┌──────────────┐
│ Preprocessor │  Expands macros, loops, conditionals
└──────┬───────┘  (.macro/.rept/.irp/.if)
       │
       ▼
┌─────────┐
│  Lexer  │  Zero-copy tokenization into Token<'src> with source spans;
└────┬────┘  dialect-aware (`#` = immediate in UAL, comment elsewhere)
     │
     ▼
┌─────────┐
│  Parser  │  Produces intermediate representation (IR)
└────┬─────┘  from token stream using Intel syntax rules
     │
     ▼
┌───────────┐
│ Optimizer │  Peephole optimizations (MOV narrowing, REX elimination,
└─────┬─────┘  AND→TEST) — plus the zero idiom at OptLevel::Aggressive
      │
      ▼
┌──────────┐
│ Encoder  │  Translates IR instructions into machine code
└────┬─────┘  bytes with relocations and relax info
     │
     ▼
┌──────────┐
│  Linker  │  Resolves labels, relaxes branches (Szymanski),
└────┬─────┘  applies relocations, produces final output
     │
     ▼
  Output Bytes + Labels + Applied Relocations
```

## Module Responsibilities

### Preprocessor

The optional diagnostic session indexes original lines during expansion. Ordinary lines keep their byte positions. Generated lines refer to the outer invocation and can carry a related macro definition. The source buffers stay with the caller.

The preprocessor operates on raw source text **before** the lexer. It performs
text-level expansion of macros, loops, and conditional assembly directives.

**Macro definitions** (`.macro` / `.endm`):
- Named parameters with positional substitution (`\param`)
- Default parameter values (`.macro name reg=rax`)
- Variadic parameters (`:vararg`) for collecting remaining arguments
- Unique label generation via `\@` counter
- Recursive expansion with bounded depth (32 levels by default)

**Repeat loops**:
- `.rept count` / `.endr` — repeat body `count` times
- `.irp symbol, value1, value2, ...` / `.endr` — iterate substituting symbol
- `.irpc symbol, string` / `.endr` — iterate over characters
- Nestable across directive types
- Bounded total iterations (100,000) to prevent runaway expansion

**Conditional assembly**:
- `.if expression` / `.else` / `.elseif expression` / `.endif`
- `.ifdef symbol` / `.ifndef symbol`
- `defined(symbol)` function in expressions

**Expression evaluator** (recursive-descent):
- Full C-like operator precedence across 12 levels
- Operators: `||`, `&&`, `|`, `^`, `&`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `<<`, `>>`, `+`, `-`, `*`, `/`, `%`, unary `!`, `-`, `~`
- Numeric literals: decimal, `0x` hex, `0b` binary, `0o` octal, character `'A'`
- Wrapping arithmetic, division-by-zero returns 0

**Design decisions**:
- Text-level processing avoids coupling to the parser grammar
- Expansion is re-entrant: expanded text is re-processed to handle nesting
- Integrated into `Assembler.emit()` — transparent to callers

---

### Lexer

The lexer performs zero-copy tokenization of assembly source text. It produces
a `Vec<Token<'src>>` where each token carries:

- **Kind** — `Ident`, `Number`, `Directive`, `LabelDef`, `Comma`, etc.
- **Text** — `Cow<'src, str>` borrowing directly from the source string (zero
  allocation for identifiers, numbers, directives, and punctuation; only
  string/char literals and numeric labels allocate)
- **Span** — line, column, byte offset, and length for error reporting

**Design decisions**:
- Numbers parsed eagerly and stored as `i128` in the token
- Case-insensitive detection uses `eq_ignore_ascii_case()` (zero allocation)
- Semicolons are statement separators; hash (`#`) starts comments
- Numeric labels (`1:`, `1b`, `1f`) recognized at lexer level
- `#[inline]` on hot helpers: `parse_number_at`, `hex_digit`

---

### Parser

The parser consumes `&[Token<'_>]` and produces `Vec<Statement>`. It handles:

- **Instructions** with prefixes, size hints, and up to 3 operands
- **Memory operands** with full SIB addressing: `[base + index*scale + disp]`  
  (boxed via `Box<MemoryOperand>` to shrink `Operand` enum)
- **Labels** (named and numeric)
- **Directives** (`.byte`, `.word`, `.equ`, `.align`, `.fill`, `.syntax`, etc.)
- **Segment overrides** (`fs:[rax]`, `%fs:0x28(%rax)`)
- **AT&T / GAS syntax** via `parse_with_syntax()`

The parser is a simple recursive-descent parser producing flat IR statements.
`Instruction` fields are fully stack-allocated: `Mnemonic` (inline `[u8; 24]`),
`OperandList` (inline `[Operand; 6]`), `PrefixList` (inline `[Prefix; 4]`) —
reducing allocation for common operands. Owned strings and the token vector can still allocate.

#### Constant Expression Evaluator

| Precedence | Operators | Associativity |
|:----------:|:----------|:-------------:|
| 1 (lowest) | `\|` (bitwise OR) | Left |
| 2 | `^` (bitwise XOR) | Left |
| 3 | `&` (bitwise AND) | Left |
| 4 | `<<`, `>>` (shift) | Left |
| 5 | `+`, `-` (add/sub) | Left |
| 6 | `*`, `/`, `%` (mul/div/mod) | Left |
| 7 | unary `-`, `~` (negate, NOT) | Right |
| 8 (highest) | atoms: numbers, constants, `(expr)` | — |

#### AT&T / GAS Syntax Support

When `Syntax::Att` is active, the parser switches to AT&T operand parsing:

| Feature | AT&T Syntax | Intel Equivalent |
|:--------|:------------|:-----------------|
| Register prefix | `%rax`, `%eax` | `rax`, `eax` |
| Immediate prefix | `$42`, `$0xFF` | `42`, `0xFF` |
| Operand order | `movq $1, %rax` (src, dst) | `mov rax, 1` (dst, src) |
| Memory | `disp(%base, %index, scale)` | `[base + index*scale + disp]` |
| Segment override | `%fs:0x28(%rax)` | `fs:[rax + 0x28]` |
| Mnemonic suffix | `movq`, `addl`, `movb` | Size from operands |
| Indirect | `*%rax`, `*(%rax)` | `rax`, `[rax]` |

**Mnemonic translations**: `movzbl`→`movzx`, `movsbl`→`movsx`, `movslq`→`movsxd`,
`cltq`→`cdqe`, `cqto`→`cqo`, etc.

---

### Optimizer

The peephole optimizer runs after parsing, before encoding. It transforms
individual instructions for shorter machine code.

Levels are separated by *what a transform is allowed to change*, not by how
hard it tries. `OptLevel::Size` — the default — is restricted to transforms
that are **observationally equivalent**, leaving registers, memory and FLAGS
exactly as the original instruction would. That property is what makes it safe
to enable by default: output is shorter, but never behaves differently.

| Pattern | Replacement | Savings | Level |
|:--------|:------------|:--------|:------|
| `mov reg64, small_imm` (0 ≤ imm ≤ u32::MAX) | `mov reg32, imm32` | 7 → 5 bytes | `Size` |
| `and reg64, mask` | `and reg32, mask` | Up to 1 byte for masks in 0..=0x7fff_ffff | `Size` |
| `and reg, reg` (same register) | `test reg, reg` | Same size, except 32-bit writes in long mode stay unchanged | `Size` |
| `mov reg64, 0` / `mov reg32, 0` | `xor reg32, reg32` | 5–7 → 2 bytes | `Aggressive` |

The zero idiom sits at `Aggressive` because `xor` writes FLAGS and `mov` does
not, so applying it unconditionally would corrupt `cmp` / `mov` / `setcc`
sequences.

**Design**: operates on the IR `Instruction`; each optimization is a small
predicate-plus-rewrite function taking `&mut Instruction`, easy to extend.

---

### Encoder

The encoder translates one `Instruction` into machine code bytes.

**x86-64 encoding**:
- REX prefix construction (W, R, X, B bits)
- ModR/M byte encoding for register and memory operands
- SIB byte construction for scaled-index addressing
- Displacement and immediate encoding (8, 16, 32, or 64 bits)
- Relocation records for label references
- Relax info for branch instructions (short/long forms)
- Legacy register encoding (AL/AH, SPL requiring REX)
- Extended registers (R8–R15, XMM8–XMM15)
- 16-bit operand prefix (0x66) and 0x67 address-size override
- LOCK prefix validation, push/pop size validation
- CMOVcc operand size validation
- LOOP/JECXZ/JRCXZ automatic relaxation

**Zero-allocation design**:
- `InstrBytes` stack-allocated `[u8; 32]` replaces per-instruction `Vec<u8>`
- `FragmentBytes::Inline(InstrBytes)` for instructions; `Heap(Vec<u8>)` only for data
- `Operand::Memory(Box<MemoryOperand>)` — boxed to shrink `Operand` from 56 → ~32 bytes
- Lazy listing annotations: zero cost when `enable_listing()` is not called

---

### Unified x86 Dispatch

The x86 module covers **~725 mnemonics** across these encoding classes:

| Class | Examples |
|:------|:---------|
| Fixed encoding (85) | Zero-operand instructions via const sorted table + binary search |
| ALU class (8) | `ADD`/`OR`/`ADC`/`SBB`/`AND`/`SUB`/`XOR`/`CMP` |
| Unary class | `NOT`/`NEG`/`MUL`/`DIV`/`IDIV` |
| Shift class | `SHL`/`SHR`/`SAR`/`ROL`/`ROR`/`RCL`/`RCR` |
| Condition-code class | All 16 conditions → `Jcc`, `SETcc`, `CMOVcc` |
| SSE/SSE2/SSE3/SSSE3/SSE4 | 100+ SIMD instructions |
| AVX/AVX2 (VEX) | 300+ instructions with FMA3, permutes, broadcasts |
| AVX-512 (EVEX) | 120+ instructions with ZMM0-ZMM31 |
| BMI1/BMI2, ADX, TSX | Specialized extensions |

---

### ARM32 Encoder

Key features:
- All 16 data processing opcodes with barrel shifter
- Load/store with immediate offset, register offset, pre/post-index
- Block transfer (PUSH/POP/LDM/STM with addressing modes)
- MOVW/MOVT fallback for large immediates
- Bitfield operations (BFC/BFI/SBFX/UBFX)
- Literal pools with ±4,092 byte range

---

### Thumb / Thumb-2 Encoder

Shares `arm.rs` with ARM32 encoder:
- 16-bit and 32-bit instruction encoding
- IT block generation with T/E mask
- Branch relaxation: narrow (2B) ↔ wide (4B)
- `.thumb`/`.arm` mode switching, `.thumb_func` LSB

---

### AArch64 Encoder

Key features:
- Bitmask immediate encoding (N:immr:imms scheme)
- Conditional select and compare instructions
- LSE atomics with ordering variants
- NEON/AdvSIMD vector instructions with arrangement parsing
- Literal pool support with deduplication
- Branch relaxation for B.cond, CBZ/CBNZ, TBZ/TBNZ, ADR

---

### RISC-V Encoder

Key features:
- Full RV32I/RV64I base ISA + M, A, F, D extensions
- C extension (16-bit compressed) with all 9 formats
- 64-bit `li` decomposition for large constants
- Auto-narrowing via `.option rvc`/`.option norvc`
- Branch relaxation: B-type → inverted-B + JAL
- ~50 named CSRs, privileged instructions

---

### Linker

The linker collects encoded fragments and resolves references:

**Fragment model**:
- `Fragment::Fixed` — fixed-size data
- `Fragment::Align` — dynamic alignment padding (multi-byte NOP for x86)
- `Fragment::Relaxable` — branches with short/long forms
- `Fragment::Org` — advance location counter

**Szymanski's branch relaxation**:
1. All relaxable branches start as short form
2. Each iteration checks displacements
3. Out-of-range branches promoted to long form
4. Growth is monotonic — once promoted, never shrinks
5. Return an error if layout has not converged after 100 iterations

### Relocation inventory

The all-feature build exposes 23 kinds. A build with fewer backends exposes a subset.

| Backend | Kinds |
|---|---|
| Common | `Absolute`, `X86Relative` |
| ARM32 | `ArmBranch24`, `ArmLdrLit`, `ArmAdr` |
| Thumb | `ThumbBranch8`, `ThumbBranch11`, `ThumbBl`, `ThumbBranchW`, `ThumbCondBranchW`, `ThumbLdrLit8` |
| AArch64 | `Aarch64Jump26`, `Aarch64Branch19`, `Aarch64Branch14`, `Aarch64LdrLit19`, `Aarch64Adr21`, `Aarch64Adrp`, `Aarch64AdrpAddPair` |
| RISC-V | `RvJal20`, `RvBranch12`, `RvAuipc20`, `RvCBranch8`, `RvCJump11` |

Thumb function symbols carry the interworking bit. Listings place labels at their physical byte offsets. Layout fails if the exclusive end of the image cannot fit in a 64-bit address.
