//! Guard for the test profile: a test executable built in the debug profile
//! directory must keep debug assertions and integer overflow checks.

use std::path::Path;

fn built_for_debug(exe: &Path) -> bool {
    exe.ancestors()
        .skip(1)
        .find_map(|dir| match dir.file_name()?.to_str()? {
            "debug" => Some(true),
            "release" => Some(false),
            _ => None,
        })
        .unwrap_or(false)
}

#[test]
fn profile_folder_of_the_executable_decides() {
    let cases = [
        ("/w/target/debug/deps/profile-0", true),
        ("/tmp/debug/t/release/deps/profile-0", false),
        ("/tmp/release/t/debug/deps/profile-0", true),
        (
            "/w/target/x86_64-unknown-linux-gnu/debug/deps/profile-0",
            true,
        ),
    ];
    for (exe, expected) in cases {
        assert_eq!(built_for_debug(Path::new(exe)), expected, "{exe}");
    }
}

#[test]
#[allow(clippy::assertions_on_constants)] // the constant is what the profile sets
fn debug_profile_keeps_runtime_checks() {
    let exe = std::env::current_exe().expect("test executable path");
    if !built_for_debug(&exe) {
        return;
    }
    assert!(cfg!(debug_assertions), "debug assertions are off");
    let sum = std::panic::catch_unwind(|| std::hint::black_box(255u8) + std::hint::black_box(1u8));
    assert!(sum.is_err(), "255u8 + 1u8 did not panic: {sum:?}");
}
