//! Spec 1962 (FR-023, research R13): the one boundary where an encoding
//! becomes [`LibraryEntry`] values. JSON today, one file per library plus
//! an index (contract `entry-format.md`). Another encoding is another
//! decoder here; nothing past this module changes.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{
    AnchorEvidence, AnchorSpec, Banner, BannerBoundary, Evidence, Grammar, Layer, LibraryEntry, Observed, Sample,
    Skipped, Terminator,
};

/// The entry format this waybill reads (`libraries/index.json`'s version).
pub const FORMAT_VERSION: u32 = 1;

/// Why a source's files cannot be read. The caller adds the source.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{file}: {problem}")]
pub struct EntryError {
    pub file: String,
    pub problem: String,
}

fn err(file: &str, problem: impl Into<String>) -> EntryError {
    EntryError { file: file.to_string(), problem: problem.into() }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexDoc {
    version: u32,
    entries: Vec<IndexItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexItem {
    slug: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryDoc {
    slug: String,
    names: Vec<String>,
    #[serde(default)]
    banner: Option<BannerDoc>,
    #[serde(default)]
    anchor: Option<AnchorDoc>,
    evidence: EvidenceDoc,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BannerDoc {
    prefix: String,
    grammar: String,
    boundary: String,
    #[serde(default)]
    leading_space: bool,
    #[serde(default)]
    terminator: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnchorDoc {
    kind: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    symbols: Option<Vec<String>>,
    candidate: String,
    #[serde(default)]
    census_without_anchor: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EvidenceDoc {
    provenance: Vec<String>,
    #[serde(default)]
    observed: Vec<ObservedDoc>,
    samples: Vec<SampleDoc>,
    #[serde(default)]
    alias_sources: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObservedDoc {
    build: String,
    version: String,
    #[serde(default)]
    date: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleDoc {
    text: String,
    version: String,
}

/// One entry file, decoded: an entry, or one this waybill cannot use.
#[derive(Debug, PartialEq, Eq)]
pub enum Decoded {
    Entry(LibraryEntry),
    /// A grammar or anchor kind this waybill does not know (FR-018).
    Skipped { slug: String, reason: &'static str },
}

fn valid_slug(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))
}

/// Reads `index.json`; the entry files it lists, in its order.
pub fn decode_index(bytes: &[u8], file: &str) -> Result<Vec<(String, String)>, EntryError> {
    let doc: IndexDoc = serde_json::from_slice(bytes).map_err(|e| err(file, e.to_string()))?;
    if doc.version != FORMAT_VERSION {
        return Err(err(file, format!("format version {}; this waybill reads version {FORMAT_VERSION}", doc.version)));
    }
    let mut out = Vec::with_capacity(doc.entries.len());
    for item in doc.entries {
        if item.path.contains('/') || item.path.contains('\\') || item.path.starts_with('.') || !item.path.ends_with(".json") {
            return Err(err(file, format!("entry {:?}: path {:?} must be a file name ending in .json", item.slug, item.path)));
        }
        out.push((item.slug, item.path));
    }
    Ok(out)
}

/// Reads one entry file into the typed model (data-model.md's rules).
pub fn decode_entry(bytes: &[u8], file: &str) -> Result<Decoded, EntryError> {
    let doc: EntryDoc = serde_json::from_slice(bytes).map_err(|e| err(file, e.to_string()))?;
    let at = |problem: String| err(file, format!("entry {:?}: {problem}", doc.slug));
    if !valid_slug(&doc.slug) {
        return Err(at("the slug must match ^[a-z0-9][a-z0-9.+-]*$".into()));
    }
    if doc.names.first() != Some(&doc.slug) {
        return Err(at("names must start with the slug".into()));
    }
    for name in &doc.names[1..] {
        if !doc.evidence.alias_sources.contains_key(name) {
            return Err(at(format!("name {name:?} has no source in evidence.alias_sources")));
        }
    }
    if doc.evidence.provenance.is_empty() || doc.evidence.provenance.iter().any(|p| p.trim().is_empty()) {
        return Err(at("evidence.provenance must name where the pattern was established".into()));
    }
    if doc.evidence.samples.is_empty() {
        return Err(at("evidence.samples is empty".into()));
    }
    let (banner, anchor) = match (doc.banner, doc.anchor) {
        (Some(b), None) => {
            let Some(grammar) = Grammar::parse(&b.grammar) else {
                return Ok(Decoded::Skipped { slug: doc.slug, reason: "unknown-grammar" });
            };
            if grammar.is_candidate() {
                return Err(at(format!("banner grammar {:?} is a candidate grammar", b.grammar)));
            }
            let boundary = BannerBoundary::parse(&b.boundary)
                .ok_or_else(|| at(format!("banner boundary {:?} is not nul-only or anchored", b.boundary)))?;
            let terminator = match b.terminator.as_deref() {
                None | Some("none") => Terminator::None,
                Some("nul") if grammar == Grammar::DottedTriple => Terminator::Nul,
                Some("nul") => return Err(at("terminator \"nul\" needs the dotted-triple grammar".into())),
                Some(other) => return Err(at(format!("terminator {other:?} is not none or nul"))),
            };
            if b.prefix.is_empty() {
                return Err(at("the banner prefix is empty".into()));
            }
            (Some(Banner { prefix: b.prefix, grammar, boundary, leading_space: b.leading_space, terminator }), None)
        }
        (None, Some(a)) => {
            let evidence = match a.kind.as_str() {
                "text" => match (a.text, a.symbols) {
                    (Some(t), None) if !t.is_empty() => AnchorEvidence::Text(t),
                    _ => return Err(at("a text anchor needs a non-empty text and no symbols".into())),
                },
                "symbols" => match (a.text, a.symbols) {
                    (None, Some(s)) if !s.is_empty() && s.iter().all(|x| !x.is_empty()) => AnchorEvidence::Symbols(s),
                    _ => return Err(at("a symbols anchor needs symbols and no text".into())),
                },
                _ => return Ok(Decoded::Skipped { slug: doc.slug, reason: "unknown-anchor" }),
            };
            let Some(candidate) = Grammar::parse(&a.candidate) else {
                return Ok(Decoded::Skipped { slug: doc.slug, reason: "unknown-grammar" });
            };
            if !candidate.is_candidate() {
                return Err(at(format!("anchor candidate {:?} is not a candidate grammar", a.candidate)));
            }
            (None, Some(AnchorSpec { evidence, candidate, census_without_anchor: a.census_without_anchor }))
        }
        _ => return Err(at("exactly one of banner and anchor is required".into())),
    };
    Ok(Decoded::Entry(LibraryEntry {
        slug: doc.slug,
        names: doc.names,
        banner,
        anchor,
        origin: None,
        evidence: Evidence {
            provenance: doc.evidence.provenance,
            observed: doc
                .evidence
                .observed
                .into_iter()
                .map(|o| Observed { build: o.build, version: o.version, date: o.date })
                .collect(),
            samples: doc.evidence.samples.into_iter().map(|s| Sample { text: s.text, version: s.version }).collect(),
            alias_sources: doc.evidence.alias_sources,
        },
    }))
}

/// A layer from `(file name, bytes)` pairs: `index.json` and the files it
/// lists. Every listed file must be present, and every entry's slug must
/// equal its index line's. `symbols`, when present, is the `symbols/`
/// directory's files (spec 1965); `cpe`, the `cpe/` directory's (spec 1967).
pub fn layer_from_files(
    files: &BTreeMap<String, Vec<u8>>,
    symbols: Option<&BTreeMap<String, Vec<u8>>>,
    cpe: Option<&BTreeMap<String, Vec<u8>>>,
    source: &str,
    shown: &str,
) -> Result<Layer, EntryError> {
    let index_bytes = files.get("index.json").ok_or_else(|| err("index.json", "missing"))?;
    let listed = decode_index(index_bytes, "index.json")?;
    let symbols = match symbols {
        Some(s) => super::symbols::decode_symbols(s)?,
        None => Vec::new(),
    };
    let cpes = match cpe {
        Some(c) => super::cpe::decode_cpe(c)?,
        None => Vec::new(),
    };
    let mut layer =
        Layer { source: source.to_string(), shown: shown.to_string(), entries: Vec::new(), skipped: Vec::new(), symbols, cpes };
    for (slug, path) in listed {
        let bytes = files.get(&path).ok_or_else(|| err(&path, format!("listed for entry {slug:?} but missing")))?;
        match decode_entry(bytes, &path)? {
            Decoded::Entry(e) => {
                if e.slug != slug {
                    return Err(err(&path, format!("holds entry {:?}, but index.json lists it as {slug:?}", e.slug)));
                }
                layer.entries.push(e);
            }
            Decoded::Skipped { slug: s, reason } => {
                layer.skipped.push(Skipped { slug: s, source: source.to_string(), reason });
            }
        }
    }
    Ok(layer)
}

/// `local:<12-hex>`: SHA-256 over the source's files in name order, each
/// as its name, a NUL, its length and its bytes. Paths never reach a
/// document; the digest names the source reproducibly (research R10). A
/// `symbols/` subdirectory's files count under names prefixed `symbols/`
/// (spec 1965), and a `cpe/` subdirectory's under `cpe/` (spec 1967).
pub fn local_digest(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut h = Sha256::new();
    for (name, bytes) in files {
        h.update(name.as_bytes());
        h.update([0]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    }
    let hex = data_encoding::HEXLOWER.encode(&h.finalize());
    format!("local:{}", &hex[..12])
}

/// A directory's own `.json` files, by name.
pub fn json_files(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, EntryError> {
    let shown = dir.display().to_string();
    let read = std::fs::read_dir(dir).map_err(|e| err(&shown, format!("cannot read the directory: {e}")))?;
    let mut files = BTreeMap::new();
    for entry in read {
        let entry = entry.map_err(|e| err(&shown, e.to_string()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") && entry.file_type().is_ok_and(|t| t.is_file()) {
            let bytes = std::fs::read(entry.path()).map_err(|e| err(&name, e.to_string()))?;
            files.insert(name, bytes);
        }
    }
    Ok(files)
}

/// A local directory as a layer: `index.json` and the `.json` files beside
/// it, and optional `symbols/` (spec 1965) and `cpe/` (spec 1967)
/// subdirectories, each with its own `index.json`. Nothing else is read.
pub fn layer_from_dir(dir: &Path) -> Result<Layer, EntryError> {
    let files = json_files(dir)?;
    let symbols = if dir.join("symbols").is_dir() { Some(json_files(&dir.join("symbols"))?) } else { None };
    let cpe = if dir.join("cpe").is_dir() { Some(json_files(&dir.join("cpe"))?) } else { None };
    let mut digested = files.clone();
    for (name, bytes) in symbols.iter().flatten() {
        digested.insert(format!("symbols/{name}"), bytes.clone());
    }
    for (name, bytes) in cpe.iter().flatten() {
        digested.insert(format!("cpe/{name}"), bytes.clone());
    }
    let source = local_digest(&digested);
    layer_from_files(&files, symbols.as_ref(), cpe.as_ref(), &source, &dir.display().to_string())
}

mod generated {
    include!(concat!(env!("OUT_DIR"), "/identity_snapshot.rs"));
}

/// The embedded snapshot's `libraries/` files, by name. `build.rs` stores
/// each with every byte inverted, so the waybill binary does not carry
/// its entries' sample banners as text and identify them in itself.
pub fn snapshot_files() -> BTreeMap<String, Vec<u8>> {
    generated::SNAPSHOT_FILES.iter().map(|(n, b)| ((*n).to_string(), b.iter().map(|x| !x).collect())).collect()
}

/// The embedded snapshot's `symbols/` files, by name (spec 1965), stored
/// inverted like `libraries/`; `None` when the pinned commit has none.
pub fn snapshot_symbol_files() -> Option<BTreeMap<String, Vec<u8>>> {
    generated::SNAPSHOT_HAS_SYMBOLS.then(|| {
        generated::SNAPSHOT_SYMBOL_FILES.iter().map(|(n, b)| ((*n).to_string(), b.iter().map(|x| !x).collect())).collect()
    })
}

/// The embedded snapshot's `cpe/` files, by name (spec 1967), stored
/// inverted like the others; `None` when the snapshot has none.
pub fn snapshot_cpe_files() -> Option<BTreeMap<String, Vec<u8>>> {
    generated::SNAPSHOT_HAS_CPE.then(|| {
        generated::SNAPSHOT_CPE_FILES.iter().map(|(n, b)| ((*n).to_string(), b.iter().map(|x| !x).collect())).collect()
    })
}

/// The embedded snapshot's `snapshot.json`: the pinned commit and its date.
pub fn snapshot_meta() -> Vec<u8> {
    generated::SNAPSHOT_META.iter().map(|x| !x).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotMeta {
    commit: String,
    date: Option<String>,
}

/// The embedded snapshot's commit and date (`snapshot.json`).
pub fn snapshot_info() -> Result<super::record::CorpusInfo, String> {
    let m: SnapshotMeta = serde_json::from_slice(&snapshot_meta()).map_err(|e| format!("snapshot.json: {e}"))?;
    Ok(super::record::CorpusInfo { commit: m.commit, date: m.date, origin: super::record::Origin::Embedded })
}

/// The embedded snapshot as the corpus layer.
pub fn snapshot_layer() -> Result<Layer, String> {
    layer_from_files(
        &snapshot_files(),
        snapshot_symbol_files().as_ref(),
        snapshot_cpe_files().as_ref(),
        "corpus",
        "the embedded identity snapshot",
    )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry_json() -> serde_json::Value {
        json!({
            "slug": "waybill-fixture",
            "names": ["waybill-fixture", "waybill-fixture-alias"],
            "banner": {"prefix": "WaybillFixture ", "grammar": "dotted-triple", "boundary": "nul-only"},
            "evidence": {
                "provenance": ["waybill fixture"],
                "observed": [{"build": "waybill-fixture build", "version": "1.2.3"}],
                "samples": [{"text": "WaybillFixture 1.2.3", "version": "1.2.3"}],
                "alias_sources": {"waybill-fixture-alias": "waybill fixture"},
            },
        })
    }

    fn decode(v: &serde_json::Value) -> Result<Decoded, EntryError> {
        decode_entry(&serde_json::to_vec(v).unwrap(), "waybill-fixture.json")
    }

    fn refused(v: serde_json::Value) -> String {
        decode(&v).unwrap_err().to_string()
    }

    #[test]
    fn s1962_an_entry_decodes() {
        let Decoded::Entry(e) = decode(&entry_json()).unwrap() else { panic!("skipped") };
        assert_eq!(e.slug, "waybill-fixture");
        let b = e.banner.unwrap();
        assert_eq!((b.grammar, b.boundary, b.terminator, b.leading_space), (Grammar::DottedTriple, BannerBoundary::NulOnly, Terminator::None, false));
        assert_eq!(e.evidence.samples, [Sample { text: "WaybillFixture 1.2.3".into(), version: "1.2.3".into() }]);
    }

    #[test]
    fn s1962_each_rule_refuses() {
        let with = |path: &[&str], value: serde_json::Value| {
            let mut v = entry_json();
            let mut at = &mut v;
            for p in &path[..path.len() - 1] {
                at = &mut at[*p];
            }
            at[path[path.len() - 1]] = value;
            v
        };
        let cases = [
            (with(&["slug"], json!("Bad Slug")), "the slug must match"),
            (with(&["names"], json!(["other"])), "names must start with the slug"),
            (with(&["evidence", "alias_sources"], json!({})), "has no source"),
            (with(&["evidence", "provenance"], json!([])), "provenance"),
            (with(&["evidence", "samples"], json!([])), "samples is empty"),
            (with(&["banner", "grammar"], json!("bzip2-date")), "is a candidate grammar"),
            (with(&["banner", "boundary"], json!("whole-string")), "not nul-only or anchored"),
            (with(&["banner", "terminator"], json!("eol")), "is not none or nul"),
            (with(&["banner", "prefix"], json!("")), "prefix is empty"),
            (with(&["banner", "extra"], json!(1)), "unknown field"),
        ];
        for (v, reason) in cases {
            let e = refused(v);
            assert!(e.contains(reason) && e.starts_with("waybill-fixture.json"), "{reason}: {e}");
        }
        let mut both = entry_json();
        both["anchor"] = json!({"kind": "text", "text": "x", "candidate": "whole-triple"});
        assert!(refused(both).contains("exactly one of banner and anchor"));
        let mut ncurses = entry_json();
        ncurses["banner"]["grammar"] = json!("ncurses");
        ncurses["banner"]["terminator"] = json!("nul");
        assert!(refused(ncurses).contains("needs the dotted-triple grammar"));
    }

    #[test]
    fn s1962_unknown_grammars_and_anchor_kinds_are_skipped() {
        let mut v = entry_json();
        v["banner"]["grammar"] = json!("waybill-fixture-grammar");
        assert_eq!(decode(&v).unwrap(), Decoded::Skipped { slug: "waybill-fixture".into(), reason: "unknown-grammar" });
        let mut a = entry_json();
        a.as_object_mut().unwrap().remove("banner");
        a["anchor"] = json!({"kind": "section", "candidate": "whole-triple"});
        assert_eq!(decode(&a).unwrap(), Decoded::Skipped { slug: "waybill-fixture".into(), reason: "unknown-anchor" });
        a["anchor"] = json!({"kind": "symbols", "symbols": ["waybill_fixture_version"], "candidate": "next-grammar"});
        assert_eq!(decode(&a).unwrap(), Decoded::Skipped { slug: "waybill-fixture".into(), reason: "unknown-grammar" });
        a["anchor"] = json!({"kind": "symbols", "text": "x", "symbols": ["s"], "candidate": "whole-triple"});
        assert!(decode(&a).unwrap_err().to_string().contains("needs symbols and no text"));
    }

    /// The embedded files equal the snapshot directory byte for byte, and
    /// no stored byte spells a sample: the inversion is what keeps the
    /// waybill binary from identifying its own samples.
    #[test]
    fn s1962_the_embedded_snapshot_is_the_directory() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/binary/identity/snapshot");
        let files = snapshot_files();
        let on_disk: Vec<String> = std::fs::read_dir(dir.join("libraries"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".json"))
            .collect();
        assert_eq!(files.len(), on_disk.len());
        for (name, bytes) in &files {
            assert_eq!(*bytes, std::fs::read(dir.join("libraries").join(name)).unwrap(), "{name}");
        }
        assert_eq!(snapshot_meta(), std::fs::read(dir.join("snapshot.json")).unwrap());
        for (_, stored) in generated::SNAPSHOT_FILES {
            assert!(stored.iter().all(|b| !b.is_ascii()), "a stored byte is ASCII");
        }
    }

    #[test]
    fn s1962_an_index_and_its_files() {
        let mut files = BTreeMap::new();
        files.insert("index.json".to_string(), br#"{"version": 1, "entries": [{"slug": "waybill-fixture", "path": "waybill-fixture.json"}]}"#.to_vec());
        files.insert("waybill-fixture.json".to_string(), serde_json::to_vec(&entry_json()).unwrap());
        let layer = layer_from_files(&files, None, None, "local:000000000000", "fixture").unwrap();
        assert_eq!(layer.entries.len(), 1);
        assert!(local_digest(&files).starts_with("local:") && local_digest(&files).len() == 18);

        let mut newer = files.clone();
        newer.insert("index.json".into(), br#"{"version": 2, "entries": []}"#.to_vec());
        assert!(layer_from_files(&newer, None, None, "s", "fixture").unwrap_err().to_string().contains("format version 2"));
        let mut missing = files.clone();
        missing.remove("waybill-fixture.json");
        assert!(layer_from_files(&missing, None, None, "s", "fixture").unwrap_err().to_string().contains("missing"));
        let mut renamed = files.clone();
        renamed.insert("index.json".into(), br#"{"version": 1, "entries": [{"slug": "other", "path": "waybill-fixture.json"}]}"#.to_vec());
        assert!(layer_from_files(&renamed, None, None, "s", "fixture").unwrap_err().to_string().contains("lists it as \"other\""));
        let mut escape = files.clone();
        escape.insert("index.json".into(), br#"{"version": 1, "entries": [{"slug": "x", "path": "../x.json"}]}"#.to_vec());
        assert!(layer_from_files(&escape, None, None, "s", "fixture").unwrap_err().to_string().contains("must be a file name"));
    }

    /// Spec 1965 (T008): a local directory's `symbols/` subdirectory is
    /// read with its own index, and counts in the source's digest.
    #[test]
    fn s1965_a_local_directory_with_symbols() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("index.json"), br#"{"version": 1, "entries": [{"slug": "waybill-fixture", "path": "waybill-fixture.json"}]}"#).unwrap();
        std::fs::write(dir.path().join("waybill-fixture.json"), serde_json::to_vec(&entry_json()).unwrap()).unwrap();
        let without = layer_from_dir(dir.path()).unwrap();
        assert!(without.symbols.is_empty());
        let sym = dir.path().join("symbols");
        std::fs::create_dir(&sym).unwrap();
        std::fs::write(sym.join("index.json"), br#"{"version": 1, "entries": [{"slug": "waybill-fixture-lib", "path": "waybill-fixture-lib.json"}]}"#).unwrap();
        let set = |defined: &[&str]| {
            serde_json::to_vec(&json!({"slug": "waybill-fixture-lib", "symbols": [{"file": "libwaybill-fixture", "defined": defined,
                "min_share": 0.75, "builds": [], "curated": {"record": "local", "waybill_file": "n/a", "waybill_file_sha256": "0".repeat(64), "required": 3}}]}))
            .unwrap()
        };
        std::fs::write(sym.join("waybill-fixture-lib.json"), set(&["wf_a", "wf_b", "wf_c", "wf_d"])).unwrap();
        let with = layer_from_dir(dir.path()).unwrap();
        assert_eq!(with.symbols.len(), 1);
        assert_ne!(with.source, without.source, "the sets count in the digest");
        std::fs::write(sym.join("waybill-fixture-lib.json"), set(&["wf_a", "wf_b", "wf_c", "wf_e"])).unwrap();
        assert_ne!(layer_from_dir(dir.path()).unwrap().source, with.source, "changing only a set changes the digest");
    }

    /// Spec 1965 (T009, FR-003): the embedded symbol sets are stored
    /// inverted, so waybill's own binary does not carry their names as text.
    #[test]
    fn s1965_the_embedded_sets_carry_no_symbol_as_text() {
        assert!(generated::SNAPSHOT_HAS_SYMBOLS);
        let decoded = snapshot_symbol_files().unwrap();
        for name in ["deflateInit_", "XML_ParserCreate", "ADMISSIONS_free", "lzma_code"] {
            assert!(
                decoded.values().any(|b| b.windows(name.len()).any(|w| w == name.as_bytes())),
                "CONTROL: {name} is in the decoded sets"
            );
            for (file, stored) in generated::SNAPSHOT_SYMBOL_FILES {
                assert!(!stored.windows(name.len()).any(|w| w == name.as_bytes()), "{name} is stored as text in {file}");
            }
        }
    }
}
