#![cfg(all(feature = "x86_64", not(target_arch = "wasm32")))]
#[path = "../benches/support/mod.rs"]
mod support;

#[test]
fn matched_outputs() {
    for (_, case) in support::CASES {
        support::validate(&support::run(case));
    }
}

#[test]
#[should_panic(expected = "incomparable benchmark output")]
fn reject_mismatched_output() {
    support::validate(&[0x90; 3]);
}

#[test]
fn matched_split_inputs() {
    support::validate_split();
    for (_, case) in support::SPLIT_CASES {
        support::validate(&support::run(case));
    }
}
