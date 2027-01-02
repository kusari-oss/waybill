//! Spec 1954 (#1835 item 1): every `waybill:source-mechanism` a scan writes
//! is a `SourceMechanism`.
//!
//! The mechanism lives in an open annotation map, so the compiler cannot hold
//! readers to the vocabulary: a reader that inserted the key with its own
//! text would compile, and its components would then be refused by the
//! deserialisation check a plugin's components meet. This test keeps every
//! production write going through `vocab::set_source_mechanism`, so the
//! vocabulary is complete by construction.

use std::path::{Path, PathBuf};

/// The parity extractors read the key from emitted documents; they write
/// nothing. They are in `waybill-sbom` (spec 2025), so the path names it.
const EXEMPT_DIRS: &[&str] = &["waybill-sbom/src/parity/extractors"];

/// Modules that are test-only by their declaration in `main.rs`, so
/// nothing inside them marks them as tests: this guard, and spec 1955's
/// annotation-key audit, whose controls spell the key.
const TEST_ONLY_FILES: &[&str] = &["source_mechanism_guard.rs", "annotation_key_audit.rs"];

/// A line that writes the key other than through the setter.
fn offends(line: &str) -> bool {
    let line = line.trim_start();
    if line.starts_with("//") {
        return false;
    }
    // The literal, or the key made into an owned `String`, which is how an
    // insert into the map spells its key, on one line or several.
    line.contains("\"waybill:source-mechanism\"")
        || ["SourceMechanism::KEY", "ANN_SOURCE_MECHANISM"]
            .iter()
            .any(|k| line.contains(&format!("{k}.to_string()")) || line.contains(&format!("{k}.into()")))
}

/// The offending lines of a source file outside its test module: the first
/// `#[cfg(test)]` that opens a `mod` (spec 1723's rule).
fn offending_lines(source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let end = (0..lines.len())
        .find(|&i| {
            lines[i].trim() == "#[cfg(test)]"
                && lines[i + 1..].iter().take(3).any(|l| l.trim_start().starts_with("mod ") || l.contains(" mod "))
        })
        .unwrap_or(lines.len());
    lines[..end].iter().filter(|l| offends(l)).map(|l| l.trim().to_string()).collect()
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            source_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn s1954_production_writes_the_mechanism_only_through_its_setter() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for dir in crate::testing::program_src_dirs() {
        source_files(&dir, &mut files);
    }
    let mut found = Vec::new();
    for f in &files {
        // Another crate's file keeps its crate in the path, so no exemption,
        // written relative to this crate's `src`, matches it by accident.
        let rel = match f.strip_prefix(&src) {
            Ok(r) => r.to_string_lossy().replace('\\', "/"),
            Err(_) => f.strip_prefix(src.parent().unwrap().parent().unwrap()).unwrap().to_string_lossy().replace('\\', "/"),
        };
        if EXEMPT_DIRS.iter().any(|d| rel.starts_with(d)) || TEST_ONLY_FILES.contains(&rel.as_str()) {
            continue;
        }
        for line in offending_lines(&std::fs::read_to_string(f).unwrap()) {
            found.push(format!("{rel}: {line}"));
        }
    }
    assert!(
        found.is_empty(),
        "write `waybill:source-mechanism` with `vocab::set_source_mechanism`, so its value is a \
         `SourceMechanism`:\n{}",
        found.join("\n")
    );
}

/// The control: the scan finds a literal write and two writes through the key
/// constant, one over several lines, and ignores reads, comments and test
/// modules.
#[test]
fn s1954_the_guard_finds_a_raw_write() {
    let source = "fn f(m: &mut Map) {\n    m.insert(\"waybill:source-mechanism\".to_string(), json!(\"x\"));\n    m.insert(SourceMechanism::KEY.to_string(), json!(\"y\"));\n    m.insert(\n        ANN_SOURCE_MECHANISM.into(),\n        json!(\"w\"),\n    );\n    let _ = m.get(SourceMechanism::KEY);\n    // \"waybill:source-mechanism\" in a comment\n}\n\n#[cfg(test)]\nmod tests {\n    fn g(m: &mut Map) { m.insert(\"waybill:source-mechanism\".into(), json!(\"z\")); }\n}\n";
    let found = offending_lines(source);
    assert_eq!(found.len(), 3, "{found:?}");
}
