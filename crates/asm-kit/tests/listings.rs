#![cfg(all(feature = "x86_64", not(target_arch = "wasm32")))]

use asm_kit::{Arch, Assembler};
use std::fmt;

#[cfg(feature = "arm")]
#[test]
fn tagged_position() {
    let mut asm = Assembler::new(Arch::Thumb);
    asm.emit(".thumb_func\nf:\nnop\n.byte 1\nodd:").unwrap();
    let result = asm.finish().unwrap();
    assert_eq!(result.label_address("f"), Some(1));
    assert_eq!(result.label_address("odd"), Some(3));
    let listing = result.listing();
    assert!(
        listing.starts_with("00000000                  f:\n"),
        "{listing}"
    );
    assert!(listing.ends_with("00000003                  odd:\n"));
    #[cfg(feature = "serde")]
    {
        let saved = serde_json::to_string(&result).unwrap();
        let copy: asm_kit::AssemblyResult = serde_json::from_str(&saved).unwrap();
        assert_eq!(copy.listing(), listing);
    }
}

#[test]
fn padded_width_changes() {
    for base in [0u64, 4099] {
        for (size, width) in [(16usize, 2usize), (144, 5)] {
            let end = (base + width as u64 + size as u64).next_multiple_of(16);
            for annotated in [false, true] {
                let mut asm = Assembler::new(Arch::X86_64);
                asm.base_address(base);
                if annotated {
                    asm.enable_listing();
                }
                asm.emit("jmp end").unwrap();
                asm.db(&vec![7; size]).unwrap();
                asm.align_with_fill(16, 0xee);
                asm.emit("end:\nalias:\n.byte 9").unwrap();
                let result = asm.finish().unwrap();
                let n = (end - base) as usize;
                assert_eq!(result.bytes().len(), n + 1);
                assert_eq!(result.relocations()[0].size as usize, width - 1);
                assert_eq!(
                    &result.bytes()[1..width],
                    &(n - width).to_le_bytes()[..width - 1]
                );
                assert_eq!(&result.bytes()[width..width + size], vec![7; size]);
                assert!(result.bytes()[width + size..n].iter().all(|&b| b == 0xee));
                assert_eq!(result.bytes()[n], 9);
                let text = result.listing();
                for label in ["alias", "end"] {
                    assert_eq!(result.label_address(label), Some(end));
                    assert!(text.contains(&format!("{end:08X}                  {label}:")));
                }
                assert!(text.contains(&format!("{end:08X}  09")));
                assert_eq!(text.contains("jmp end"), annotated);
            }
        }
    }
}

#[test]
fn rejects_partial_write() {
    struct Reject(usize);
    impl fmt::Write for Reject {
        fn write_str(&mut self, _: &str) -> fmt::Result {
            self.0 += 1;
            if self.0 >= 2 {
                Err(fmt::Error)
            } else {
                Ok(())
            }
        }
    }
    let mut asm = Assembler::new(Arch::X86_64);
    asm.emit("nop\nnop").unwrap();
    let mut sink = Reject(0);
    assert!(asm.finish().unwrap().write_listing(&mut sink).is_err());
    assert_eq!(sink.0, 2);
}

#[test]
fn exact_rows() {
    let mut asm = Assembler::new(Arch::X86_64);
    asm.emit("z:\na:").unwrap();
    assert_eq!(
        asm.finish().unwrap().listing(),
        "00000000                  a:\n00000000                  z:\n"
    );
    let mut asm = Assembler::new(Arch::X86_64);
    asm.enable_listing().db(&[0x11; 9]).unwrap();
    asm.emit("nop\nend:").unwrap();
    let result = asm.finish().unwrap();
    let expected = concat!(
        "00000000  1111111111111111\n",
        "00000008  11              \n",
        "00000009  90                nop\n",
        "0000000A                  end:\n"
    );
    let mut buffer = String::from("header\n");
    result.write_listing(&mut buffer).unwrap();
    assert_eq!(buffer, format!("header\n{expected}"));
    assert_eq!(result.listing(), expected);
}

#[test]
fn shared_annotation_and_high_origin() {
    let mut asm = Assembler::new(Arch::X86_64);
    asm.base_address(u64::MAX - 3).enable_listing();
    asm.emit(".align 4\nnop").unwrap();
    let result = asm.finish().unwrap();
    assert_eq!(
        result.listing(),
        "FFFFFFFFFFFFFFFC  90                nop\n"
    );
    #[cfg(feature = "serde")]
    {
        let mut saved = serde_json::to_value(result).unwrap();
        saved["base_address"] = serde_json::json!(u64::MAX);
        let invalid: asm_kit::AssemblyResult = serde_json::from_value(saved).unwrap();
        let mut text = String::new();
        assert!(invalid.write_listing(&mut text).is_err());
        assert!(text.is_empty());
        assert_eq!(invalid.listing(), "<invalid listing>");
    }
}
