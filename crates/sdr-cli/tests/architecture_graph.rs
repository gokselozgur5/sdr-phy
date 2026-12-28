//! Solid edges in the architecture graph must match the workspace manifests.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn crate_name(id: &str) -> String {
    match id {
        "CHAN" => "sdr-channel".to_string(),
        _ => format!("sdr-{}", id.to_lowercase()),
    }
}

fn drawn_edges(document: &str) -> BTreeSet<(String, String)> {
    document
        .lines()
        .skip_while(|line| line.trim() != "```mermaid")
        .skip(1)
        .take_while(|line| line.trim() != "```")
        .filter_map(|line| line.trim().split_once("-->"))
        .map(|(from, to)| {
            let to = to.trim();
            let labelled = to.strip_prefix('|').and_then(|rest| rest.split_once('|'));
            let to = labelled.map_or(to, |(_, id)| id.trim());
            (crate_name(from.trim()), crate_name(to))
        })
        .collect()
}

fn manifest_dependencies(text: &str) -> BTreeSet<String> {
    let tables = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("[dependencies."))
        .filter_map(|header| header.split_once(']'))
        .map(|(name, _)| name);
    text.lines()
        .skip_while(|line| line.trim() != "[dependencies]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split(['=', '.']).next())
        .chain(tables)
        .map(str::trim)
        .filter(|name| name.starts_with("sdr-"))
        .map(str::to_string)
        .collect()
}

fn declared_edges(crates: &Path) -> BTreeSet<(String, String)> {
    let mut edges = BTreeSet::new();
    for entry in fs::read_dir(crates).unwrap() {
        let directory = entry.unwrap().path();
        let path = directory.join("Cargo.toml");
        if !path.is_file() {
            continue;
        }
        let from = directory.file_name().unwrap().to_str().unwrap().to_string();
        let manifest = fs::read_to_string(path).unwrap();
        let dependencies = manifest_dependencies(&manifest);
        edges.extend(dependencies.into_iter().map(|to| (from.clone(), to)));
    }
    edges
}

#[test]
fn solid_edges_equal_manifest_dependencies() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let document = fs::read_to_string(package.join("../../docs/ARCHITECTURE.md")).unwrap();
    assert_eq!(drawn_edges(&document), declared_edges(&package.join("..")));
}

#[test]
fn entries_without_a_manifest_are_not_crates() {
    let crates = Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-stray-entries");
    fs::create_dir_all(crates.join("empty")).unwrap();
    fs::write(crates.join(".DS_Store"), "").unwrap();
    assert_eq!(declared_edges(&crates), BTreeSet::new());
}

#[test]
fn solid_arrows_are_read_in_every_spelling() {
    let edge = BTreeSet::from([("sdr-proto".to_string(), "sdr-fec".to_string())]);
    for line in ["PROTO --> FEC", "PROTO-->FEC", "PROTO -->|uses| FEC"] {
        let document = format!("```mermaid\n    {line}\n```\n");
        assert_eq!(drawn_edges(&document), edge, "{line}");
    }
    let dotted = "```mermaid\n    PROTO -. planned .-> FEC\n```\n";
    assert_eq!(drawn_edges(dotted), BTreeSet::new());
}

#[test]
fn dependency_tables_are_read_and_dev_tables_are_not() {
    let fec = BTreeSet::from(["sdr-fec".to_string()]);
    let alone = "[dependencies.sdr-fec]\npath = \"../sdr-fec\"\n";
    assert_eq!(manifest_dependencies(alone), fec);
    let after = format!("[dependencies]\n\n{alone}");
    assert_eq!(manifest_dependencies(&after), fec);
    let dev = "[dev-dependencies]\nsdr-fec.path = \"../sdr-fec\"\n\n[dev-dependencies.sdr-dsp]\n";
    assert_eq!(manifest_dependencies(dev), BTreeSet::new());
}
