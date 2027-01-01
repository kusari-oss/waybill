//! Spec 1723 (FR-006): every `DocumentFact` the program declares is in
//! `DECLARED_DOCUMENT_FACTS`, and every key one can write has a catalog row of
//! document scope. Spec 2025 moved these from `scan_fs/catalog/facts.rs`, in
//! `waybill-scan`, because one reads the catalog in `parity`, this crate's
//! library.

use std::path::{Path, PathBuf};

use crate::scan_fs::catalog::facts::DECLARED_DOCUMENT_FACTS;

/// The ids of the `DocumentFact` statics in a source file, outside its
/// test module: the first `#[cfg(test)]` that opens a `mod`.
fn declared_ids_in(source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let end = (0..lines.len())
        .find(|&i| {
            lines[i].trim() == "#[cfg(test)]"
                && lines[i + 1..].iter().take(3).any(|l| l.trim_start().starts_with("mod ") || l.contains(" mod "))
        })
        .unwrap_or(lines.len());
    let mut ids = Vec::new();
    let mut in_decl = false;
    for line in &lines[..end] {
        if line.contains("static ") && line.contains("DocumentFact<") {
            in_decl = true;
        }
        if in_decl {
            if let Some(rest) = line.trim().strip_prefix("id: \"") {
                ids.push(rest.trim_end_matches("\",").to_string());
                in_decl = false;
            }
        }
    }
    ids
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

/// FR-006: every `DocumentFact` declared outside a test module is in
/// [`DECLARED_DOCUMENT_FACTS`], so the key audit sees it.
#[test]
fn s1723_every_document_fact_is_listed() {
    let mut files = Vec::new();
    for dir in crate::testing::program_src_dirs() {
        source_files(&dir, &mut files);
    }
    let mut declared: Vec<String> =
        files.iter().flat_map(|f| declared_ids_in(&std::fs::read_to_string(f).unwrap())).collect();
    declared.sort();
    let mut listed: Vec<String> = DECLARED_DOCUMENT_FACTS.iter().map(|d| d.id().to_string()).collect();
    listed.sort();
    assert_eq!(declared, listed, "left: declared in the source, right: listed");
    assert!(declared.len() >= 7, "the search found {} declarations", declared.len());
}

/// FR-006 (spec 1723 US4): every key a declared document fact can
/// write has a catalog row of document scope, whatever tree would emit
/// it.
#[test]
fn s1723_every_declared_document_key_has_a_document_catalog_row() {
    use waybill::parity::catalog::{parse_mapping_doc, Scope};
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("docs/reference/sbom-format-mapping.md");
    let rows = parse_mapping_doc(&path);
    let mut audited = 0;
    let mut missing = Vec::new();
    for fact in DECLARED_DOCUMENT_FACTS {
        for key in fact.keys() {
            audited += 1;
            let catalogued = rows.iter().any(|r| r.label.contains(&format!("`{key}`")) && r.scope == Some(Scope::Document));
            if !catalogued {
                missing.push(format!("{}: {key}", fact.id()));
            }
        }
    }
    assert!(missing.is_empty(), "declared document keys with no catalog row of document scope: {missing:?}");
    assert!(audited >= 20, "the audit saw {audited} keys");
}

/// The search's control: a declaration outside a test module is found,
/// and one inside is not.
#[test]
fn s1723_the_declaration_search_finds_an_unlisted_one() {
    let source = "pub static X_DOC: crate::scan_fs::catalog::facts::DocumentFact<u64> =\n    DocumentFact {\n        id: \"waybill-fixture-x\",\n        keys: &[],\n    };\n\n#[cfg(test)]\nmod tests {\n    static Y: DocumentFact<u64> = DocumentFact {\n        id: \"waybill-fixture-y\",\n    };\n}\n";
    assert_eq!(declared_ids_in(source), ["waybill-fixture-x"]);
}
