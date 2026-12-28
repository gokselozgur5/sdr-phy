//! Portability policy: the headless DSP crate stays free of unsafe code and host imports.
//! It also uses no `include!` or `#[path]`, so the walk over `*.rs` names covers all its code.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Length of a block comment at the start of `rest`, counting nested comments.
fn block_comment(rest: &str) -> usize {
    let (mut depth, mut at) = (0, 0);
    while at < rest.len() {
        let pair = rest.as_bytes().get(at..at + 2);
        depth += i32::from(pair == Some(b"/*")) - i32::from(pair == Some(b"*/"));
        at += if matches!(pair, Some(b"/*" | b"*/")) {
            2
        } else {
            1
        };
        if depth == 0 {
            return at;
        }
    }
    rest.len()
}

/// Length of a quoted literal whose opening quote is at byte `open`.
fn quoted(rest: &str, open: usize, quote: char) -> usize {
    let mut chars = rest[open + 1..].char_indices();
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == quote {
            return open + at + 2;
        }
    }
    rest.len()
}

/// Splits `source` into code tokens with line numbers, skipping comments and literals.
fn tokens(source: &str) -> Vec<(usize, &str)> {
    let (mut out, mut line, mut rest) = (Vec::new(), 1, source);
    while let Some(first) = rest.chars().next() {
        let word = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'));
        let word = word.unwrap_or(rest.len());
        let hashes = rest[word..].len() - rest[word..].trim_start_matches('#').len();
        let raw = matches!(&rest[..word], "r" | "br" | "cr");
        let mut keep = false;
        let len = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            block_comment(rest)
        } else if raw && rest[word + hashes..].starts_with('"') {
            let close = format!("\"{}", "#".repeat(hashes));
            let body = word + hashes + 1;
            let end = rest[body..].find(&close);
            end.map_or(rest.len(), |at| body + at + close.len())
        } else if first == '"' {
            quoted(rest, 0, '"')
        } else if first == '\''
            && (rest[1..].starts_with('\\') || rest[1..].chars().nth(1) == Some('\''))
        {
            quoted(rest, 0, '\'')
        } else {
            keep = !first.is_whitespace();
            let symbol = if rest.starts_with("::") {
                2
            } else {
                first.len_utf8()
            };
            word.max(symbol)
        };
        if keep {
            out.push((line, &rest[..len]));
        }
        line += rest[..len].matches('\n').count();
        rest = &rest[len..];
    }
    out
}

/// Whether the `[` that encloses token `at` opens a `cfg_attr` attribute.
fn in_cfg_attr(code: &[(usize, &str)], at: usize) -> bool {
    let mut closed = 0;
    for i in (0..at).rev() {
        match code[i].1 {
            "]" => closed += 1,
            "[" if closed == 0 => return code.get(i + 1).is_some_and(|t| t.1 == "cfg_attr"),
            "[" => closed -= 1,
            _ => {}
        }
    }
    false
}

/// Index where the path before token `at` starts, stepping over `::`, `crate::`, `self::`
/// and `super::`. Any other segment before `at` stops the walk.
fn root_start(code: &[(usize, &str)], at: usize) -> usize {
    let is = |p: usize, names: &[&str]| names.contains(&code[p].1);
    let mut start = at;
    while start >= 2 && is(start - 1, &["::"]) && is(start - 2, &["crate", "self", "super"]) {
        start -= 2;
    }
    if start >= 1 && is(start - 1, &["::"]) {
        start -= 1;
    }
    start
}

/// Whether token `at` is inside a group at the root of a `use` declaration.
fn in_root_group(code: &[(usize, &str)], at: usize) -> bool {
    let mut closed = 0;
    for i in (0..at).rev() {
        match code[i].1 {
            "}" => closed += 1,
            "{" if closed == 0 => {
                // A group nested directly in a group is judged by the enclosing one.
                let opened = root_start(code, i).checked_sub(1).map(|p| code[p].1);
                if !matches!(opened, Some("{" | ",")) {
                    return opened == Some("use");
                }
            }
            "{" => closed -= 1,
            ";" => return false,
            _ => {}
        }
    }
    false
}

/// Drops `r` and `#` from raw identifiers, so that every rule sees the bare name.
fn without_raw<'a>(code: &[(usize, &'a str)]) -> Vec<(usize, &'a str)> {
    let name = |c: char| c.is_alphabetic() || c == '_';
    let raw = |i: usize| {
        code[i].1 == "r"
            && code.get(i + 1).is_some_and(|t| t.1 == "#")
            && code.get(i + 2).is_some_and(|t| t.1.starts_with(name))
    };
    let kept = |i: &usize| !raw(*i) && !i.checked_sub(1).is_some_and(raw);
    (0..code.len()).filter(kept).map(|i| code[i]).collect()
}

/// Returns the line and name of every host or GPU import, `include!` and `#[path]` in `source`.
/// A renamed import of `include` and a `path` inside `cfg_attr` are reported too,
/// as is a local macro variable that is invoked, renamed or starts an attribute, repeated or not,
/// under its own name. A variable that names a module below `std` is reported as `std::$`.
/// A glob of `std` is reported as `*`, an alias of `std` as `std`, also behind `crate::`,
/// `self::` or `super::` and inside a group at the root of a `use`, or as `self` inside a group
/// of `std`, and a raw identifier under its bare name.
fn violations(source: &str) -> Vec<(usize, &str)> {
    let code = without_raw(&tokens(source));
    let banned = |name: &str| matches!(name, "fs" | "net" | "thread" | "process");
    let mut found = Vec::new();
    for (i, &(line, name)) in code.iter().enumerate() {
        if name == "wgpu" {
            found.push((line, name));
        }
        // `include!` and `#[path]` bring in code from files that the walk does not read.
        let after = |n: usize| code.get(i + n).map(|t| t.1);
        let invoked = after(1) == Some("!") && matches!(after(2), Some("(" | "[" | "{"));
        // `use<'a>` in a return type is a capture list, not a declaration.
        let declares = |p: usize| code[p].1 == "use" && code.get(p + 1).map(|t| t.1) != Some("<");
        let mut before = (0..i).rev().filter(|&p| code[p].1 == ";" || declares(p));
        let renamed = after(1) == Some("as") && before.next().is_some_and(declares);
        let previous = i.checked_sub(1).map(|p| code[p].1);
        let assigned = after(1) == Some("=") && !matches!(after(2), Some("=" | ">"));
        let attribute = name == "path"
            && (previous == Some("[") || (previous == Some(",") && in_cfg_attr(&code, i)))
            && assigned;
        // A macro argument can be `include` or `path`, so judge how the variable is used.
        let back = |n: usize| i.checked_sub(n).map(|p| code[p].1);
        let repeated = [back(4), back(3), back(2)] == [Some("["), Some("$"), Some("(")];
        let opens = back(2) == Some("[") || (repeated && previous == Some("$"));
        let named = name.starts_with(|c: char| c.is_alphabetic() || c == '_');
        let used = invoked || (renamed && name != "crate") || (opens && assigned);
        let variable = named && previous == Some("$") && used;
        if (name == "include" && (invoked || renamed)) || attribute || variable {
            found.push((line, name));
        }
        // `use std as host` has no `::` after `std`, so it is judged before the path walk.
        // The walk back over the path runs only here, so the scan stays linear.
        let start = root_start(&code, i);
        let opened = start.checked_sub(1).map(|p| code[p].1);
        let rooted = matches!(opened, Some("use" | "crate"));
        let grouped = || matches!(opened, Some("{" | ",")) && in_root_group(&code, start);
        if name == "std" && after(1) == Some("as") && (rooted || grouped()) {
            found.push((line, name));
        }
        if name != "std" || code.get(i + 1).map(|t| t.1) != Some("::") {
            continue;
        }
        // A direct path names one module; a group names one after `{` or `,`.
        let (mut depth, mut previous) = (0, "::");
        for (j, &(line, next)) in code.iter().enumerate().skip(i + 2) {
            let head = previous == "::" && depth == 0;
            // A glob brings every module in, and `self as` renames `std` itself.
            let aliased = next == "self" && code.get(j + 1).is_some_and(|t| t.1 == "as");
            // A macro variable after `std ::` can name any module.
            // In `$($m),*` the `*` is a repetition operator, not a glob.
            let repeats = previous == "," && code[j - 2].1 == ")";
            let glob = next == "*" && !repeats;
            let refused = banned(next) || glob || aliased || next == "$";
            if (head || (depth == 1 && matches!(previous, "{" | ","))) && refused {
                found.push((line, if next == "$" { "std::$" } else { next }));
            }
            depth += i32::from(next == "{") - i32::from(next == "}");
            if depth == 0 {
                break;
            }
            previous = next;
        }
    }
    found
}

/// Returns the Rust sources under `src`, including those in nested directories.
/// Entries below `src` whose name starts with a dot are side files and are skipped.
fn rust_sources(src: &Path) -> Vec<PathBuf> {
    let (mut pending, mut found) = (vec![src.to_path_buf()], Vec::new());
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            let entries = fs::read_dir(&path).unwrap().map(Result::unwrap);
            let named = entries.filter(|e| !e.file_name().to_string_lossy().starts_with('.'));
            pending.extend(named.map(|e| e.path()));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found
}

/// Reads one source, naming its path when that fails.
fn read_source(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[test]
fn crate_sources_are_portable() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |path: &Path| read_source(path).unwrap_or_else(|e| panic!("{e}"));
    let root = read(&src.join("lib.rs"));
    assert!(root.lines().any(|l| l.trim() == "#![forbid(unsafe_code)]"));
    for path in rust_sources(&src) {
        let text = read(&path);
        assert_eq!(violations(&text), [], "{}", path.display());
    }
}

#[test]
fn walk_returns_only_rust_sources() {
    let dir = std::env::temp_dir().join(format!("sdr-dsp-portable-{}", std::process::id()));
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.rs"), "").unwrap();
    fs::write(dir.join("sub/b.rs"), "use std::fs::File;").unwrap();
    fs::create_dir_all(dir.join(".hidden")).unwrap();
    for name in [".DS_Store", "._a.rs", ".#b.rs"] {
        fs::write(dir.join(name), b"\x00\x00\x00\x01Bud1\xff\xfe").unwrap();
    }
    fs::write(dir.join(".hidden/c.rs"), "use std::fs::File;").unwrap();
    let mut found = rust_sources(&dir);
    found.sort();
    let nested = fs::read_to_string(dir.join("sub/b.rs")).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found, [dir.join("a.rs"), dir.join("sub/b.rs")]);
    assert_eq!(violations(&nested), [(1, "fs")]);
}

#[test]
fn unreadable_source_is_reported_with_its_path() {
    let name = format!("sdr-dsp-portable-unreadable-{}.rs", std::process::id());
    let path = std::env::temp_dir().join(name);
    fs::write(&path, b"\x00\x00\x00\x01Bud1\xff\xfe").unwrap();
    let read = read_source(&path);
    fs::remove_file(&path).unwrap();
    let error = read.unwrap_err();
    assert!(error.starts_with(&path.display().to_string()), "{error}");
}

#[test]
fn isolated_fixtures_are_classified() {
    assert_eq!(violations("use std::fs::File;"), [(1, "fs")]);
    assert_eq!(violations("// use std::fs::File;"), []);
    assert_eq!(violations("let fs_rate = 1;"), []);
    let grouped = "use std::{\n    io::{self, Write},\n    thread,\n};";
    assert_eq!(violations(grouped), [(3, "thread")]);
    assert_eq!(violations("use wgpu::Device;"), [(1, "wgpu")]);
    assert_eq!(
        violations("/* /* */ std::net */ let s = r#\"std::process\"#;"),
        []
    );
    assert_eq!(
        violations("let q = '\"'; std::process::abort();"),
        [(1, "process")]
    );
    assert_eq!(violations("include!(\"host.inc\");"), [(1, "include")]);
    let attribute = "#[path = \"host.txt\"]\nmod host;";
    assert_eq!(violations(attribute), [(1, "path")]);
    assert_eq!(violations("let text = include_str!(\"notes.txt\");"), []);
    assert_eq!(violations("let path = 1;"), []);
    assert_eq!(violations("// include!(\"x\");"), []);
    assert_eq!(violations("let keep = include != 0;"), []);
    assert_eq!(violations("let same = [path == 1];"), []);
    let renamed = "use core::include as pull;";
    assert_eq!(violations(renamed), [(1, "include")]);
    let raw = "#[r#path = \"host.txt\"]\nmod host;";
    assert_eq!(violations(raw), [(1, "path")]);
    let conditional = "#[cfg_attr(all(), path = \"host.txt\")]\nmod host;";
    assert_eq!(violations(conditional), [(1, "path")]);
    let argument = "let text = format!(\"{path}\", path = 1);";
    assert_eq!(violations(argument), []);
    assert_eq!(violations("let size = include as f32;"), []);
    let closed =
        "#[cfg_attr(test, allow(dead_code))]\nfn f() { let t = format!(\"{path}\", path = 1); }";
    assert_eq!(violations(closed), []);
    let both = "#[cfg_attr(all(), r#path = \"host.txt\")]\nmod host;";
    assert_eq!(violations(both), [(1, "path")]);
    let called = "macro_rules! m { ($i:ident) => { $i!(\"host.txt\"); } }\nm!(include);";
    assert_eq!(violations(called), [(1, "i")]);
    let keyed = "macro_rules! m { ($p:ident) => { #[$p = \"host.txt\"] mod h; } }\nm!(path);";
    assert_eq!(violations(keyed), [(1, "p")]);
    for harmless in ["stringify!($i)", "[$i == 1]", "$i != (1)", "$(!($i))&&*"] {
        let source = format!("macro_rules! m {{ ($i:ident) => {{ {harmless} }} }}");
        assert_eq!(violations(&source), []);
    }
    for (source, name) in [
        ("use std::*;", "*"),
        ("use std::{io, *};", "*"),
        ("use std as host;", "std"),
        ("use ::std as host;", "std"),
        ("extern crate std as host;", "std"),
        ("use std::{self as host};", "self"),
        ("use std::r#fs;", "fs"),
        ("use std::{r#thread};", "thread"),
    ] {
        assert_eq!(violations(source), [(1, name)], "{source}");
    }
    for source in [
        "use std::io::*;",
        "use std::{io::{self as stdio}};",
        "let x = stats::std as f32;",
        "let a = std::f32::consts::PI * b;",
        "use crate::stats::{mean, std as deviation};",
    ] {
        assert_eq!(violations(source), [], "{source}");
    }
    let macros = |body: &str| format!("macro_rules! m {{ {body} }}");
    for (body, name) in [
        (
            r#"($($p:ident)*) => { #[$($p = "host.txt")*] mod h; }"#,
            "p",
        ),
        ("($i:ident) => { use core::$i as pull; }", "i"),
        ("($i:ident) => { use std::$i::File; }", "std::$"),
        ("($i:ident) => { use std::{io, $i}; }", "std::$"),
    ] {
        assert_eq!(violations(&macros(body)), [(1, name)], "{body}");
    }
    for source in [
        "macro_rules! m { () => { use $crate as own; } }",
        "use core::mem; macro_rules! m { ($x:expr) => { $x as f32 } }",
        "macro_rules! m { ($($p:expr),*) => { [$($p == 1),*] } }",
    ] {
        assert_eq!(violations(source), [], "{source}");
    }
    let repeated = macros("($($m:ident),*) => { use std::{$($m),*}; }");
    assert_eq!(violations(&repeated), [(1, "std::$")]);
    assert_eq!(violations("use std::{io::{self}, *};"), [(1, "*")]);
    for source in [
        "use {std as host};",
        "use ::{std as host};",
        "use {core::{fmt, mem}, std as host};",
    ] {
        assert_eq!(violations(source), [(1, "std")], "{source}");
    }
    for source in [
        "use {crate::stats::{mean, std as deviation}, core::fmt};",
        "fn f() { g(a, std as f32); }",
    ] {
        assert_eq!(violations(source), [], "{source}");
    }
    for (source, expected) in [
        ("use {::std as host};", vec![(1, "std")]),
        ("use {core::fmt, ::std as host};", vec![(1, "std")]),
        ("use {core::std as other};", vec![]),
        ("use {crate::a::{b, c::std as d}};", vec![]),
    ] {
        let expected: &[(usize, &str)] = &expected;
        assert_eq!(violations(source), expected, "{source}");
    }
    for (source, expected) in [
        ("use {{std as host}};", vec![(1, "std")]),
        ("use {core::fmt, {std as host}};", vec![(1, "std")]),
        ("use {core::{{std as other}}};", vec![]),
        ("fn f() { g(a, {std as f32}); }", vec![]),
    ] {
        let expected: &[(usize, &str)] = &expected;
        assert_eq!(violations(source), expected, "{source}");
    }
    for (source, expected) in [
        ("use {::{std as host}};", vec![(1, "std")]),
        ("use {core::fmt, ::{std as host}};", vec![(1, "std")]),
        ("use {core::{std as other}};", vec![]),
        ("use {crate::a::{b, core::{std as c}}};", vec![]),
    ] {
        let expected: &[(usize, &str)] = &expected;
        assert_eq!(violations(source), expected, "{source}");
    }
    for (source, expected) in [
        ("fn f<'a>(x: &'a u8) -> impl Sized + use<'a> { x } macro_rules! m { ($x:expr) => { $x as f32 } }", vec![]),
        ("fn f<'a>(x: &'a u8) -> impl Sized + use<'a> { x } use core::include as pull;", vec![(1, "include")]),
    ] {
        let expected: &[(usize, &str)] = &expected;
        assert_eq!(violations(source), expected, "{source}");
    }
    for (source, expected) in [
        (
            "extern crate std; use crate::std as host;",
            vec![(1, "std")],
        ),
        (
            "extern crate std; use crate::{std as host};",
            vec![(1, "std")],
        ),
        ("extern crate std; use self::std as host;", vec![(1, "std")]),
        (
            "extern crate std; use {core::fmt, crate::std as host};",
            vec![(1, "std")],
        ),
        (
            "extern crate std; mod a { use super::std as host; }",
            vec![(1, "std")],
        ),
        ("use crate::a::std as host;", vec![]),
        ("use crate::a::{std as host};", vec![]),
        ("extern crate std; use crate::core::{std as host};", vec![]),
    ] {
        let expected: &[(usize, &str)] = &expected;
        assert_eq!(violations(source), expected, "{source}");
    }
}
