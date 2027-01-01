//! Spec 1962 (#1667, first slice): the curated libraries as data.
//!
//! Each library the banner engine (`version_strings`) knows is a
//! [`LibraryEntry`]: its names, its banner (a prefix and one of a fixed set
//! of [`Grammar`]s) or its anchor, and the evidence behind it. Entries come
//! from the identity corpus (the public repository
//! `kusari-sandbox/waybill-fingerprints`, `libraries/`), embedded in each
//! release as a pinned snapshot, and from local directories layered over
//! it. They are decoded at one boundary ([`decode`]) into this typed model;
//! the engine, layering and recording see only the model.
//!
//! The engine stays code: the grammars, boundary rules, verdicts, the
//! banner/record merge and the census. An entry chooses from fixed sets and
//! carries no code.

pub mod cache;
pub mod cpe;
pub mod decode;
pub mod fetch;
pub mod record;
pub mod symbols;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::version_strings::CuratedLibrary;

/// A version form waybill parses (research R2). Banner grammars read the
/// text after a prefix; candidate grammars read a whole bare string an
/// anchor makes meaningful.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Grammar {
    DottedTriple,
    Zlib,
    Ncurses,
    Openssl,
    GitSha,
    Sqlite,
    Pcre,
    Llvm,
    Openjdk,
    Bzip2Date,
    WholeTriple,
    TriplePrerelease,
}

impl Grammar {
    pub const ALL: [Grammar; 12] = [
        Grammar::DottedTriple,
        Grammar::Zlib,
        Grammar::Ncurses,
        Grammar::Openssl,
        Grammar::GitSha,
        Grammar::Sqlite,
        Grammar::Pcre,
        Grammar::Llvm,
        Grammar::Openjdk,
        Grammar::Bzip2Date,
        Grammar::WholeTriple,
        Grammar::TriplePrerelease,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Grammar::DottedTriple => "dotted-triple",
            Grammar::Zlib => "zlib",
            Grammar::Ncurses => "ncurses",
            Grammar::Openssl => "openssl",
            Grammar::GitSha => "git-sha",
            Grammar::Sqlite => "sqlite",
            Grammar::Pcre => "pcre",
            Grammar::Llvm => "llvm",
            Grammar::Openjdk => "openjdk",
            Grammar::Bzip2Date => "bzip2-date",
            Grammar::WholeTriple => "whole-triple",
            Grammar::TriplePrerelease => "triple-prerelease",
        }
    }

    pub fn parse(text: &str) -> Option<Grammar> {
        Grammar::ALL.into_iter().find(|g| g.as_str() == text)
    }

    /// A candidate grammar reads a whole bare string; the rest read the
    /// text after a banner prefix.
    pub fn is_candidate(self) -> bool {
        matches!(self, Grammar::Bzip2Date | Grammar::WholeTriple | Grammar::TriplePrerelease)
    }
}

/// Which bytes may precede a banner's prefix (spec 1643).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerBoundary {
    /// Only NUL, or the region's start.
    NulOnly,
    /// Any byte but `[A-Za-z0-9_]`: the match is fixed at both ends.
    Anchored,
}

impl BannerBoundary {
    pub fn as_str(self) -> &'static str {
        match self {
            BannerBoundary::NulOnly => "nul-only",
            BannerBoundary::Anchored => "anchored",
        }
    }

    pub fn parse(text: &str) -> Option<BannerBoundary> {
        [BannerBoundary::NulOnly, BannerBoundary::Anchored].into_iter().find(|b| b.as_str() == text)
    }
}

/// What must follow the version a banner grammar read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminator {
    None,
    /// A NUL right after the version (expat).
    Nul,
}

/// A self-naming library's banner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    pub prefix: String,
    pub grammar: Grammar,
    pub boundary: BannerBoundary,
    /// The boundary applies to the byte before one leading space (zlib's
    /// literal is `" deflate …"`).
    pub leading_space: bool,
    pub terminator: Terminator,
}

/// What anchors a library whose version is a bare whole string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorEvidence {
    /// A substring anywhere in the read-only region.
    Text(String),
    /// Symbols the binary defines (never imports).
    Symbols(Vec<String>),
}

/// A bare-version library's anchor (spec 1644).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorSpec {
    pub evidence: AnchorEvidence,
    pub candidate: Grammar,
    /// The census reports this candidate form when the anchor is missing
    /// (bzip2; debug only).
    pub census_without_anchor: bool,
}

/// One text that must identify its entry at `version`, and no other entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    pub text: String,
    pub version: String,
}

/// Where a banner or anchor was seen in a real build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observed {
    pub build: String,
    pub version: String,
    pub date: Option<String>,
}

/// Why an entry is believed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    /// Where the pattern was established (specs, issues, research).
    pub provenance: Vec<String>,
    /// Real builds it was seen in, where recorded.
    pub observed: Vec<Observed>,
    pub samples: Vec<Sample>,
    /// The source of each name other than the slug.
    pub alias_sources: BTreeMap<String, String>,
}

/// One library's identity facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryEntry {
    pub slug: String,
    pub names: Vec<String>,
    pub banner: Option<Banner>,
    pub anchor: Option<AnchorSpec>,
    pub evidence: Evidence,
    /// The local source this entry came from (`local:<12-hex>`), set when a
    /// catalog is built; `None` for the corpus in use (C333).
    pub origin: Option<String>,
}

/// An entry this waybill cannot use, and why (FR-018).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Skipped {
    pub slug: String,
    /// `corpus` or a local source's digest.
    pub source: String,
    /// `unknown-grammar` or `unknown-anchor`.
    pub reason: &'static str,
}

/// One layer of entries: the corpus in use, or a local source.
#[derive(Clone, Debug)]
pub struct Layer {
    /// `corpus`, or `local:<12-hex digest>` for a local source.
    pub source: String,
    /// How a refusal names it: the corpus, or the directory as given.
    pub shown: String,
    pub entries: Vec<LibraryEntry>,
    pub skipped: Vec<Skipped>,
    /// The layer's symbol sets (spec 1965), one per library.
    pub symbols: Vec<symbols::LibrarySymbols>,
    /// The layer's CPE entries (spec 1967), one per slug.
    pub cpes: Vec<cpe::CpeEntry>,
}

/// What a local source contributed (C332's `sources`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceReport {
    pub source: String,
    pub added: Vec<String>,
    pub overrides: Vec<String>,
}

/// Why a catalog could not be built. Each names the source and the entry.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IdentityError {
    #[error("{from}: entry {slug:?} appears twice")]
    DuplicateSlug { from: String, slug: String },
    #[error("{from}: entry {slug:?} has prefix {prefix:?}, which overlaps entry {other:?}'s {other_prefix:?}")]
    PrefixOverlap { from: String, slug: String, prefix: String, other: String, other_prefix: String },
    #[error("{from}: entry {slug:?}: sample {text:?} {problem}")]
    Sample { from: String, slug: String, text: String, problem: String },
    /// Spec 1965 (FR-004): two libraries' symbol sets share a symbol, so a
    /// file defining it could be either.
    #[error("{from}: library {slug:?}'s symbol set shares {symbol:?} with library {other:?}'s")]
    SymbolOverlap { from: String, slug: String, other: String, symbol: String },
}

/// One library's symbol sets in use (spec 1965), after layering.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolLibrary {
    pub slug: String,
    pub sets: Vec<symbols::SymbolSet>,
    /// The local source the sets came from (`local:<12-hex>`); `None` for
    /// the corpus in use (C333).
    pub origin: Option<String>,
    /// Spec 1966: the release series its symbols place a file in. It travels
    /// with the symbols file, so a local source replacing the file replaces
    /// it, or leaves none.
    pub versions: Option<symbols::SeriesTable>,
}

/// The entries in use for one scan, after layering.
#[derive(Debug, Default)]
pub struct IdentityCatalog {
    /// Sorted by slug, so iteration order is stable.
    entries: Vec<LibraryEntry>,
    by_slug: HashMap<String, usize>,
    /// Entry indexes by the first byte of their banner prefix.
    by_first_byte: Vec<Vec<usize>>,
    /// Every anchor symbol any entry names, sorted and unique.
    anchor_symbols: Vec<String>,
    /// What `.strtab` must contain before `.symtab` is read for anchors.
    symbol_gates: Vec<String>,
    /// Spec 1965: libraries with symbol sets, sorted by slug.
    symbol_libraries: Vec<SymbolLibrary>,
    /// Every name of each library: its entry's, then its symbol file's.
    names: HashMap<String, Vec<String>>,
    /// Spec 1967: the CPE pairs in use for each slug, primary first.
    cpes: HashMap<String, Vec<(String, String)>>,
    /// Spec 1967: every slug that lists each name, each slug counting as
    /// its own name; sorted. The CPE lookup's third step reads it.
    by_name: HashMap<String, Vec<String>>,
    /// The corpus in use (C332).
    corpus: record::CorpusInfo,
    /// How a refusal names each entry's source, by entry index.
    shown: Vec<String>,
    sources: Vec<SourceReport>,
    skipped: Vec<Skipped>,
}

impl IdentityCatalog {
    /// Layers `layers` in order (data-model "Source"): a later entry with a
    /// new slug adds a library, one with an existing slug overrides it. A
    /// duplicate slug within one layer, or two prefixes where one equals or
    /// begins the other, is refused (FR-015, research R4).
    pub fn build(layers: Vec<Layer>) -> Result<IdentityCatalog, IdentityError> {
        // slug -> (entry, source, how a refusal names it, layer position)
        let mut by_slug: BTreeMap<String, (LibraryEntry, String, String, usize)> = BTreeMap::new();
        // Spec 1965: slug -> (sets, source, how a refusal names it, layer position)
        let mut symbols_by_slug: BTreeMap<String, (symbols::LibrarySymbols, String, String, usize)> = BTreeMap::new();
        // Spec 1967: slug -> pairs. A later layer replaces a slug's pairs whole.
        let mut cpes_by_slug: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        let mut sources = Vec::new();
        let mut skipped = Vec::new();
        for (position, layer) in layers.into_iter().enumerate() {
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            for e in &layer.entries {
                if !seen.insert(e.slug.as_str()) {
                    return Err(IdentityError::DuplicateSlug { from: layer.shown.clone(), slug: e.slug.clone() });
                }
            }
            let mut seen_symbols: BTreeSet<&str> = BTreeSet::new();
            for l in &layer.symbols {
                if !seen_symbols.insert(l.slug.as_str()) {
                    return Err(IdentityError::DuplicateSlug { from: layer.shown.clone(), slug: l.slug.clone() });
                }
            }
            let mut seen_cpes: BTreeSet<&str> = BTreeSet::new();
            for c in &layer.cpes {
                if !seen_cpes.insert(c.slug.as_str()) {
                    return Err(IdentityError::DuplicateSlug { from: layer.shown.clone(), slug: c.slug.clone() });
                }
            }
            let mut report = SourceReport { source: layer.source.clone(), added: Vec::new(), overrides: Vec::new() };
            // A slug the layer brings as an entry, symbol sets, CPE pairs or
            // any of them is added when no earlier layer had it, else an
            // override.
            let known = |slug: &str| {
                by_slug.contains_key(slug) || symbols_by_slug.contains_key(slug) || cpes_by_slug.contains_key(slug)
            };
            let brought: BTreeSet<String> = layer
                .entries
                .iter()
                .map(|e| e.slug.clone())
                .chain(layer.symbols.iter().map(|l| l.slug.clone()))
                .chain(layer.cpes.iter().map(|c| c.slug.clone()))
                .collect();
            for slug in brought {
                if known(&slug) {
                    report.overrides.push(slug);
                } else {
                    report.added.push(slug);
                }
            }
            for e in layer.entries {
                let slug = e.slug.clone();
                by_slug.insert(slug, (e, layer.source.clone(), layer.shown.clone(), position));
            }
            for l in layer.symbols {
                let slug = l.slug.clone();
                symbols_by_slug.insert(slug, (l, layer.source.clone(), layer.shown.clone(), position));
            }
            for c in layer.cpes {
                cpes_by_slug.insert(c.slug, c.pairs.into_iter().map(|p| (p.vendor, p.product)).collect());
            }
            skipped.extend(layer.skipped);
            if layer.source != "corpus" {
                report.added.sort();
                report.overrides.sort();
                sources.push(report);
            }
        }
        // Prefix overlaps across everything layered (research R4). The
        // refusal names the entry from the later source: the one whose
        // arrival made the overlap.
        let banners: Vec<(&str, &str, &str, usize)> = by_slug
            .values()
            .filter_map(|(e, _, shown, position)| {
                e.banner.as_ref().map(|b| (e.slug.as_str(), b.prefix.as_str(), shown.as_str(), *position))
            })
            .collect();
        for (i, a) in banners.iter().enumerate() {
            for b in &banners[i + 1..] {
                if a.1.starts_with(b.1) || b.1.starts_with(a.1) {
                    let (blamed, other) = if a.3 >= b.3 { (a, b) } else { (b, a) };
                    return Err(IdentityError::PrefixOverlap {
                        from: blamed.2.to_string(),
                        slug: blamed.0.to_string(),
                        prefix: blamed.1.to_string(),
                        other: other.0.to_string(),
                        other_prefix: other.1.to_string(),
                    });
                }
            }
        }
        // Spec 1965 (FR-004): no symbol in two libraries' sets, across
        // everything layered. The refusal names the library from the later
        // source, as the prefix check does.
        let mut owner: BTreeMap<&str, (&str, &str, usize)> = BTreeMap::new();
        for (slug, (l, _, shown, position)) in &symbols_by_slug {
            for set in &l.sets {
                for symbol in &set.defined {
                    match owner.get(symbol.as_str()) {
                        Some((other, other_shown, other_position)) if *other != slug.as_str() => {
                            let (blamed, blamed_shown, other) = if *position >= *other_position {
                                (slug.as_str(), shown.as_str(), *other)
                            } else {
                                (*other, *other_shown, slug.as_str())
                            };
                            return Err(IdentityError::SymbolOverlap {
                                from: blamed_shown.to_string(),
                                slug: blamed.to_string(),
                                other: other.to_string(),
                                symbol: symbol.clone(),
                            });
                        }
                        _ => {
                            owner.insert(symbol, (slug, shown, *position));
                        }
                    }
                }
            }
        }
        let mut catalog = IdentityCatalog { by_first_byte: vec![Vec::new(); 256], sources, ..IdentityCatalog::default() };
        for (slug, (entry, ..)) in &by_slug {
            catalog.names.insert(slug.clone(), entry.names.clone());
        }
        for (slug, (l, source, _, _)) in symbols_by_slug {
            let names = catalog.names.entry(slug.clone()).or_default();
            for n in &l.names {
                if !names.contains(n) {
                    names.push(n.clone());
                }
            }
            if names.is_empty() {
                names.push(slug.clone());
            }
            catalog.symbol_libraries.push(SymbolLibrary {
                slug,
                sets: l.sets,
                origin: (source != "corpus").then_some(source),
                versions: l.versions,
            });
        }
        skipped.sort();
        catalog.skipped = skipped;
        catalog.cpes = cpes_by_slug.into_iter().collect();
        for (slug, names) in &catalog.names {
            for name in std::iter::once(slug).chain(names) {
                let slugs = catalog.by_name.entry(name.clone()).or_default();
                if !slugs.contains(slug) {
                    slugs.push(slug.clone());
                }
            }
        }
        for slugs in catalog.by_name.values_mut() {
            slugs.sort();
        }
        let mut symbols: BTreeSet<String> = BTreeSet::new();
        for (slug, (mut entry, source, shown, _)) in by_slug {
            let index = catalog.entries.len();
            if let Some(b) = &entry.banner {
                if let Some(first) = b.prefix.as_bytes().first() {
                    catalog.by_first_byte[usize::from(*first)].push(index);
                }
            }
            if let Some(AnchorSpec { evidence: AnchorEvidence::Symbols(s), .. }) = &entry.anchor {
                symbols.extend(s.iter().cloned());
            }
            entry.origin = (source != "corpus").then_some(source);
            catalog.by_slug.insert(slug, index);
            catalog.entries.push(entry);
            catalog.shown.push(shown);
        }
        catalog.anchor_symbols = symbols.into_iter().collect();
        catalog.symbol_gates = symbol_gates(&catalog.anchor_symbols);
        Ok(catalog)
    }

    /// Every entry, sorted by slug.
    #[cfg(test)]
    pub fn entries(&self) -> &[LibraryEntry] {
        &self.entries
    }

    pub fn get(&self, slug: &str) -> Option<&LibraryEntry> {
        self.by_slug.get(slug).map(|i| &self.entries[*i])
    }

    /// The entries whose banner prefix starts with `byte`.
    pub fn banners_starting_with(&self, byte: u8) -> impl Iterator<Item = &LibraryEntry> {
        self.by_first_byte.get(usize::from(byte)).into_iter().flatten().map(move |i| &self.entries[*i])
    }

    /// Every library, in slug order.
    pub fn libraries(&'static self) -> impl Iterator<Item = CuratedLibrary> {
        self.entries.iter().map(CuratedLibrary::of)
    }

    /// The library whose slug is `slug`. Names other than the slug are not
    /// slugs: `library("ncursesw")` is `None`.
    pub fn library(&'static self, slug: &str) -> Option<CuratedLibrary> {
        self.get(slug).map(CuratedLibrary::of)
    }

    /// [`build`](Self::build), kept for the process, then every sample of
    /// every entry checked through the engine (FR-003, FR-015): it must
    /// identify its entry at its version, and no other entry.
    #[cfg(test)]
    pub fn load(layers: Vec<Layer>) -> Result<&'static IdentityCatalog, IdentityError> {
        IdentityCatalog::load_with(record::CorpusInfo::default(), layers)
    }

    /// [`load`](Self::load), recording `corpus` as the corpus in use.
    pub fn load_with(corpus: record::CorpusInfo, layers: Vec<Layer>) -> Result<&'static IdentityCatalog, IdentityError> {
        let mut built = IdentityCatalog::build(layers)?;
        built.corpus = corpus;
        let catalog: &'static IdentityCatalog = Box::leak(Box::new(built));
        for (i, lib) in catalog.libraries().enumerate() {
            for sample in &lib.entry().evidence.samples {
                let found = super::version_strings::sample_identifications(catalog, lib, sample);
                let problem = if let Some((other, v)) = found.iter().find(|(slug, _)| *slug != lib.slug()) {
                    Some(format!("also identifies {other:?} at {v:?}"))
                } else if !found.iter().any(|(_, v)| *v == sample.version) {
                    let got: Vec<&str> = found.iter().map(|(_, v)| v.as_str()).collect();
                    Some(format!("does not identify version {:?} (got {got:?})", sample.version))
                } else {
                    None
                };
                if let Some(problem) = problem {
                    return Err(IdentityError::Sample {
                        from: catalog.shown[i].clone(),
                        slug: lib.slug().to_string(),
                        text: sample.text.clone(),
                        problem,
                    });
                }
            }
        }
        Ok(catalog)
    }

    /// Every anchor symbol any entry names.
    #[cfg(test)]
    pub fn anchor_symbols(&self) -> &[String] {
        &self.anchor_symbols
    }

    pub fn is_anchor_symbol(&self, name: &str) -> bool {
        self.anchor_symbols.binary_search_by(|s| s.as_str().cmp(name)).is_ok()
    }

    /// Substrings of which `.strtab` must hold one before `.symtab` is read
    /// for anchor symbols (spec 1647).
    pub fn symbol_gates(&self) -> &[String] {
        &self.symbol_gates
    }

    /// The local source an entry came from (`local:<digest>`), if any.
    #[cfg(test)]
    pub fn origin(&self, slug: &str) -> Option<&str> {
        self.get(slug)?.origin.as_deref()
    }

    /// Spec 1965: every library with symbol sets, in slug order.
    pub fn symbol_libraries(&self) -> &[SymbolLibrary] {
        &self.symbol_libraries
    }

    /// Spec 1965: every name of library `slug`, its entry's and then its
    /// symbol file's (spec 1685's record names); empty for an unknown slug.
    pub fn names(&self, slug: &str) -> &[String] {
        self.names.get(slug).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Spec 1965 (census, T039): whether two or more libraries list `name`
    /// (OpenSSL's and LibreSSL's `libssl`). Such a name cannot say which
    /// library a record is, so reconciliation joins neither through it.
    pub fn shares_name(&self, name: &str) -> bool {
        self.names.values().filter(|ns| ns.iter().any(|n| n == name)).take(2).count() > 1
    }

    /// Spec 1967: the CPE pairs for `slug`, primary first.
    pub fn cpe_pairs(&self, slug: &str) -> Option<&[(String, String)]> {
        self.cpes.get(slug).map(Vec::as_slice)
    }

    /// Spec 1967: the one library that lists `name` (a library's slug
    /// counts as its name); `None` when no library or several do.
    pub fn only_library_named(&self, name: &str) -> Option<&str> {
        match self.by_name.get(name).map(Vec::as_slice) {
            Some([one]) => Some(one.as_str()),
            _ => None,
        }
    }

    /// Spec 1969 (#2005): [`Self::only_library_named`], ignoring ASCII case.
    /// A pkg-config `Name:` is written as the project spells itself
    /// (`LibreSSL`), while the corpus lists `libressl`. Every name that matches
    /// ignoring case counts, so `Name` and `name` listed by two libraries
    /// still name none.
    pub fn only_library_named_ignoring_case(&self, name: &str) -> Option<&str> {
        let mut found: Option<&str> = None;
        for (listed, slugs) in &self.by_name {
            if !listed.eq_ignore_ascii_case(name) {
                continue;
            }
            for slug in slugs {
                match found {
                    None => found = Some(slug.as_str()),
                    Some(f) if f == slug => {}
                    Some(_) => return None,
                }
            }
        }
        found
    }

    /// The corpus in use: commit, date and origin (C332).
    pub fn corpus(&self) -> &record::CorpusInfo {
        &self.corpus
    }

    pub fn sources(&self) -> &[SourceReport] {
        &self.sources
    }

    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }
}

/// Spec 1967 (FR-013): why a commit with no `cpe/` is refused. It names the
/// embedded snapshot's commit, which every waybill reading CPE data embeds
/// with its `cpe/`.
fn no_cpe_data(commit: &str) -> String {
    let embedded = decode::snapshot_info().map(|i| i.commit).unwrap_or_default();
    format!(
        "identity corpus commit {} has no CPE data (cpe/), which this waybill reads its curated CPEs from; \
         use {} (the embedded snapshot) or a later commit",
        short(commit),
        short(&embedded)
    )
}

/// At most the first 12 characters of a commit, for messages.
pub fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// A cached commit as the corpus layer, with its date.
fn cached_layer(root: &std::path::Path, commit: &str) -> Result<(Layer, Option<String>), String> {
    let cached = cache::read(root, commit)?;
    let shown = format!("the identity corpus at {}", short(commit));
    let layer = decode::layer_from_files(&cached.files.libraries, cached.files.symbols.as_ref(), cached.files.cpe.as_ref(), "corpus", &shown)
        .map_err(|e| format!("{shown}: {e}"))?;
    Ok((layer, cached.date))
}

/// Fetches the commit `rev` names (`None`: the newest) into the cache,
/// checked before it is stored: a format version this waybill cannot read,
/// an entry that does not decode or a sample that fails refuses it, and the
/// cache is unchanged. Not fetched again when already cached.
pub fn fetch_into_cache(root: &std::path::Path, rev: Option<&str>) -> Result<fetch::Commit, String> {
    let endpoints = fetch::Endpoints::from_env();
    let commit = fetch::commit(&endpoints, rev).map_err(|e| e.to_string())?;
    store_commit(root, &endpoints, &commit)?;
    Ok(commit)
}

fn store_commit(root: &std::path::Path, endpoints: &fetch::Endpoints, commit: &fetch::Commit) -> Result<(), String> {
    if cache::is_complete(root, &commit.sha) {
        return Ok(());
    }
    let files = fetch::corpus_files(endpoints, &commit.sha).map_err(|e| e.to_string())?;
    // Spec 1967 (FR-013): waybill holds no CPE pairs of its own, so a commit
    // from before the CPE data is refused, never used without them.
    if files.cpe.is_none() {
        return Err(no_cpe_data(&commit.sha));
    }
    let shown = format!("the identity corpus at {}", short(&commit.sha));
    let layer = decode::layer_from_files(&files.libraries, files.symbols.as_ref(), files.cpe.as_ref(), "corpus", &shown)
        .map_err(|e| format!("{shown}: {e}"))?;
    let info = record::CorpusInfo { commit: commit.sha.clone(), date: commit.date.clone(), origin: record::Origin::Cache };
    IdentityCatalog::load_with(info, vec![layer]).map_err(|e| e.to_string())?;
    cache::store(root, &commit.sha, commit.date.as_deref(), &files)
}

/// The corpus layer a scan uses and what C332 says of it; `None` is the
/// embedded snapshot (data-model "Cache state"). `--corpus-rev` wins; then
/// `current.json`; a cache that cannot be read falls back to the snapshot
/// with a WARN (FR-019).
fn corpus_in_use(rev: Option<&str>, offline: bool) -> Result<Option<(Layer, record::CorpusInfo)>, String> {
    let root = cache::root();
    if let Some(rev) = rev {
        if !fetch::is_commit_like(rev) {
            return Err(format!("--corpus-rev {rev:?}: not a commit (4 to 40 lowercase hex digits)"));
        }
        let commit = match cache::find(&root, rev) {
            Some(c) if cache::is_complete(&root, &c) => c,
            // Spec 1965: an older waybill's entry is fetched again, as an
            // uncached commit is, or refused offline.
            Some(c) if offline => {
                return Err(format!(
                    "--corpus-rev {rev}: {} in the identity cache at {}, and --offline forbids fetching it again; run `waybill corpus update --rev {rev}` first",
                    cache::OLDER_ENTRY.split(';').next().unwrap_or("cached by an older waybill"),
                    root.join(c).display()
                ))
            }
            Some(c) => fetch_into_cache(&root, Some(&c)).map_err(|e| format!("--corpus-rev {rev}: {e}"))?.sha,
            None if offline => {
                return Err(format!(
                    "--corpus-rev {rev}: not in the identity cache at {}, and --offline forbids fetching it; run `waybill corpus update --rev {rev}` first",
                    root.display()
                ))
            }
            None => fetch_into_cache(&root, Some(rev)).map_err(|e| format!("--corpus-rev {rev}: {e}"))?.sha,
        };
        let (layer, date) = cached_layer(&root, &commit).map_err(|e| format!("--corpus-rev {rev}: {e}"))?;
        return Ok(Some((layer, record::CorpusInfo { commit, date, origin: record::Origin::Rev })));
    }
    let fallback = |reason: &str| {
        let embedded = decode::snapshot_info().map(|i| i.commit).unwrap_or_default();
        tracing::warn!(
            target: "waybill::scan_fs::binary::identity",
            "identity corpus cache at {} is unusable ({reason}); using the embedded snapshot {}",
            root.display(),
            short(&embedded)
        );
    };
    match cache::current(&root) {
        Ok(None) => Ok(None),
        Ok(Some(current)) => match cached_layer(&root, &current.commit) {
            Ok((layer, date)) => {
                Ok(Some((layer, record::CorpusInfo { commit: current.commit, date, origin: record::Origin::Cache })))
            }
            Err(reason) => {
                fallback(&reason);
                Ok(None)
            }
        },
        Err(reason) => {
            fallback(&reason);
            Ok(None)
        }
    }
}

/// The catalog a scan uses (spec 1962): the corpus in use (`--corpus-rev`,
/// else what `waybill corpus update` took, else the embedded snapshot),
/// then each local source in order. A refusal names the source
/// (`--corpus-source <dir>`, `--corpus-rev <rev>`) and the entry.
pub fn for_scan(rev: Option<&str>, offline: bool, sources: &[std::path::PathBuf]) -> Result<&'static IdentityCatalog, String> {
    let corpus = corpus_in_use(rev, offline)?;
    if corpus.is_none() && sources.is_empty() {
        return Ok(embedded());
    }
    let (corpus_layer, info) = match corpus {
        Some(c) => c,
        None => (decode::snapshot_layer()?, decode::snapshot_info()?),
    };
    let mut layers = vec![corpus_layer];
    for dir in sources {
        let shown = format!("--corpus-source {}", dir.display());
        let mut layer = decode::layer_from_dir(dir).map_err(|e| format!("{shown}: {e}"))?;
        layer.shown = shown;
        layers.push(layer);
    }
    IdentityCatalog::load_with(info, layers).map_err(|e| e.to_string())
}

/// What `waybill corpus status` reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub info: record::CorpusInfo,
    pub age_days: Option<i64>,
    pub cache_dir: std::path::PathBuf,
}

/// Days from `date` (RFC 3339) to `now`.
fn age_days(date: Option<&str>, now: chrono::DateTime<chrono::Utc>) -> Option<i64> {
    let d = chrono::DateTime::parse_from_rfc3339(date?).ok()?;
    Some((now - d.with_timezone(&chrono::Utc)).num_days())
}

/// The corpus scans on this machine use, without the network: what
/// `waybill corpus update` took when its cache is readable, else the
/// embedded snapshot.
pub fn status(now: chrono::DateTime<chrono::Utc>) -> Status {
    let root = cache::root();
    let cached = cache::current(&root)
        .ok()
        .flatten()
        .and_then(|c| cache::read(&root, &c.commit).ok().map(|cached| (c.commit, cached.date)));
    let info = match cached {
        Some((commit, date)) => record::CorpusInfo { commit, date, origin: record::Origin::Cache },
        None => decode::snapshot_info().unwrap_or_default(),
    };
    Status { age_days: age_days(info.date.as_deref(), now), info, cache_dir: root }
}

/// What `waybill corpus update` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Updated {
    /// Scans now use `new`.
    Changed { old: String, new: String, date: Option<String> },
    /// Already in use; nothing written.
    Current { commit: String, date: Option<String> },
}

/// `waybill corpus update [--rev]`: fetches the newest commit, or `rev`,
/// checks it, stores it and makes it the one scans use. Refused under
/// `--offline` and on any failure, with `current.json` unchanged.
pub fn update(rev: Option<&str>, offline: bool, now: chrono::DateTime<chrono::Utc>) -> Result<Updated, String> {
    if offline {
        return Err("`waybill corpus update` fetches from the identity corpus repository; --offline forbids it".into());
    }
    let root = cache::root();
    let old = status(now).info.commit;
    let endpoints = fetch::Endpoints::from_env();
    let commit = fetch::commit(&endpoints, rev).map_err(|e| e.to_string())?;
    if commit.sha == old {
        return Ok(Updated::Current { commit: commit.sha, date: commit.date });
    }
    store_commit(&root, &endpoints, &commit)?;
    cache::write_current(
        &root,
        &cache::Current { commit: commit.sha.clone(), date: commit.date.clone(), fetched_at: now.to_rfc3339() },
    )?;
    Ok(Updated::Changed { old, new: commit.sha, date: commit.date })
}

/// `WAYBILL_CORPUS_STALE_DAYS`: the age past which a scan notes the
/// corpus in use is old (research R12). 90 by default; 0 turns it off.
pub const STALE_DAYS_ENV: &str = "WAYBILL_CORPUS_STALE_DAYS";

/// The one-line INFO note for a scan using a corpus older than the
/// threshold (FR-020). From the data's own date; no network.
pub fn staleness_note(info: &record::CorpusInfo, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let threshold = std::env::var(STALE_DAYS_ENV).ok().and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(90);
    let age = age_days(info.date.as_deref(), now)?;
    (threshold > 0 && age > threshold).then(|| {
        format!("identity corpus {} is {age} days old; `waybill corpus update` fetches newer data", short(&info.commit))
    })
}

/// The anchor symbols' common prefix when it is at least four bytes (one
/// search, as spec 1647's `lzma_version_` was), else each symbol.
fn symbol_gates(symbols: &[String]) -> Vec<String> {
    let Some(first) = symbols.first() else { return Vec::new() };
    let common = symbols.iter().skip(1).fold(first.len(), |n, s| {
        first.bytes().zip(s.bytes()).take(n).take_while(|(a, b)| a == b).count()
    });
    if common >= 4 {
        vec![first[..common].to_string()]
    } else {
        symbols.to_vec()
    }
}

/// The catalog of the embedded snapshot, loaded once. A snapshot that does
/// not decode or load leaves an empty catalog and an error log; a test
/// keeps that from shipping (`s1962_the_snapshot_loads`).
pub fn embedded() -> &'static IdentityCatalog {
    static CATALOG: std::sync::OnceLock<&'static IdentityCatalog> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| match decode::snapshot_layer().and_then(|l| {
        IdentityCatalog::load_with(decode::snapshot_info()?, vec![l]).map_err(|e| e.to_string())
    }) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(target: "waybill::scan_fs::binary::identity", error = %e, "the embedded identity snapshot does not load; no curated library will be identified");
            Box::leak(Box::default())
        }
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    pub fn banner_entry(slug: &str, prefix: &str) -> LibraryEntry {
        LibraryEntry {
            slug: slug.into(),
            names: vec![slug.into()],
            banner: Some(Banner {
                prefix: prefix.into(),
                grammar: Grammar::DottedTriple,
                boundary: BannerBoundary::NulOnly,
                leading_space: false,
                terminator: Terminator::None,
            }),
            anchor: None,
            origin: None,
            evidence: Evidence {
                provenance: vec!["waybill-fixture".into()],
                observed: Vec::new(),
                samples: vec![Sample { text: format!("{prefix}1.2.3"), version: "1.2.3".into() }],
                alias_sources: BTreeMap::new(),
            },
        }
    }

    fn layer(source: &str, entries: Vec<LibraryEntry>) -> Layer {
        Layer { source: source.into(), shown: source.into(), entries, symbols: Vec::new(), skipped: Vec::new(), cpes: Vec::new() }
    }

    #[test]
    fn s1962_grammar_texts_round_trip() {
        for g in Grammar::ALL {
            assert_eq!(Grammar::parse(g.as_str()), Some(g));
        }
        assert_eq!(Grammar::parse("waybill-fixture"), None);
        assert_eq!(Grammar::ALL.iter().filter(|g| g.is_candidate()).count(), 3);
    }

    #[test]
    fn s1962_layering_adds_overrides_and_refuses() {
        let corpus = layer("corpus", vec![banner_entry("zlib", "deflate "), banner_entry("expat", "expat_")]);
        let local = layer("local:0123456789ab", vec![banner_entry("zlib", "zlib "), banner_entry("waybill-fixture", "WaybillFixture ")]);
        let c = IdentityCatalog::build(vec![corpus.clone(), local]).unwrap();
        assert_eq!(c.entries().iter().map(|e| e.slug.as_str()).collect::<Vec<_>>(), ["expat", "waybill-fixture", "zlib"]);
        assert_eq!(c.get("zlib").unwrap().banner.as_ref().unwrap().prefix, "zlib ", "the later source overrides");
        assert_eq!(
            c.sources(),
            [SourceReport { source: "local:0123456789ab".into(), added: vec!["waybill-fixture".into()], overrides: vec!["zlib".into()] }]
        );
        assert_eq!(c.origin("zlib"), Some("local:0123456789ab"));
        assert_eq!(c.origin("expat"), None);
        assert_eq!(c.banners_starting_with(b'W').map(|e| e.slug.as_str()).collect::<Vec<_>>(), ["waybill-fixture"]);

        let dup = layer("local:aa", vec![banner_entry("x", "X "), banner_entry("x", "Y ")]);
        assert_eq!(
            IdentityCatalog::build(vec![dup]).unwrap_err(),
            IdentityError::DuplicateSlug { from: "local:aa".into(), slug: "x".into() }
        );
        let overlap = layer("local:bb", vec![banner_entry("pcre-fixture", "deflate 2 ")]);
        let e = IdentityCatalog::build(vec![corpus.clone(), overlap]).unwrap_err();
        assert_eq!(
            e,
            IdentityError::PrefixOverlap {
                from: "local:bb".into(),
                slug: "pcre-fixture".into(),
                prefix: "deflate 2 ".into(),
                other: "zlib".into(),
                other_prefix: "deflate ".into(),
            },
            "the later source's entry is named"
        );
        let equal = layer("local:cc", vec![banner_entry("other", "deflate ")]);
        assert!(matches!(IdentityCatalog::build(vec![corpus, equal]).unwrap_err(), IdentityError::PrefixOverlap { .. }));
    }

    /// The embedded snapshot decodes, builds and passes its own samples:
    /// `embedded()` would otherwise fall back to an empty catalog.
    #[test]
    fn s1962_the_snapshot_loads() {
        let layer = decode::snapshot_layer().unwrap();
        assert!(layer.skipped.is_empty(), "{:?}", layer.skipped);
        let c = IdentityCatalog::load(vec![layer]).unwrap();
        assert_eq!(c.entries().len(), 18);
        assert_eq!(embedded().entries().len(), 18);
        assert_eq!(c.anchor_symbols(), ["lzma_version_number", "lzma_version_string"]);
        assert_eq!(c.symbol_gates(), ["lzma_version_"], "spec 1647's one search");
        assert!(c.is_anchor_symbol("lzma_version_string") && !c.is_anchor_symbol("lzma_version_"));
    }

    /// SC-005, generated over the embedded snapshot (no list of libraries
    /// to forget): each sample identifies its own entry at its version and
    /// nothing else; no prefix equals or begins another; an anchored entry
    /// has a candidate grammar and no banner; every name but the slug has a
    /// source.
    #[test]
    fn s1962_every_entry_passes_its_generated_checks() {
        let c = embedded();
        assert_eq!(c.entries().len(), 18);
        for lib in c.libraries() {
            let e = lib.entry();
            assert!(!e.evidence.samples.is_empty(), "{}", e.slug);
            for sample in &e.evidence.samples {
                let got = super::super::version_strings::sample_identifications(c, lib, sample);
                assert_eq!(got, [(e.slug.as_str(), sample.version.clone())], "{}: {:?}", e.slug, sample.text);
            }
            match (&e.banner, &e.anchor) {
                (Some(_), None) => {}
                (None, Some(a)) => assert!(a.candidate.is_candidate(), "{}", e.slug),
                _ => panic!("{}: exactly one of banner and anchor", e.slug),
            }
            for name in &e.names[1..] {
                assert!(e.evidence.alias_sources.contains_key(name), "{}: {name} has no source", e.slug);
            }
        }
        let prefixes: Vec<&str> = c.entries().iter().filter_map(|e| e.banner.as_ref().map(|b| b.prefix.as_str())).collect();
        assert_eq!(prefixes.len(), 15);
        for (i, a) in prefixes.iter().enumerate() {
            for (j, b) in prefixes.iter().enumerate() {
                assert!(i == j || !b.starts_with(a), "{a:?} begins {b:?}");
            }
        }
    }

    #[test]
    fn s1962_symbol_gates() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(symbol_gates(&[]), Vec::<String>::new());
        assert_eq!(symbol_gates(&v(&["abcdef"])), v(&["abcdef"]));
        assert_eq!(symbol_gates(&v(&["xy_one", "xy_two"])), v(&["xy_one", "xy_two"]), "a 3-byte prefix is too short");
        assert_eq!(symbol_gates(&v(&["zstd_ver_a", "zstd_ver_b"])), v(&["zstd_ver_"]));
    }

    #[test]
    fn s1962_a_failing_sample_refuses_the_catalog() {
        let corpus = decode::snapshot_layer().unwrap();
        let mut wrong = banner_entry("waybill-fixture", "WaybillFixture ");
        wrong.evidence.samples = vec![Sample { text: "WaybillFixture 1.2.3".into(), version: "9.9.9".into() }];
        let e = IdentityCatalog::load(vec![corpus.clone(), layer("local:0123456789ab", vec![wrong])]).unwrap_err();
        assert!(e.to_string().starts_with("local:0123456789ab: entry \"waybill-fixture\": sample"), "{e}");
        assert!(e.to_string().contains("does not identify version \"9.9.9\""), "{e}");
        let mut other = banner_entry("waybill-fixture", "WaybillFixture ");
        other.evidence.samples = vec![Sample { text: "OpenSSL 3.0.11 19 Sep 2023".into(), version: "3.0.11".into() }];
        let e = IdentityCatalog::load(vec![corpus, layer("local:0123456789ab", vec![other])]).unwrap_err();
        assert!(e.to_string().contains("also identifies \"openssl\""), "{e}");
    }

    #[test]
    fn s1962_anchor_symbols_are_collected() {
        let mut e = banner_entry("liblzma", "unused ");
        e.banner = None;
        e.anchor = Some(AnchorSpec {
            evidence: AnchorEvidence::Symbols(vec!["lzma_version_string".into(), "lzma_version_number".into()]),
            candidate: Grammar::TriplePrerelease,
            census_without_anchor: false,
        });
        let c = IdentityCatalog::build(vec![layer("corpus", vec![e])]).unwrap();
        assert_eq!(c.anchor_symbols(), ["lzma_version_number", "lzma_version_string"]);
    }

    /// A symbol-set layer for slug `slug`, from JSON through the decoder.
    fn symbols_layer(source: &str, libs: &[(&str, &[&str], &[&str])]) -> Layer {
        let mut files = BTreeMap::new();
        let entries: Vec<serde_json::Value> =
            libs.iter().map(|(slug, ..)| serde_json::json!({"slug": slug, "path": format!("{slug}.json")})).collect();
        files.insert("index.json".to_string(), serde_json::to_vec(&serde_json::json!({"version": 1, "entries": entries})).unwrap());
        for (slug, names, defined) in libs {
            let doc = serde_json::json!({"slug": slug, "names": names, "symbols": [{
                "file": "libwaybill-fixture", "defined": defined, "min_share": 0.5, "builds": [],
                "curated": {"record": "r", "waybill_file": "f.rs", "waybill_file_sha256": "0".repeat(64), "required": 1}}]});
            files.insert(format!("{slug}.json"), serde_json::to_vec(&doc).unwrap());
        }
        let mut l = layer(source, Vec::new());
        l.symbols = symbols::decode_symbols(&files).unwrap();
        l
    }

    /// Spec 1965 (T012, FR-004): sets of two libraries may not share a
    /// symbol; one library's own sets may.
    fn cpe_layer(source: &str, rows: &[(&str, &[&str])]) -> Layer {
        let mut l = layer(source, Vec::new());
        l.cpes = rows
            .iter()
            .map(|(slug, vendors)| cpe::CpeEntry {
                slug: (*slug).into(),
                pairs: vendors
                    .iter()
                    .map(|v| cpe::CpePair {
                        vendor: (*v).into(),
                        product: (*slug).into(),
                        evidence: cpe::PairEvidence {
                            dictionary_entries: 1,
                            observed: "2026-12-16".into(),
                            dictionary_evidence: "e".into(),
                            title_evidence: "t".into(),
                        },
                    })
                    .collect(),
            })
            .collect();
        l
    }

    /// Spec 1967: a later layer replaces a slug's pairs whole, and a local
    /// source's CPE slugs count as added or overriding (C332).
    #[test]
    fn s1967_cpe_layers_replace_whole_and_are_reported() {
        let c = IdentityCatalog::build(vec![
            cpe_layer("corpus", &[("waybill-fixture-a", &["v1", "v2"]), ("waybill-fixture-b", &["v3"])]),
            cpe_layer("local:000000000001", &[("waybill-fixture-a", &["v9"]), ("waybill-fixture-c", &["v4"])]),
        ])
        .unwrap();
        let pairs = |slug: &str| c.cpe_pairs(slug).map(|p| p.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>());
        assert_eq!(pairs("waybill-fixture-a"), Some(vec!["v9"]), "replaced whole, not merged");
        assert_eq!(pairs("waybill-fixture-b"), Some(vec!["v3"]));
        assert_eq!(pairs("waybill-fixture-c"), Some(vec!["v4"]));
        assert_eq!(c.cpe_pairs("waybill-fixture-d"), None);
        assert_eq!(c.sources().len(), 1);
        assert_eq!(c.sources()[0].overrides, vec!["waybill-fixture-a".to_string()]);
        assert_eq!(c.sources()[0].added, vec!["waybill-fixture-c".to_string()]);
        // A slug twice in one layer is refused.
        let twice = cpe_layer("corpus", &[("waybill-fixture-a", &["v1"]), ("waybill-fixture-a", &["v2"])]);
        assert!(matches!(IdentityCatalog::build(vec![twice]), Err(IdentityError::DuplicateSlug { .. })));
    }

    /// Spec 1967: the name index on the embedded catalog.
    #[test]
    fn s1967_only_library_named_on_the_embedded_catalog() {
        let c = embedded();
        assert_eq!(c.only_library_named("sqlite3"), Some("sqlite"), "a name one library lists");
        assert_eq!(c.only_library_named("libpcre2-16"), Some("pcre2"));
        assert_eq!(c.only_library_named("libtls"), Some("libressl"));
        assert_eq!(c.only_library_named("zlib"), Some("zlib"), "a slug is its own name");
        assert_eq!(c.only_library_named("libcrypto"), None, "a name two libraries list");
        assert_eq!(c.only_library_named("libssl"), None);
        assert_eq!(c.only_library_named("waybill-fixture-unknown"), None);
        assert!(c.shares_name("libcrypto"), "spec 1965's guard is unchanged");
    }

    /// Spec 1969: the case-insensitive lookup `Name:` lines go through.
    #[test]
    fn s1969_only_library_named_ignoring_case() {
        let c = embedded();
        assert_eq!(c.only_library_named_ignoring_case("LibreSSL"), Some("libressl"));
        assert_eq!(c.only_library_named_ignoring_case("OpenSSL"), Some("openssl"));
        assert_eq!(c.only_library_named_ignoring_case("SQLite"), Some("sqlite"), "a listed slug, any case");
        assert_eq!(c.only_library_named_ignoring_case("sqlite3"), Some("sqlite"), "a listed name");
        assert_eq!(c.only_library_named_ignoring_case("LIBCRYPTO"), None, "a shared name, any case");
        assert_eq!(c.only_library_named_ignoring_case("GLib"), None);
        assert_eq!(c.only_library_named_ignoring_case(""), None);
        // Control: the exact-case lookup does not find the capitalised name.
        assert_eq!(c.only_library_named("LibreSSL"), None);
    }

    /// Spec 1967 (spec edge case): no name of the embedded catalog is one
    /// library's slug and another library's name, so the lookup's first and
    /// third steps never disagree about which library a name is.
    #[test]
    fn s1967_no_slug_is_another_librarys_name() {
        let c = embedded();
        let mut clashes = Vec::new();
        for (slug, names) in &c.names {
            for (other, other_names) in &c.names {
                if other != slug && other_names.contains(slug) && !names.is_empty() {
                    clashes.push(format!("{slug} is also a name of {other}"));
                }
            }
        }
        clashes.sort();
        assert!(clashes.is_empty(), "{clashes:?}");
        // CONTROL: the check finds a clash when there is one.
        let mut with = std::collections::HashMap::new();
        with.insert("a".to_string(), vec!["a".to_string()]);
        with.insert("b".to_string(), vec!["b".to_string(), "a".to_string()]);
        let found = with.iter().any(|(slug, _)| with.iter().any(|(o, ns)| o != slug && ns.contains(slug)));
        assert!(found);
    }

    #[test]
    fn s1965_overlapping_sets_are_refused_naming_both() {
        let ok = symbols_layer("corpus", &[("waybill-fixture-a", &[], &["a1", "a2"]), ("waybill-fixture-b", &[], &["b1"])]);
        assert!(IdentityCatalog::build(vec![ok.clone()]).is_ok());
        let local = symbols_layer("local:0123456789ab", &[("waybill-fixture-c", &[], &["a2", "c1"])]);
        let e = IdentityCatalog::build(vec![ok, local]).unwrap_err();
        assert_eq!(
            e,
            IdentityError::SymbolOverlap {
                from: "local:0123456789ab".into(),
                slug: "waybill-fixture-c".into(),
                other: "waybill-fixture-a".into(),
                symbol: "a2".into()
            }
        );
    }

    /// Spec 1965 (T012): a local source's sets for a slug replace the
    /// corpus's and are recorded; names are the entry's then the sets'.
    #[test]
    fn s1965_layering_names_and_origin() {
        let mut entry = banner_entry("waybill-fixture-a", "WaybillFixtureA ");
        entry.names = vec!["waybill-fixture-a".into(), "wfa".into()];
        let mut corpus = symbols_layer("corpus", &[("waybill-fixture-a", &["wfa", "libwfa"], &["a1", "a2"])]);
        corpus.entries.push(entry);
        let local = symbols_layer("local:0123456789ab", &[("waybill-fixture-a", &[], &["a9"]), ("waybill-fixture-new", &[], &["n1"])]);
        let c = IdentityCatalog::build(vec![corpus, local]).unwrap();
        let libs = c.symbol_libraries();
        assert_eq!(libs.iter().map(|l| l.slug.as_str()).collect::<Vec<_>>(), ["waybill-fixture-a", "waybill-fixture-new"]);
        assert_eq!(libs[0].sets[0].defined, ["a9"], "the local set replaces the corpus's");
        assert_eq!(libs[0].origin.as_deref(), Some("local:0123456789ab"));
        assert_eq!(c.names("waybill-fixture-a"), ["waybill-fixture-a", "wfa"], "the local file brings no names");
        assert_eq!(c.names("waybill-fixture-new"), ["waybill-fixture-new"], "a library with no names is named by its slug");
        assert_eq!(c.sources()[0].added, ["waybill-fixture-new"]);
        assert_eq!(c.sources()[0].overrides, ["waybill-fixture-a"]);
    }

    /// Spec 1965 (T012): the embedded snapshot carries the pinned commit's
    /// 24 libraries and 31 sets, with the 11 symbols-only libraries' names.
    #[test]
    fn s1965_the_embedded_catalog_has_the_symbol_sets() {
        let c = embedded();
        assert_eq!(c.symbol_libraries().len(), 24);
        assert_eq!(c.symbol_libraries().iter().map(|l| l.sets.len()).sum::<usize>(), 31);
        assert_eq!(c.names("libblkid"), ["blkid"]);
        assert_eq!(c.names("numactl"), ["numa"]);
        assert_eq!(c.names("curl"), ["curl", "libcurl"]);
        assert!(c.symbol_libraries().iter().all(|l| l.origin.is_none()));
    }

    /// Spec 1966 (T018, research R3 in-tree): every series of the embedded
    /// snapshot's OpenSSL `versions`, as a build exporting exactly that
    /// series' set, is consistent with that series alone, and gets R4's
    /// bounds (the first open below, the last open above).
    #[test]
    fn s1966_each_embedded_series_places_its_own_build() {
        let t = embedded().symbol_libraries().iter().find(|l| l.slug == "openssl").and_then(|l| l.versions.as_ref()).unwrap();
        let last = t.series.len() - 1;
        for (i, s) in t.series.iter().enumerate() {
            let defined: std::collections::HashSet<&str> = s.exported.iter().map(String::as_str).collect();
            assert_eq!(t.consistent(&defined), [i], "series {}", s.name());
            let mut want = Vec::new();
            if i > 0 {
                want.push(format!(">={}.{}.0", s.major, s.minor));
            }
            if i < last {
                let n = &t.series[i + 1];
                want.push(format!("<{}.{}.0", n.major, n.minor));
            }
            let got = t.range(&defined).unwrap();
            assert_eq!(got.range, format!("vers:generic/{}", want.join("|")), "series {}", s.name());
            assert!(got.evidence.starts_with(&format!("series {}: defines {} of the {} symbols it added", s.name(), s.added.len(), s.added.len())), "{}", got.evidence);
        }
    }

    /// Spec 1966 (T005): OpenSSL's `libcrypto` series reach the catalog, and
    /// a local source replacing the file without `versions` leaves none.
    #[test]
    fn s1966_versions_reach_the_catalog_and_travel_with_the_file() {
        let c = embedded();
        let with: Vec<&str> =
            c.symbol_libraries().iter().filter(|l| l.versions.is_some()).map(|l| l.slug.as_str()).collect();
        assert_eq!(with, ["openssl"]);
        let t = c.symbol_libraries().iter().find(|l| l.slug == "openssl").and_then(|l| l.versions.as_ref()).unwrap();
        assert_eq!(t.file, "libcrypto");
        assert_eq!(t.series.iter().map(symbols::Series::name).collect::<Vec<_>>(),
            ["1.1", "3.0", "3.1", "3.2", "3.3", "3.4", "3.5", "3.6", "4.0", "4.1"]);
        assert_eq!(t.known.len(), 6062, "research R3");

        let snapshot = decode::snapshot_layer().unwrap();
        let local = symbols_layer("local:0123456789ab", &[("openssl", &[], &["waybill_fixture_only_symbol"])]);
        let c = IdentityCatalog::build(vec![snapshot, local]).unwrap();
        let o = c.symbol_libraries().iter().find(|l| l.slug == "openssl").unwrap();
        assert!(o.versions.is_none(), "the local file has no versions");
    }
}
