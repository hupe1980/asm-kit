use asm_kit::{assemble, Arch, Assembler, DiagnosticSession};

const INPUT: &str = "nop\nnop\nnop\nnop";

#[derive(Clone, Copy)]
pub enum Case {
    Oneshot,
    Single,
    Split,
    Presplit,
    Origin,
    Mapped,
}

pub const CASES: [(&str, Case); 5] = [
    ("oneshot", Case::Oneshot),
    ("builder_single", Case::Single),
    ("builder_split", Case::Split),
    ("builder_origin", Case::Origin),
    ("mapped", Case::Mapped),
];

const LINES: [&str; 4] = ["nop\n", "nop\n", "nop\n", "nop"];

pub const SPLIT_CASES: [(&str, Case); 3] = [
    ("builder_single", Case::Single),
    ("builder_presplit", Case::Presplit),
    ("builder_split", Case::Split),
];

pub fn validate_split() {
    assert_eq!(LINES.concat(), INPUT);
    assert!(INPUT.split_inclusive('\n').eq(LINES));
}

pub fn run(case: Case) -> Vec<u8> {
    let source = std::hint::black_box(INPUT);
    match case {
        Case::Oneshot => assemble(source, Arch::X86_64).unwrap(),
        Case::Mapped => DiagnosticSession::new(Arch::X86_64, 32)
            .assemble(1, source)
            .unwrap()
            .into_bytes(),
        Case::Single | Case::Origin | Case::Split | Case::Presplit => {
            let mut asm = Assembler::new(Arch::X86_64);
            if matches!(case, Case::Origin) {
                asm.base_address(4096);
            }
            if matches!(case, Case::Presplit) {
                for line in std::hint::black_box(&LINES) {
                    asm.emit(line).unwrap();
                }
            } else if matches!(case, Case::Split) {
                for line in source.split_inclusive('\n') {
                    asm.emit(line).unwrap();
                }
            } else {
                asm.emit(source).unwrap();
            }
            asm.finish().unwrap().into_bytes()
        }
    }
}

pub fn validate(output: &[u8]) {
    assert_eq!(output, [0x90; 4], "incomparable benchmark output");
}
