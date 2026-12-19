# Measuring asm-kit

Use the measurements to choose an API for a specific workload. The one-shot function uses a builder internally. Splitting a submission adds work at the preprocessing, lexing and parsing boundaries. A comparison that changes both the interface and the number of submissions cannot isolate either cost.

## Reproduce the comparison

```sh
cargo test --locked -p asm-kit --test benchmark_controls
cargo bench --locked -p asm-kit --bench throughput -- api_comparison
python3 scripts/benchmark-controls.py target/repeatability
python3 scripts/benchmark-controls.py --replay target/repeatability
scripts/measure-memory.sh
```

Choose a new output directory for each repeatability run. The script runs the same release binary six times. It keeps the environment, binary hash, raw Criterion reports and three pairs of middle estimates in nanoseconds. Movement above 5% in either direction warrants investigation. This threshold is a review convention. A repeatability test cannot establish a speedup.

| Compare | Fixed | Changed |
|---|---|---|
| oneshot and builder_single | One submission, same text and origin | API |
| builder_single and builder_split | Identical combined input and origin | One call or four including caller-side splitting |
| builder_single and builder_origin | One call and identical output | Origin zero or 4096 |
| builder_single and mapped | One call, origin zero and identical output | Diagnostic session with a 32-line mapping budget |

Replay reads `1A.log` through `3B.log` without building, timing or changing files. Each row gives the pair, workload, A and B estimates in nanoseconds, relative change and verdict. Expect 15 comparisons for full runs, nine for focused split runs or 12 for historical four-case reports. Inconsistent workloads, duplicate records and malformed intervals stop analysis. A flagged pair makes the result inconclusive.

Keep `environment.json` with the reports. Replay validates its submission counts and required workloads when present. Without metadata, replay can check agreement across files but cannot distinguish a historical run from six reports missing the same workload.

For release review, install the `thumbv7em-none-eabihf` target and run `scripts/check-recipes.sh --packaged`. Cargo packages and verifies both crates in a temporary directory. Fresh desktop and embedded consumers then use the unpacked sources. The desktop manifest patches the macro dependency to the packaged runtime. Expect identical macro and runtime output, an error on assembly line four for the negative example and a Thumb build without the standard library.

All five full-suite cases consume the same 15 bytes of source and return an owned four-byte vector. The harness checks every result before timing. A negative test confirms that mismatched output fails the check. Input throughput elsewhere in the suite measures source bytes per second. It says nothing about output size or instruction count on a different input.

## Isolate split submissions

```sh
python3 scripts/benchmark-controls.py --split target/split
python3 scripts/benchmark-controls.py --replay target/split
```

Compare `builder_single` with `builder_presplit` to investigate repeated calls using four prepared slices. Compare `builder_presplit` with `builder_split` to include finding line boundaries during timing. Both preserve the same separators. The harness verifies that the prepared slices match the split iterator and that each path produces the same four bytes. Iteration and compiler effects are part of these measurements. The paired percentages measure repeatability within each case.

For a short newline-terminated submission the lexer reserves a slot for the final separator alongside the end token. The initial estimate stays capped at 65,536 tokens. This cap applies to preallocation only.

## Listing output

Run `cargo bench --locked -p asm-kit --bench throughput -- listing` to compare a fresh string with a cleared, reusable string. Both render the same 256 labeled instructions with source annotations. The harness checks all 512 lines and output equality before timing. Assembly is excluded. Throughput counts rendered text bytes. Use a buffered writer when the destination is expensive to update.

## Comparing revisions

Use the same compiler, target, flags, feature set, power settings and fixture versions. Record hardware, background load and the exact revisions. Alternate baseline and candidate order over at least three pairs. Report the intervals, retain outliers and mark unstable controls or conflicting directions inconclusive. Use quick mode only to check that the harness works.

The previous timing table used a different toolchain and a comparison with unequal result handling. The replacement controls showed large variation even with an unchanged executable. No ranking or speedup is claimed.

## Memory

The shell script starts a fresh process for each sample. It reports peak resident bytes using macOS time or GNU time on Linux. An empty-process control captures startup cost. The six other samples keep output at one byte while varying comment or blank-line count. Unsupported platforms report unavailable counters. RSS includes runtime and allocator overhead. It is not a live heap measurement.

The parser processes statements incrementally, but the lexer collects tokens for a submission. Expanded source, symbols, fragments, optional annotations and source maps also consume space. Set input, expansion and output limits independently. The final image size alone cannot predict peak memory.
