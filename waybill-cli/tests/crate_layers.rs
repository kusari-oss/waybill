//! Constitution Principle VI (spec 2025): every workspace crate is in
//! docs/architecture/crates.md's layer table, and every dependency between
//! workspace crates points to a lower layer (a larger number). A crate outside
//! the layers (`-`) may depend on any crate, and nothing may depend on it.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::process::Command;

use crate::common;

/// The table after `<!-- crate-layers -->`: crate name to layer, `None` for `-`.
fn table(doc: &str) -> BTreeMap<String, Option<u32>> {
    let start = doc.find("<!-- crate-layers -->").expect("crates.md has no <!-- crate-layers --> table");
    let block = doc[start..].split("```").nth(1).expect("the table is a fenced block");
    block
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (name, layer) = l.split_once('\t').unwrap_or_else(|| panic!("not `crate<TAB>layer`: {l:?}"));
            (name.to_string(), if layer == "-" { None } else { Some(layer.parse().unwrap()) })
        })
        .collect()
}

/// Each workspace crate's dependencies on other workspace crates, every kind.
fn workspace_graph() -> BTreeMap<String, Vec<String>> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let out = Command::new(cargo)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(common::workspace_root())
        .output()
        .unwrap();
    assert!(out.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&out.stderr));
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let packages = meta["packages"].as_array().unwrap();
    let names: Vec<String> = packages.iter().map(|p| p["name"].as_str().unwrap().to_string()).collect();
    packages
        .iter()
        .map(|p| {
            let deps = p["dependencies"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|d| d["name"].as_str())
                .filter(|d| names.iter().any(|n| n == d))
                .map(str::to_string)
                .collect();
            (p["name"].as_str().unwrap().to_string(), deps)
        })
        .collect()
}

/// What is wrong with `graph` against `layers`, one line each.
fn violations(layers: &BTreeMap<String, Option<u32>>, graph: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut bad = Vec::new();
    for name in graph.keys().filter(|n| !layers.contains_key(*n)) {
        bad.push(format!("{name} is not in docs/architecture/crates.md's table"));
    }
    for name in layers.keys().filter(|n| !graph.contains_key(*n)) {
        bad.push(format!("{name} is in the table but not in the workspace"));
    }
    for (from, deps) in graph {
        for to in deps {
            match (layers.get(from).copied().flatten(), layers.get(to).copied().flatten()) {
                (_, None) if layers.contains_key(to) => bad.push(format!("{from} depends on {to}, which is outside the layers")),
                (Some(f), Some(t)) if t <= f => bad.push(format!("{from} (layer {f}) depends on {to} (layer {t}), which is not lower")),
                _ => {}
            }
        }
    }
    bad
}

#[test]
fn every_dependency_points_down() {
    let doc = std::fs::read_to_string(common::workspace_root().join("docs/architecture/crates.md")).unwrap();
    let bad = violations(&table(&doc), &workspace_graph());
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The rule itself, on graphs it must reject.
#[test]
fn an_upward_sideways_or_tooling_dependency_is_refused() {
    let layers: BTreeMap<String, Option<u32>> =
        [("cli", Some(1)), ("scan", Some(4)), ("scan2", Some(4)), ("common", Some(7)), ("xtask", None)]
            .into_iter()
            .map(|(n, l)| (n.to_string(), l))
            .collect();
    let graph = |edges: &[(&str, &str)]| -> BTreeMap<String, Vec<String>> {
        let mut g: BTreeMap<String, Vec<String>> = layers.keys().map(|k| (k.clone(), Vec::new())).collect();
        for (f, t) in edges {
            g.get_mut(*f).unwrap().push(t.to_string());
        }
        g
    };
    assert!(violations(&layers, &graph(&[("cli", "scan"), ("scan", "common"), ("xtask", "cli")])).is_empty());
    for (edge, why) in [
        (("common", "scan"), "upward"),
        (("scan", "scan2"), "sideways"),
        (("cli", "xtask"), "onto tooling"),
    ] {
        assert_eq!(violations(&layers, &graph(&[edge])).len(), 1, "{why}: {edge:?} must be refused");
    }
    let mut unlisted = graph(&[]);
    unlisted.insert("stray".into(), Vec::new());
    assert_eq!(violations(&layers, &unlisted).len(), 1, "a crate missing from the table");
}
