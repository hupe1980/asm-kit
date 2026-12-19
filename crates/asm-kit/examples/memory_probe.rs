//! Single process sample for scripts/measure-memory.sh.
fn main() {
    let mut args = std::env::args().skip(1);
    let shape = args.next().expect("expected control, comments or blank");
    if shape == "control" {
        println!("control,0,0,0");
        return;
    }
    let n: usize = args.next().expect("expected line count").parse().unwrap();
    assert!(matches!(n, 1 | 100 | 1000));
    let line = match shape.as_str() {
        "comments" => "// sample comment\n",
        "blank" => "\n",
        _ => panic!("unknown shape"),
    };
    let source = line.repeat(n) + "nop";
    let result = asm_kit::assemble(&source, asm_kit::Arch::X86_64).unwrap();
    assert_eq!(result, [0x90]);
    println!("{shape},{n},{},{}", source.len(), result.len());
}
