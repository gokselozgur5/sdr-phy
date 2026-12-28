//! Guard for the test profile: a test executable built in the debug profile
//! directory must keep debug assertions and integer overflow checks.

#[test]
#[allow(clippy::assertions_on_constants)] // the constant is what the profile sets
fn debug_profile_keeps_runtime_checks() {
    let exe = std::env::current_exe().expect("test executable path");
    let debug_dir = exe.components().any(|part| part.as_os_str() == "debug");
    if !debug_dir {
        return;
    }
    assert!(cfg!(debug_assertions), "debug assertions are off");
    let sum = std::panic::catch_unwind(|| std::hint::black_box(255u8) + std::hint::black_box(1u8));
    assert!(sum.is_err(), "255u8 + 1u8 did not panic: {sum:?}");
}
