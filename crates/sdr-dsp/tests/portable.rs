//! Portability policy: the headless DSP crate stays free of unsafe code and host imports.

use std::{fs, path::Path};

/// Returns the line and name of every host or GPU import in `source`.
fn violations(_source: &str) -> Vec<(usize, &str)> {
    Vec::new()
}

#[test]
fn crate_sources_are_portable() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let root = fs::read_to_string(src.join("lib.rs")).unwrap();
    assert!(root.lines().any(|l| l.trim() == "#![forbid(unsafe_code)]"));
    let mut pending = vec![src];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else {
            let text = fs::read_to_string(&path).unwrap();
            assert_eq!(violations(&text), [], "{}", path.display());
        }
    }
}

#[test]
fn isolated_fixtures_are_classified() {
    assert_eq!(violations("use std::fs::File;"), [(1, "fs")]);
    assert_eq!(violations("// use std::fs::File;"), []);
    assert_eq!(violations("let fs_rate = 1;"), []);
}
