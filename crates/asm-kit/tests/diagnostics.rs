#![cfg(feature = "x86_64")]
use asm_kit::{Arch, AsmError, DiagnosticSession, Span};

#[test]
fn original_range() {
    for source in [
        "nop\nwrongop",
        ".rept 2\nnop\n.endr\nwrongop",
        ".rept 2\nnop\n.endr\n.if 1\nwrongop\n.endif",
        ".rept 2\r\nnop\r\n.endr\r\nwrongop",
        "// café\nwrongop",
    ] {
        let mut session = DiagnosticSession::new(Arch::X86_64, 64);
        session.emit(42, source).unwrap();
        let err = session.finish().unwrap_err().remove(0);
        let location = err.primary.unwrap();
        assert_eq!(location.source, 42);
        let pos = source.find("wrongop").unwrap();
        assert_eq!(
            location.span,
            Span::new(source[..pos].lines().count() as u32 + 1, 1, pos, 7)
        );
    }
}

#[test]
fn nested_invocation() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 64);
    session
        .emit(
            1,
            ".macro inner\nwrongop\n.endm\n.macro outer\ninner\n.endm",
        )
        .unwrap();
    session.emit(2, "outer").unwrap();
    let err = session.finish().unwrap_err().remove(0);
    let primary = err.primary.unwrap();
    assert!(primary.generated);
    assert_eq!((primary.source, primary.span.line), (2, 1));
    let def = err.related.unwrap();
    assert_eq!((def.source, def.span.line), (1, 1));
}

#[test]
fn zero_budget() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 0);
    session.emit(1, "wrongop").unwrap();
    let err = session.finish().unwrap_err().remove(0);
    assert!(matches!(err.error, AsmError::UnknownMnemonic { .. }));
    assert!(err.primary.is_none());
}

#[test]
fn reset_and_duplicate() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 10);
    session.emit(10, "x:").unwrap();
    assert!(session.emit(10, "wrongop").is_err());
    let err = session.emit(20, "x:").unwrap_err().remove(0);
    assert_eq!(err.primary.unwrap().source, 20);
    assert_eq!(err.related.unwrap().source, 10);
    session.reset();
    session.emit(10, "x:").unwrap();
    session.emit(20, "wrongop").unwrap();
    let err = session.finish().unwrap_err().remove(0);
    assert_eq!(err.primary.unwrap().source, 20);
}

#[test]
fn deferred_across_chunks() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 10);
    session.emit(1, "wrongop").unwrap();
    session.emit(2, "wrongop").unwrap();
    let errors = session.finish().unwrap_err();
    assert_eq!(
        errors
            .iter()
            .map(|d| d.primary.unwrap().source)
            .collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn utf8_error_has_complete_character() {
    let source = ".rept 1\nnop\n.endr\n  λ";
    let mut session = DiagnosticSession::new(Arch::X86_64, 32);
    let err = session.emit(1, source).unwrap_err().remove(0);
    let span = err.primary.unwrap().span;
    assert_eq!(source.get(span.offset..span.offset + span.len), Some("λ"));
    assert!(err.error.to_string().contains('λ'));
}

#[test]
fn conditional_else_and_deferred_label() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 32);
    session
        .emit(7, ".if 0\nnop\n.else\n  .quad missing\n.endif")
        .unwrap();
    let err = session.finish().unwrap_err().remove(0);
    assert_eq!(err.primary.unwrap().span.line, 4);
    assert!(matches!(err.error, AsmError::UndefinedLabel { .. }));
}

#[test]
fn mapping_limit_never_reuses_previous_buffer() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 1);
    session.emit(1, "nop").unwrap();
    session.emit(2, "wrongop").unwrap();
    assert!(session.finish().unwrap_err()[0].primary.is_none());
}

#[test]
fn bad_directive_and_reset_limits() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 8);
    let err = session.emit(1, "nop\n.if 1").unwrap_err().remove(0);
    assert_eq!(err.primary.unwrap().span.line, 2);
    session.limits(asm_kit::ResourceLimits {
        max_source_bytes: 1,
        ..Default::default()
    });
    session.reset();
    let err = session.emit(1, "nop").unwrap_err().remove(0);
    assert!(matches!(err.error, AsmError::ResourceLimitExceeded { .. }));
    assert!(err.primary.is_none());
}

#[test]
fn malformed_literals_have_sliceable_ranges() {
    for source in [
        r#".ascii "\λ""#,
        r#".ascii "\x狼""#,
        ".byte 'λ'",
        r".byte '\λ'",
    ] {
        let mut session = DiagnosticSession::new(Arch::X86_64, 10);
        let err = session.emit(1, source).unwrap_err().remove(0);
        let span = err.primary.unwrap().span;
        assert!(
            source.get(span.offset..span.offset + span.len).is_some(),
            "{source} {span:?}"
        );
    }
}

#[test]
fn invalid_escape_never_silently_emits_empty_text() {
    for source in [r#".ascii "\xff""#, r#".ascii "\x""#] {
        assert!(matches!(
            asm_kit::assemble(source, Arch::X86_64),
            Err(AsmError::Syntax { .. })
        ));
    }
}

#[test]
fn display_deferred_and_generated() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 32);
    session.emit(3, ".macro report\nwrongop\n.endm").unwrap();
    session.emit(8, "nop\nreport").unwrap();
    let err = session.finish().unwrap_err().remove(0);
    let text = err.to_string();
    assert!(text.starts_with("source 8:2:1: unknown mnemonic"), "{text}");
    assert!(text.contains("generated"), "{text}");
    assert!(text.contains("source 3:1:1"), "{text}");
}

#[test]
fn display_without_origin() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 0);
    session.emit(9, "wrongop").unwrap();
    let err = session.finish().unwrap_err().remove(0);
    assert_eq!(err.to_string(), err.error.to_string());
    assert!(err.to_string().starts_with("<unknown>"));
}

#[test]
fn checked_excerpt() {
    let mut loc = asm_kit::Location {
        source: 3,
        span: Span::new(1, 2, 1, 2),
        generated: false,
    };
    assert_eq!(loc.excerpt(3, "aλ"), Some("λ"));
    assert_eq!(loc.excerpt(4, "abc"), None);
    for (offset, len) in [(1, 1), (2, 1), (4, 1), (usize::MAX, 1), (1, usize::MAX)] {
        loc.span = Span::new(1, 2, offset, len);
        assert_eq!(loc.excerpt(3, "aλ"), None);
    }
}

#[test]
fn final_submission() {
    let session = || DiagnosticSession::new(Arch::X86_64, 8);
    assert_eq!(session().assemble(3, "nop").unwrap().bytes(), [0x90]);
    for source in ["λ", "wrongop"] {
        let errors = session().assemble(3, source).unwrap_err();
        assert_eq!(errors[0].primary.unwrap().excerpt(3, source), Some(source));
    }
    let errors = DiagnosticSession::new(Arch::X86_64, 0)
        .assemble(7, "wrongop")
        .unwrap_err();
    assert!(matches!(errors[0].error, AsmError::UnknownMnemonic { .. }));
    assert!(errors[0].primary.is_none());
}

#[test]
fn final_after_emit() {
    let mut session = DiagnosticSession::new(Arch::X86_64, 16);
    session.emit(3, "wrongop").unwrap();
    let errors = session.assemble(8, "wrongop").unwrap_err();
    assert_eq!(
        errors
            .iter()
            .map(|d| d.primary.unwrap().source)
            .collect::<Vec<_>>(),
        [3, 8]
    );
    let mut session = DiagnosticSession::new(Arch::X86_64, 16);
    session.emit(3, "start:").unwrap();
    assert!(session.assemble(3, "nop").is_err());
    let mut session = DiagnosticSession::new(Arch::X86_64, 16);
    session.base_address(42).emit(3, "start:").unwrap();
    session.reset();
    let result = session.assemble(3, "start:").unwrap();
    assert_eq!(result.label_address("start"), Some(42));
}

#[test]
fn full_directive() {
    let input = "nop\r\n  .if 1";
    let err = DiagnosticSession::new(Arch::X86_64, 8)
        .emit(5, input)
        .unwrap_err()
        .remove(0);
    assert_eq!(err.primary.unwrap().excerpt(5, input), Some("  .if 1"));
}

#[test]
fn checked_context() {
    let source = "head\r\n\tλ xyz\r\nlast";
    let mut loc = asm_kit::Location {
        source: 9,
        span: Span::new(2, 2, 7, 2),
        generated: false,
    };
    let context = loc.line_context(9, source).unwrap();
    assert_eq!(context.line, "\tλ xyz");
    assert_eq!(&context.line[context.highlight], "λ");
    assert!(loc.line_context(10, source).is_none());
    for (col, offset, len) in [
        (2, 7, 1),
        (3, 8, 1),
        (1, 7, 1),
        (2, 7, 9),
        (0, 7, 1),
        (1, usize::MAX, 1),
        (2, 7, usize::MAX),
    ] {
        loc.span = Span::new(2, col, offset, len);
        assert!(loc.line_context(9, source).is_none());
    }
    loc.span = Span::new(2, 8, 13, 0);
    assert_eq!(loc.line_context(9, source).unwrap().highlight, 7..7);
}

#[test]
fn invocation_context() {
    let input = ".macro problem\nwrongop\n.endm\n  problem";
    let errors = DiagnosticSession::new(Arch::X86_64, 8)
        .assemble(6, input)
        .unwrap_err();
    let loc = errors[0].primary.unwrap();
    let ctx = loc.line_context(6, input).unwrap();
    assert!(loc.generated);
    assert_eq!(&ctx.line[ctx.highlight], "  problem");
    assert!(DiagnosticSession::new(Arch::X86_64, 0)
        .emit(6, ".if 1")
        .unwrap_err()[0]
        .primary
        .is_none());
}
