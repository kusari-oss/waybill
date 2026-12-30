//! Spec 1955 (#1835 item 2): every `waybill:` key waybill writes is listed or
//! catalogued, and every key a committed document carries is catalogued where
//! it appears.
//!
//! Two checks (clarification 1), because each misses what the other catches.
//! The source scan reads the production part of every source file for
//! `"waybill:…"` literals: it finds a key written in code that no fixture
//! exercises. The document check reads every committed SBOM: it finds a key
//! built indirectly, and a key emitted at a scope its catalog row does not give
//! it.

use std::path::{Path, PathBuf};

use serde_json::Value;
use waybill_common::types::annotation_keys::{key_kind, KeyKind};

use waybill::parity::catalog::{catalog_keys, CatalogKey, Scope};

/// Where a key sits in a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// A component's properties or annotations.
    Component,
    /// The document's: CycloneDX `metadata.properties`, SPDX 2.3 top-level
    /// annotations, SPDX 3 annotations on the `SpdxDocument`.
    Document,
    /// A CycloneDX document's top-level `properties`.
    TopLevel,
    /// A CycloneDX vulnerability's `properties`.
    Vulnerability,
}

/// How a key outside the component map is spelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The key itself.
    Exact,
    /// The key followed by `[<n>]`.
    Indexed,
}

/// A key waybill writes outside a component's annotation map and outside the
/// catalog's three-format rows: CycloneDX-only properties written by
/// `sbom enrich` and by the CycloneDX VEX output (research, "R7 revised").
struct Outside {
    key: &'static str,
    form: Form,
    place: Place,
    /// A document that describes it.
    documented: &'static str,
}

const OUTSIDE_THE_COMPONENT_MAP: &[Outside] = &[
    Outside { key: "waybill:enrichment-patch", form: Form::Indexed, place: Place::TopLevel, documented: "docs/user-guide/quickstart.md" },
    Outside { key: "waybill:vex-binding-status", form: Form::Exact, place: Place::Vulnerability, documented: "docs/reference/cross-tier-binding.md" },
    Outside { key: "waybill:vex-propagation-refusals", form: Form::Exact, place: Place::TopLevel, documented: "docs/reference/cross-tier-binding.md" },
    Outside { key: "waybill:vex-subcomponent", form: Form::Exact, place: Place::Vulnerability, documented: "docs/reference/sbom-format-mapping.md" },
];

fn outside(key: &str) -> Option<&'static Outside> {
    OUTSIDE_THE_COMPONENT_MAP.iter().find(|o| match o.form {
        Form::Exact => key == o.key,
        Form::Indexed => key
            .strip_prefix(o.key)
            .and_then(|rest| rest.strip_prefix('['))
            .and_then(|rest| rest.strip_suffix(']'))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
    })
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn catalog() -> Vec<CatalogKey> {
    let raw = std::fs::read_to_string(workspace().join("docs/reference/sbom-format-mapping.md")).unwrap();
    catalog_keys(&raw)
}

// ---------------------------------------------------------------------------
// The source scan
// ---------------------------------------------------------------------------

/// The parity extractors read keys from emitted documents; they write nothing.
const EXEMPT_DIRS: &[&str] = &["parity/extractors"];

/// The production part of a source file: everything before the first
/// `#[cfg(test)]` that opens a `mod` (spec 1723's rule).
fn production_lines(source: &str) -> Vec<&str> {
    let lines: Vec<&str> = source.lines().collect();
    let end = (0..lines.len())
        .find(|&i| {
            lines[i].trim() == "#[cfg(test)]"
                && lines[i + 1..].iter().take(3).any(|l| l.trim_start().starts_with("mod ") || l.contains(" mod "))
        })
        .unwrap_or(lines.len());
    lines[..end].to_vec()
}

/// Every `"waybill:…"` literal in the production part, with its line number.
/// Whole-line comments are skipped.
fn literal_keys(source: &str) -> Vec<(usize, String)> {
    let literal = regex::Regex::new(r#""(waybill:[a-z0-9-]+)""#).unwrap();
    production_lines(source)
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.trim_start().starts_with("//"))
        .flat_map(|(i, l)| literal.captures_iter(l).map(move |c| (i + 1, c[1].to_string())).collect::<Vec<_>>())
        .collect()
}

/// A literal is known when the component key list has it, when the catalog
/// lists it with document or relationship scope, or when it is written outside
/// the component map.
fn literal_is_known(key: &str, catalog: &[CatalogKey]) -> bool {
    key_kind(key).is_some()
        || catalog.iter().any(|c| c.scope != Some(Scope::Component) && c.covers(key))
        || outside(key).is_some_and(|o| o.form == Form::Exact)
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

/// The workspace members named `waybill-*`: the program's crates and
/// `waybill-common`. Spec 2025 moves readers out of `waybill-cli` into these,
/// and each writes its own keys.
fn audited_crates() -> Vec<String> {
    let raw = std::fs::read_to_string(workspace().join("Cargo.toml")).unwrap();
    let manifest: toml::Value = toml::from_str(&raw).unwrap();
    let mut crates: Vec<String> = manifest["workspace"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(toml::Value::as_str)
        .filter(|m| m.starts_with("waybill-"))
        .map(String::from)
        .collect();
    crates.sort();
    crates
}

/// Every production source file of the crates that write annotations, as
/// (path for messages, contents).
fn production_sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for krate in audited_crates() {
        let src = workspace().join(&krate).join("src");
        let mut files = Vec::new();
        source_files(&src, &mut files);
        assert!(!files.is_empty(), "{krate}/src has no source file to read");
        for f in files {
            let rel = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            if EXEMPT_DIRS.iter().any(|d| rel.starts_with(d)) || rel.ends_with("annotation_key_audit.rs") {
                continue;
            }
            out.push((format!("{krate}/src/{rel}"), std::fs::read_to_string(&f).unwrap()));
        }
    }
    out
}

#[test]
fn s1955_every_waybill_literal_is_listed_or_catalogued() {
    let catalog = catalog();
    let mut found = Vec::new();
    let mut seen = 0usize;
    for (path, source) in production_sources() {
        for (line, key) in literal_keys(&source) {
            seen += 1;
            if !literal_is_known(&key, &catalog) {
                found.push(format!("{path}:{line}: {key}"));
            }
        }
    }
    // A scan that found nothing read nothing: there are hundreds of literals.
    assert!(seen > 300, "the scan read only {seen} literals");
    assert!(
        found.is_empty(),
        "these `waybill:` keys are neither on the component key list \
         (waybill-common/src/types/annotation_keys.rs) nor catalogued with document or relationship \
         scope (docs/reference/sbom-format-mapping.md):\n{}",
        found.join("\n")
    );
}

/// The control: the scan finds an unlisted literal, and passes a listed one, a
/// catalogued document key, a key a prefix row covers, a comment and a test
/// module.
#[test]
fn s1955_the_source_scan_finds_an_unlisted_literal() {
    let source = "fn f(m: &mut Map) {\n    m.insert(\"waybill:waybill-fixture-unlisted\".into(), json!(1));\n    m.insert(\"waybill:source-mechanism\".into(), json!(2));\n    doc(\"waybill:licence-coverage\");\n    doc(\"waybill:trace-integrity-events-dropped\");\n    // \"waybill:waybill-fixture-in-a-comment\"\n}\n\n#[cfg(test)]\nmod tests {\n    fn g() { let _ = \"waybill:waybill-fixture-in-a-test\"; }\n}\n";
    let catalog = catalog();
    let unknown: Vec<String> = literal_keys(source)
        .into_iter()
        .filter(|(_, k)| !literal_is_known(k, &catalog))
        .map(|(line, k)| format!("{line}: {k}"))
        .collect();
    assert_eq!(unknown, vec!["2: waybill:waybill-fixture-unlisted".to_string()]);
}

/// The source scan reads every `waybill-*` member, not only the binary's own
/// crate: a reader moved to a family crate (spec 2025) stays under it.
#[test]
fn s1955_the_source_scan_reads_every_crate() {
    let crates = audited_crates();
    for expected in ["waybill-catalog", "waybill-cli", "waybill-cmake", "waybill-common", "waybill-nix"] {
        assert!(crates.iter().any(|c| c == expected), "{expected} is not audited: {crates:?}");
    }
    let sources = production_sources();
    for krate in &crates {
        assert!(
            sources.iter().any(|(path, _)| path.starts_with(&format!("{krate}/src/"))),
            "no source of {krate} was read"
        );
    }
}

/// Each key outside the component map is still written by production code and
/// described where the list says, so the list cannot outlive its keys.
#[test]
fn s1955_each_outside_key_is_written_and_documented() {
    let sources = production_sources();
    for o in OUTSIDE_THE_COMPONENT_MAP {
        let text = match o.form {
            Form::Exact => format!("\"{}\"", o.key),
            Form::Indexed => format!("\"{}[", o.key),
        };
        assert!(
            sources.iter().any(|(_, s)| production_lines(s).iter().any(|l| l.contains(&text))),
            "{} is on the outside list but no production code writes it",
            o.key
        );
        let doc = std::fs::read_to_string(workspace().join(o.documented)).unwrap();
        assert!(doc.contains(o.key), "{} does not mention {}", o.documented, o.key);
    }
}

// ---------------------------------------------------------------------------
// The document check
// ---------------------------------------------------------------------------

/// A `waybill:` key a document carries, where it sits (`Err` names a place
/// none of the rules expects), and the key.
type Found = (Result<Place, String>, String);

/// The `waybill:` keys an SBOM carries, or `None` when the JSON is not one.
fn document_keys(doc: &Value) -> Option<Vec<Found>> {
    let mut out = Vec::new();
    if doc.get("bomFormat").and_then(Value::as_str) == Some("CycloneDX") {
        cdx_keys(doc, &mut Vec::new(), &mut out);
    } else if doc.get("spdxVersion").is_some() {
        spdx23_keys(doc, &mut Vec::new(), &mut out);
    } else {
        spdx3_keys(doc.get("@graph").and_then(Value::as_array)?, &mut out);
    }
    Some(out)
}

fn cdx_place(path: &[String]) -> Result<Place, String> {
    match path.first().map(String::as_str) {
        None => Ok(Place::TopLevel),
        Some("metadata") if path.len() == 1 => Ok(Place::Document),
        Some("vulnerabilities") => Ok(Place::Vulnerability),
        _ if path.iter().any(|p| p == "components" || p == "component" || p == "services") => Ok(Place::Component),
        _ => Err(path.join(".")),
    }
}

fn cdx_keys(v: &Value, path: &mut Vec<String>, out: &mut Vec<Found>) {
    match v {
        Value::Object(o) => {
            if let Some(props) = o.get("properties").and_then(Value::as_array) {
                for name in props.iter().filter_map(|p| p.get("name").and_then(Value::as_str)) {
                    if name.starts_with("waybill:") {
                        out.push((cdx_place(path), name.to_string()));
                    }
                }
            }
            for (k, child) in o {
                if k != "properties" {
                    path.push(k.clone());
                    cdx_keys(child, path, out);
                    path.pop();
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|child| cdx_keys(child, path, out)),
        _ => {}
    }
}

/// The `waybill:` key a waybill annotation envelope names, or `None` for any
/// other text. An envelope also carries native CycloneDX structures into SPDX
/// under their own names (`compositions`, `evidence.identity`), which are not
/// annotation keys.
fn envelope_field(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text).ok()?;
    (v.get("schema")?.as_str()? == "waybill-annotation/v1").then_some(())?;
    let field = v.get("field")?.as_str()?;
    field.starts_with("waybill:").then(|| field.to_string())
}

fn spdx23_keys(v: &Value, path: &mut Vec<String>, out: &mut Vec<Found>) {
    match v {
        Value::Object(o) => {
            if let Some(annos) = o.get("annotations").and_then(Value::as_array) {
                let place = match path.first().map(String::as_str) {
                    None => Ok(Place::Document),
                    Some("packages") if path.len() == 1 => Ok(Place::Component),
                    _ => Err(path.join(".")),
                };
                for field in annos.iter().filter_map(|a| a.get("comment").and_then(Value::as_str)).filter_map(envelope_field) {
                    out.push((place.clone(), field));
                }
            }
            for (k, child) in o {
                if k != "annotations" {
                    path.push(k.clone());
                    spdx23_keys(child, path, out);
                    path.pop();
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|child| spdx23_keys(child, path, out)),
        _ => {}
    }
}

/// As the parity extractors decide it: an annotation on the `SpdxDocument` is
/// the document's, any other a component's.
fn spdx3_keys(graph: &[Value], out: &mut Vec<Found>) {
    let document = graph
        .iter()
        .find(|e| e.get("type").and_then(Value::as_str) == Some("SpdxDocument"))
        .and_then(|e| e.get("spdxId"))
        .and_then(Value::as_str);
    for e in graph.iter().filter(|e| e.get("type").and_then(Value::as_str) == Some("Annotation")) {
        let Some(field) = e.get("statement").and_then(Value::as_str).and_then(envelope_field) else {
            continue;
        };
        let place = if e.get("subject").and_then(Value::as_str) == document { Place::Document } else { Place::Component };
        out.push((Ok(place), field));
    }
}

/// Why a key may not sit where it was found, or `None` when it may.
fn refusal(place: &Result<Place, String>, key: &str, catalog: &[CatalogKey]) -> Option<String> {
    if key_kind(key) == Some(KeyKind::Internal) {
        return Some("an internal key, which is never emitted".to_string());
    }
    if let Some(o) = outside(key) {
        return (place.as_ref() != Ok(&o.place)).then(|| format!("written outside the component map, at {:?}, not {place:?}", o.place));
    }
    let want = match place {
        Ok(Place::Component) => Scope::Component,
        Ok(Place::Document) => Scope::Document,
        Ok(other) => return Some(format!("at {other:?}, where only the keys outside the component map belong")),
        Err(path) => return Some(format!("at an unexpected place, `{path}`")),
    };
    let rows: Vec<&CatalogKey> = catalog.iter().filter(|c| c.covers(key)).collect();
    if rows.is_empty() {
        return Some("not catalogued".to_string());
    }
    (!rows.iter().any(|c| c.scope == Some(want))).then(|| {
        let r = rows[0];
        format!("catalogued in {} with scope {:?}, found at {want:?} scope", r.row, r.scope)
    })
}

/// A regression test that fails writes what it got beside its golden as
/// `<name>.actual.json`, which `.gitignore` keeps out of the repository.
const UNCOMMITTED_SUFFIX: &str = ".actual.json";

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            json_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "json")
            && !p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(UNCOMMITTED_SUFFIX))
        {
            out.push(p);
        }
    }
}

/// Every committed SBOM is checked: 1,131 at the base. They are selected by
/// shape, which leaves out lockfiles, manifests, schemas and closure JSON; no
/// SBOM-shaped input document carries a key waybill does not write (research,
/// T001 amendment), so none is excluded. A failed regression test's output is
/// not committed, and is skipped.
#[test]
fn s1955_every_emitted_key_is_catalogued_at_its_scope() {
    let catalog = catalog();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files = Vec::new();
    json_files(&root, &mut files);
    files.sort();
    let (mut read, mut not_sbom, mut keys) = (0usize, 0usize, 0usize);
    let mut refusals = std::collections::BTreeMap::<String, (usize, String)>::new();
    for f in &files {
        let Ok(doc) = serde_json::from_slice::<Value>(&std::fs::read(f).unwrap()) else {
            not_sbom += 1;
            continue;
        };
        let Some(found) = document_keys(&doc) else {
            not_sbom += 1;
            continue;
        };
        read += 1;
        for (place, key) in found {
            keys += 1;
            if let Some(why) = refusal(&place, &key, &catalog) {
                let rel = f.strip_prefix(&root).unwrap().display().to_string();
                let e = refusals.entry(format!("{key}: {why}")).or_insert((0, rel));
                e.0 += 1;
            }
        }
    }
    // A check that read nothing would pass: there are over a thousand.
    assert!(read > 1000 && keys > 100_000, "read {read} documents and {keys} keys ({not_sbom} files not SBOMs)");
    assert!(
        refusals.is_empty(),
        "{} of {read} documents' keys are not catalogued where they sit ({not_sbom} files were not SBOMs):\n{}",
        refusals.len(),
        refusals.iter().map(|(k, (n, f))| format!("  {k} ({n}×, first in {f})")).collect::<Vec<_>>().join("\n")
    );
}

fn refusals_of(doc: &Value) -> Vec<String> {
    let catalog = catalog();
    document_keys(doc)
        .unwrap()
        .iter()
        .filter_map(|(place, key)| refusal(place, key, &catalog).map(|why| format!("{key}: {why}")))
        .collect()
}

/// The control, CycloneDX: an uncatalogued key, a document key on a component
/// (also one a prefix row covers, on a nested component) and an internal key
/// are refused; catalogued keys in their places, an enrichment patch and a VEX
/// subcomponent pass.
#[test]
fn s1955_the_document_check_refuses_what_does_not_belong() {
    let doc = serde_json::json!({
        "bomFormat": "CycloneDX",
        "properties": [{"name": "waybill:enrichment-patch[0]", "value": "{}"}],
        "metadata": {
            "properties": [{"name": "waybill:licence-coverage", "value": "{}"}],
            "component": {"properties": [{"name": "waybill:source-mechanism", "value": "cargo-lock"}]}
        },
        "components": [{
            "properties": [
                {"name": "waybill:waybill-fixture-unlisted", "value": "x"},
                {"name": "waybill:licence-coverage", "value": "{}"},
                {"name": "waybill:is-workspace-root", "value": "true"},
                {"name": "waybill:source-mechanism", "value": "cargo-lock"}
            ],
            "components": [{"properties": [{"name": "waybill:trace-integrity-events-dropped", "value": "0"}]}]
        }],
        "vulnerabilities": [{"properties": [{"name": "waybill:vex-subcomponent", "value": "x"}]}]
    });
    let got = refusals_of(&doc);
    let expected = [
        ("waybill:waybill-fixture-unlisted", "not catalogued"),
        ("waybill:licence-coverage", "with scope Some(Document), found at Component scope"),
        ("waybill:is-workspace-root", "an internal key"),
        ("waybill:trace-integrity-events-dropped", "in C23 with scope Some(Document), found at Component scope"),
    ];
    assert_eq!(got.len(), expected.len(), "{got:#?}");
    for (r, (key, why)) in got.iter().zip(expected) {
        assert!(r.starts_with(&format!("{key}: ")) && r.contains(why), "expected {key} refused for `{why}`: {got:#?}");
    }
}

/// The control, SPDX: scope is read in both SPDX formats, a key outside the
/// component map is refused in SPDX, and an annotation that is not waybill's
/// is ignored.
#[test]
fn s1955_the_document_check_reads_spdx_scope() {
    let env = |field: &str| serde_json::json!({"schema": "waybill-annotation/v1", "field": field, "value": "x"}).to_string();
    let spdx23 = serde_json::json!({
        "spdxVersion": "SPDX-2.3",
        "annotations": [{"comment": env("waybill:source-mechanism")}, {"comment": env("waybill:licence-coverage")}],
        "packages": [{"annotations": [
            {"comment": env("waybill:vex-subcomponent")},
            {"comment": env("waybill:source-mechanism")},
            {"comment": "a person's note"}
        ]}]
    });
    assert_eq!(
        refusals_of(&spdx23).iter().map(|r| r.split(": ").next().unwrap().to_string()).collect::<Vec<_>>(),
        vec!["waybill:source-mechanism", "waybill:vex-subcomponent"]
    );
    let spdx3 = serde_json::json!({"@graph": [
        {"type": "SpdxDocument", "spdxId": "urn:doc"},
        {"type": "Annotation", "subject": "urn:doc", "statement": env("waybill:source-mechanism")},
        {"type": "Annotation", "subject": "urn:doc", "statement": env("waybill:licence-coverage")},
        {"type": "Annotation", "subject": "urn:pkg", "statement": env("waybill:licence-coverage")},
        {"type": "Annotation", "subject": "urn:pkg", "statement": env("waybill:source-mechanism")}
    ]});
    assert_eq!(
        refusals_of(&spdx3).iter().map(|r| r.split(": ").next().unwrap().to_string()).collect::<Vec<_>>(),
        vec!["waybill:source-mechanism", "waybill:licence-coverage"]
    );
}
