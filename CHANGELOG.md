# Changelog

This history covers the runtime and macro crates together. Dates follow the repository tags. Versions through the `v0.2.0` tag used the names `asm-rs` and `asm-rs-macros`. The registry also contains a later 0.2.0 publication under the new names.

## [Unreleased]

## [0.3.0] - 2026-12-19

### Added

- `DiagnosticSession` tracks original source IDs and byte ranges across submissions and macro expansion. Use `assemble` for the final input or call `emit` and `finish` separately.
- `Diagnostic` reports the original location and related definition when available. `Location::excerpt` borrows the matching range from the original input. `Location::line_context` returns the line and a highlight range.
- `AssemblyResult::write_listing` appends to a `core::fmt::Write` destination and reports write failures. The existing `listing()` method still returns an owned string.

### Changed

- **Upgrade both crates together.** The macros now require the exact matching runtime version and report errors against the original assembly input.
- Missing locations display as `<unknown>`. Range and alignment messages now say “target” because the same errors also apply to literals.
- Listings show Thumb functions at their physical byte positions. Symbol lookups retain the interworking bit. Serialized results now include tagged label indices. Reassemble older inputs to recover this distinction.
- Conditional assembly selects the first matching arm in a single scan. Missing conditions and alternatives after `.else` are errors. Malformed directives highlight the offending line.
- Listing generation borrows label names and reuses source annotations. The lexer reserves space for the final separator on newline-terminated inputs.

### Fixed

- Corrected two x86-64 `AND` optimizations that could change the sign flag or preserve upper register bits that should have been cleared.
- Fixed A32 `ADR` relocation fields and Thumb branch width selection at range boundaries. Recheck byte snapshots and subsequent label addresses.
- In-range, misaligned Thumb literal references now return `MisalignedBranchTarget`. Images with an unrepresentable exclusive end return an error before final allocation.
- Invalid string escapes and non-UTF-8 string data now produce errors. Use `.byte` for raw data. Unicode diagnostic ranges retain complete characters.
- Corrected API examples that failed to compile as standalone Rust programs.

### Verification and tooling

- Added independent LLVM fixtures for all 23 relocation kinds, plus checks for alignment, width changes, aliases and listing positions.
- Added replayable benchmark controls for repeated submissions and source mapping. See the [measurement guide](https://github.com/hupe1980/asm-kit/blob/v0.3.0/PERFORMANCE.md) for interpretation and limitations.
- Added executable README and website examples, packaged consumer checks and a two-crate release dry run in a fresh target directory.

## [0.2.1] - 2026-11-22

- Renamed the workspace crates to `asm-kit` and `asm-kit-macros`. Rust imports use `asm_kit` and `asm_kit_macros`.
- Switched crates.io publication to trusted publishing, fixed rustdoc links and expanded register and operand lookup tests.

## [0.2.0] - 2026-08-08

- Added the documentation site and independent relocation checks.
- Added `ResourceLimits::max_expanded_bytes` and preserved configured limits across resets.
- Added `MisalignedBranchTarget` and exposed `ShiftAmount` and `ShiftOp` in the public API.

## [0.1.1] - 2026-02-15

- Updated the macro crate’s runtime dependency to 0.1.1 and revised the documentation.

## [0.1.0] - 2026-02-15

- Introduced the pure Rust multi-architecture runtime, compile-time macros, `no_std` support with `alloc`, and fuzz tests.

[Unreleased]: https://github.com/hupe1980/asm-kit/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/hupe1980/asm-kit/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/hupe1980/asm-kit/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/hupe1980/asm-kit/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/hupe1980/asm-kit/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/hupe1980/asm-kit/releases/tag/v0.1.0
