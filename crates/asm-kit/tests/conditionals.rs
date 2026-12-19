#![cfg(all(feature = "x86_64", not(target_arch = "wasm32")))]
use asm_kit::{Arch, AsmError, DiagnosticSession, Preprocessor};

#[test]
fn first_match() {
    let mut p = Preprocessor::new();
    let input = ".if 0\n".to_owned()
        + &".elseif 0\n".repeat(16000)
        + ".elseif 1\nchosen\n.else\nother\n.endif";
    assert_eq!(p.process(&input).unwrap(), "chosen\n");
    assert_eq!(p.process(".if 1\n.elseif 1\nother\n.endif").unwrap(), "");
    assert_eq!(
        p.process(".if 1\n.if 0\na\n.else\nb\n.endif\n.endif")
            .unwrap(),
        "b\n"
    );
}

#[test]
fn depth_recovers() {
    let mut p = Preprocessor::new();
    p.set_max_recursion_depth(2);
    assert!(matches!(
        p.process(".if 1\n.if 1\nx\n.endif\n.endif"),
        Err(AsmError::ResourceLimitExceeded { .. })
    ));
    assert_eq!(p.process(".if 1\nx\n.endif").unwrap(), "x\n");
}

#[test]
fn invalid_alternative() {
    for bad in [".else", ".elseif 1", ".elseif"] {
        let input = format!(".if 1\r\n.if 0\r\n.else\r\n  {bad}\r\n.endif\r\n.endif");
        for budget in [0, 32] {
            let error = DiagnosticSession::new(Arch::X86_64, budget)
                .emit(9, &input)
                .unwrap_err()
                .remove(0);
            assert!(matches!(error.error, AsmError::Syntax { .. }));
            if budget == 0 {
                assert!(error.primary.is_none());
            } else {
                let loc = error.primary.unwrap();
                assert_eq!((loc.source, loc.span.line), (9, 4));
                assert_eq!(loc.excerpt(9, &input).unwrap().trim(), bad);
            }
        }
    }
}

#[test]
fn missing_operand() {
    for bad in [".if", ".ifdef", ".ifndef", ".if 0\n.elseif"] {
        assert!(Preprocessor::new()
            .process(&format!("{bad}\n.endif"))
            .is_err());
    }
}
