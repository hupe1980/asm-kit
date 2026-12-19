//! Evidence refers to specific checks, never every form in a family.
#![cfg(all(
    feature = "arm",
    feature = "aarch64",
    feature = "riscv",
    feature = "x86_64",
    not(target_arch = "wasm32")
))]
use asm_kit::RelocKind::{self, *};

use asm_kit::{Arch, Assembler};

macro_rules! catalog {
    ($($kind:ident,)+) => {
        const KINDS: &[RelocKind] = &[$($kind,)+];
        // An added variant must make this match fail until classified.
        fn name(kind: RelocKind) -> &'static str {
            match kind { $($kind => stringify!($kind),)+ }
        }
    };
}

catalog! {
    X86Relative,
    Absolute,
    ArmBranch24,
    ArmLdrLit,
    ArmAdr,
    ThumbBranch8,
    ThumbBranch11,
    ThumbBl,
    ThumbBranchW,
    ThumbCondBranchW,
    ThumbLdrLit8,
    Aarch64Jump26,
    Aarch64Branch19,
    Aarch64Branch14,
    Aarch64LdrLit19,
    Aarch64Adr21,
    Aarch64Adrp,
    Aarch64AdrpAddPair,
    RvJal20,
    RvBranch12,
    RvAuipc20,
    RvCBranch8,
    RvCJump11,
}

fn complete(rows: &[RelocKind]) -> bool {
    rows.len() == KINDS.len()
        && KINDS
            .iter()
            .all(|kind| rows.iter().filter(|r| *r == kind).count() == 1)
}

#[test]
fn rejects_missing_rows() {
    assert!(complete(KINDS));
    for i in 0..KINDS.len() {
        let mut rows = KINDS.to_vec();
        rows[i] = rows[(i + 1) % KINDS.len()];
        assert!(!complete(&rows));
        rows.remove(i);
        assert!(!complete(&rows));
    }
}

// kind | architecture | target | source | LLVM equivalent (= means same) | bytes
const CASES: &str = include_str!("layout_cases.txt");

fn assemble(row: &str) -> (RelocKind, Vec<u8>, Vec<u8>) {
    let fields = row.split('|').collect::<Vec<_>>();
    let [kind, arch, address, source, _, hex] = fields[..] else {
        panic!("{row}")
    };
    let arch = match arch {
        "X86_64" => Arch::X86_64,
        "Arm" => Arch::Arm,
        "Thumb" => Arch::Thumb,
        "Aarch64" => Arch::Aarch64,
        "Rv64" => Arch::Rv64,
        _ => panic!("{row}"),
    };
    let mut asm = Assembler::new(arch);
    asm.define_external("target", address.parse().unwrap());
    asm.emit(source).unwrap_or_else(|e| panic!("{kind} {e}"));
    let result = asm.finish().unwrap_or_else(|e| panic!("{kind} {e}"));
    let [applied] = result.relocations() else {
        panic!("{kind} {:?}", result.relocations())
    };
    assert_eq!(name(applied.kind), kind);
    assert_eq!(applied.label, "target");
    let expected = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect::<Vec<_>>();
    (applied.kind, result.into_bytes(), expected)
}

#[test]
fn inventory() {
    let rows = CASES
        .lines()
        .map(|row| {
            let (kind, actual, expected) = assemble(row);
            assert_eq!(actual, expected, "LLVM mismatch for {row}");
            kind
        })
        .collect::<Vec<_>>();
    assert!(complete(&rows));
}

#[test]
fn reject_corrupt_reference() {
    for row in CASES.lines() {
        let (_, actual, mut expected) = assemble(row);
        for index in 0..expected.len() {
            expected[index] ^= 1;
            assert_ne!(actual, expected, "{row}");
            expected[index] ^= 1;
        }
    }
}
