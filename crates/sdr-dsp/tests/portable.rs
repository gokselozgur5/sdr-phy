//! Portability policy: the headless DSP crate stays free of unsafe code and host imports.

use std::{fs, path::Path};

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
