//! Spec 1703 (#1484): which catalogers a scan runs.
//!
//! **The default set** (FR-006a) is every cataloger no flag keeps out:
//! `--no-package-db`, `--file-inventory=off` and the absence of
//! `--nix-closure` each keep some out (`measurements/flags.md`), and a
//! cataloger kept out is not produced and not recorded. `--catalogers
//! <terms>` replaces it (bare terms) or edits it in order (`+term`,
//! `-term`). A term is an identifier or a `key:value` tag.
//!
//! **Spec 1956:** `--no-binary-scan` does not keep catalogers out. It
//! *removes* its catalogers after the terms, so they are deselected and
//! recorded as `--catalogers` would record them (C255, C256, the verdict).
//!
//! Everything is decided here, before the scan: an unknown or malformed
//! term, or an identifier a flag keeps out or removes, is refused and
//! nothing runs.

use std::collections::BTreeSet;
use std::fmt;

use super::{builtin::ALL_CATALOGERS, Cataloger, CatalogerId};

/// C256: which catalogers ran, when not the default set.
pub(crate) const ANN_CATALOGERS_SELECTED: &str = "waybill:catalogers-selected";
use crate::scan_fs::walk_registry::ReaderId;

/// What the scan's other flags say about catalogers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FlagState {
    /// `--no-binary-scan=go` or `=all`.
    pub(crate) go_binary_off: bool,
    /// `--no-binary-scan=all`.
    pub(crate) binary_tier_off: bool,
    /// `--no-package-db`.
    pub(crate) package_db_off: bool,
    /// `--file-inventory=off`.
    pub(crate) file_tier_off: bool,
    /// `--nix-closure`.
    pub(crate) closure_requested: bool,
    /// Spec 1961: `--cbom`.
    pub(crate) cbom_requested: bool,
}

impl FlagState {
    /// A scan given none of the flags.
    pub(crate) const DEFAULT: FlagState = FlagState {
        go_binary_off: false,
        binary_tier_off: false,
        package_db_off: false,
        file_tier_off: false,
        closure_requested: false,
        cbom_requested: false,
    };

    /// The state of a scan given these flags. The one place a
    /// `--no-binary-scan` mode becomes the catalogers it removes (spec 1718,
    /// spec 1956).
    pub(crate) fn new(
        no_binary_scan: Option<crate::cli::scan_cmd::BinaryScanMode>,
        package_db_off: bool,
        file_tier_off: bool,
        closure_requested: bool,
    ) -> FlagState {
        use crate::cli::scan_cmd::BinaryScanMode;
        FlagState {
            go_binary_off: matches!(no_binary_scan, Some(BinaryScanMode::Go | BinaryScanMode::All)),
            binary_tier_off: matches!(no_binary_scan, Some(BinaryScanMode::All)),
            package_db_off,
            file_tier_off,
            closure_requested,
            cbom_requested: false,
        }
    }

    /// Spec 1961: with `--cbom`, the crypto cataloger runs.
    pub(crate) fn with_cbom(self, cbom_requested: bool) -> FlagState {
        FlagState { cbom_requested, ..self }
    }

    /// The flag that keeps `cataloger` out of the default set, if any.
    pub(crate) fn kept_out_by(&self, cataloger: &dyn Cataloger) -> Option<&'static str> {
        self.keeps_out(cataloger.id())
    }

    /// The same, by identifier.
    pub(crate) fn keeps_out(&self, id: ReaderId) -> Option<&'static str> {
        if id == ReaderId::NIX_CLOSURE {
            return (!self.closure_requested).then_some("the absence of --nix-closure");
        }
        // Spec 1961 (FR-016): crypto detection runs only when asked.
        if id == ReaderId::GO_CRYPTO && !self.cbom_requested {
            return Some("the absence of --cbom");
        }
        if id == ReaderId::FILE_TIER {
            return self.file_tier_off.then_some("--file-inventory=off");
        }
        // The package readers and the binary tier run only when the
        // package databases are read (`scan_fs/mod.rs`, `read_package_db`).
        if self.package_db_off {
            return Some("--no-package-db");
        }
        None
    }

    /// Spec 1956: the `--no-binary-scan` mode that removes `id` from the
    /// selection, if any. A removed cataloger is in the default set and is
    /// deselected; a selection that adds it back is refused.
    pub(crate) fn removes(&self, id: ReaderId) -> Option<&'static str> {
        let mode = if self.binary_tier_off { "--no-binary-scan=all" } else { "--no-binary-scan=go" };
        if id == ReaderId::BINARY_TIER && self.binary_tier_off {
            return Some(mode);
        }
        if id == ReaderId::GO_BINARY && self.go_binary_off {
            return Some(mode);
        }
        None
    }

    /// The flag that keeps `cataloger` out or removes it, if any: what a
    /// selection adding it contradicts.
    fn withholds(&self, cataloger: &dyn Cataloger) -> Option<&'static str> {
        self.kept_out_by(cataloger).or_else(|| self.removes(cataloger.id()))
    }
}

/// The catalogers a scan runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    /// What the flags alone would run.
    default: BTreeSet<CatalogerId>,
    /// What runs.
    selected: BTreeSet<CatalogerId>,
}

/// Why a `--catalogers` value is refused. Rendered as the contract's
/// messages (`contracts/cli.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SelectionError {
    /// The value, or a term in it, is empty.
    EmptyTerm,
    /// Bare terms and `+`/`-` terms in one value.
    Mixed,
    /// Terms naming no cataloger and no tag, in the order given.
    Unknown(Vec<String>),
    /// An identifier a flag keeps out of the default set.
    Contradicts { term: String, flag: &'static str },
}

impl fmt::Display for SelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SelectionError::EmptyTerm => write!(f, "--catalogers: empty term"),
            SelectionError::Mixed => {
                write!(f, "--catalogers: mix bare terms (replace) or +/- terms (adjust), not both")
            }
            SelectionError::Unknown(terms) => write!(f, "--catalogers: unknown cataloger or tag: {}", terms.join(", ")),
            SelectionError::Contradicts { term, flag } => write!(f, "--catalogers: {term} contradicts {flag}"),
        }
    }
}

impl std::error::Error for SelectionError {}

enum Op {
    Replace,
    Add,
    Remove,
}

impl Selection {
    /// What a scan with these flags and no `--catalogers` runs.
    pub(crate) fn default_for(flags: &FlagState) -> Selection {
        let default = default_set(flags);
        let selected = default.iter().copied().filter(|id| flags.removes(*id).is_none()).collect();
        Selection { selected, default }
    }

    /// Resolves a `--catalogers` value against every cataloger.
    pub(crate) fn parse(value: &str, flags: &FlagState) -> Result<Selection, SelectionError> {
        Self::parse_among(value, flags, &ALL_CATALOGERS)
    }

    pub(crate) fn parse_among(
        value: &str,
        flags: &FlagState,
        all: &[&'static dyn Cataloger],
    ) -> Result<Selection, SelectionError> {
        let default: BTreeSet<CatalogerId> =
            all.iter().filter(|c| flags.kept_out_by(**c).is_none()).map(|c| c.id()).collect();
        let mut terms = Vec::new();
        for raw in value.split(',') {
            let raw = raw.trim();
            let (op, body) = match raw.as_bytes().first() {
                None => return Err(SelectionError::EmptyTerm),
                Some(b'+') => (Op::Add, &raw[1..]),
                Some(b'-') => (Op::Remove, &raw[1..]),
                Some(_) => (Op::Replace, raw),
            };
            if body.is_empty() {
                return Err(SelectionError::EmptyTerm);
            }
            terms.push((op, raw, body));
        }
        let bare = terms.iter().filter(|(op, _, _)| matches!(op, Op::Replace)).count();
        if bare != 0 && bare != terms.len() {
            return Err(SelectionError::Mixed);
        }
        // Every term is resolved before any is applied, so every unknown
        // term is named at once.
        let mut unknown = Vec::new();
        let mut resolved = Vec::with_capacity(terms.len());
        for (op, raw, body) in &terms {
            match expand(body, all, flags) {
                Some(Expansion::Identifier(cataloger)) => {
                    if !matches!(op, Op::Remove) {
                        if let Some(flag) = flags.withholds(cataloger) {
                            return Err(SelectionError::Contradicts { term: (*raw).to_string(), flag });
                        }
                    }
                    resolved.push((op, BTreeSet::from([cataloger.id()])));
                }
                Some(Expansion::Tag(ids)) => resolved.push((op, ids)),
                None => unknown.push((*raw).to_string()),
            }
        }
        if !unknown.is_empty() {
            return Err(SelectionError::Unknown(unknown));
        }
        let mut selected = if bare == 0 { default.clone() } else { BTreeSet::new() };
        for (op, ids) in resolved {
            match op {
                Op::Replace | Op::Add => selected.extend(ids),
                Op::Remove => selected.retain(|id| !ids.contains(id)),
            }
        }
        // Spec 1956: the flag's removals come last, whatever the terms said.
        selected.retain(|id| flags.removes(*id).is_none());
        Ok(Selection { default, selected })
    }

    /// Whether `id` runs.
    pub(crate) fn runs(&self, id: CatalogerId) -> bool {
        self.selected.contains(&id)
    }

    /// The default set minus what runs: what the operator chose not to run.
    pub(crate) fn deselected(&self) -> BTreeSet<CatalogerId> {
        self.default.difference(&self.selected).copied().collect()
    }

    /// Spec 1958: the imported catalogers run as well. They are outside
    /// the default set, so C256 names them in `added` and `ran`.
    pub(crate) fn with_imports(mut self, ids: impl IntoIterator<Item = CatalogerId>) -> Selection {
        self.selected.extend(ids);
        self
    }

    /// What runs that the default set does not hold: the imported
    /// catalogers (spec 1958). Every built-in cataloger no flag keeps out
    /// is in the default set (`measurements/flags.md`).
    pub(crate) fn added(&self) -> BTreeSet<CatalogerId> {
        self.selected.difference(&self.default).copied().collect()
    }

    pub(crate) fn ran(&self) -> &BTreeSet<CatalogerId> {
        &self.selected
    }

    /// C256 `waybill:catalogers-selected`: `{"added"?, "deselected",
    /// "ran"}`, identifiers sorted, keys sorted, `added` only when not
    /// empty. `None` when the set is the default one (FR-010, FR-012). The
    /// expression the operator wrote is not recorded: equivalent ones give
    /// the same value.
    pub(crate) fn record(&self) -> Option<String> {
        if !self.differs() {
            return None;
        }
        let list = |set: &BTreeSet<CatalogerId>| set.iter().map(|id| id.as_str()).collect::<Vec<_>>();
        let mut record = serde_json::Map::new();
        let added = self.added();
        if !added.is_empty() {
            record.insert("added".to_string(), list(&added).into());
        }
        record.insert("deselected".to_string(), list(&self.deselected()).into());
        record.insert("ran".to_string(), list(self.ran()).into());
        Some(serde_json::Value::Object(record).to_string())
    }

    /// Whether the set differs from the default: when the document says
    /// which catalogers ran (FR-010).
    pub(crate) fn differs(&self) -> bool {
        self.selected != self.default
    }
}

fn default_set(flags: &FlagState) -> BTreeSet<CatalogerId> {
    ALL_CATALOGERS.iter().filter(|c| flags.kept_out_by(**c).is_none()).map(|c| c.id()).collect()
}

enum Expansion {
    Identifier(&'static dyn Cataloger),
    /// The catalogers carrying the tag that no flag keeps out: a tag is a
    /// filter, so it cannot contradict a flag (`measurements/flags.md`). A
    /// tag may name a cataloger `--no-binary-scan` removes; the removals are
    /// applied after the terms, so it still does not run (spec 1956).
    Tag(BTreeSet<CatalogerId>),
}

/// `None` when `body` names no cataloger, and no tag any cataloger carries.
fn expand(body: &str, all: &[&'static dyn Cataloger], flags: &FlagState) -> Option<Expansion> {
    if let Some((key, value)) = body.split_once(':') {
        let carriers: Vec<&&'static dyn Cataloger> =
            all.iter().filter(|c| c.tags().iter().any(|t| t.is(key, value))).collect();
        if carriers.is_empty() {
            return None;
        }
        return Some(Expansion::Tag(
            carriers.into_iter().filter(|c| flags.kept_out_by(**c).is_none()).map(|c| c.id()).collect(),
        ));
    }
    all.iter().find(|c| c.id().as_str() == body).map(|c| Expansion::Identifier(*c))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn ids(set: &BTreeSet<CatalogerId>) -> Vec<&'static str> {
        set.iter().map(|id| id.as_str()).collect()
    }

    fn parse(value: &str) -> Result<Selection, SelectionError> {
        Selection::parse(value, &FlagState::DEFAULT)
    }

    #[test]
    fn s1958_imports_are_added() {
        let x = ReaderId::new("waybill-fixture-x");
        let s = Selection::parse("-npm", &FlagState::DEFAULT).unwrap().with_imports([x]);
        assert!(s.differs());
        assert_eq!(ids(&s.added()), ["waybill-fixture-x"]);
        assert!(s.ran().contains(&x));
        assert_eq!(ids(&s.deselected()), ["npm"], "a deselection stands beside an import");
        let record: serde_json::Value = serde_json::from_str(&s.record().unwrap()).unwrap();
        assert_eq!(record["added"], serde_json::json!(["waybill-fixture-x"]));
        assert_eq!(record["deselected"], serde_json::json!(["npm"]));
        let alone = Selection::default_for(&FlagState::DEFAULT).with_imports([x]);
        assert!(alone.differs() && alone.deselected().is_empty());
    }

    #[test]
    fn the_default_set_is_every_cataloger_but_the_closure_read_and_go_crypto() {
        let s = Selection::default_for(&FlagState::DEFAULT);
        assert_eq!(s.ran().len(), ALL_CATALOGERS.len() - 2);
        assert!(!s.runs(ReaderId::NIX_CLOSURE));
        assert!(!s.runs(ReaderId::GO_CRYPTO), "spec 1961: only with --cbom");
        assert!(!s.differs());
        assert!(s.deselected().is_empty() && s.added().is_empty());
        let with_closure = FlagState { closure_requested: true, ..FlagState::DEFAULT };
        assert_eq!(Selection::default_for(&with_closure).ran().len(), ALL_CATALOGERS.len() - 1);
        let with_both = FlagState::DEFAULT.with_cbom(true);
        let with_both = FlagState { closure_requested: true, ..with_both };
        assert_eq!(Selection::default_for(&with_both).ran().len(), ALL_CATALOGERS.len());
    }

    #[test]
    fn flags_keep_catalogers_out_of_the_default_set() {
        let all = FlagState { binary_tier_off: true, go_binary_off: true, ..FlagState::DEFAULT };
        let s = Selection::default_for(&all);
        assert!(!s.runs(ReaderId::BINARY_TIER) && !s.runs(ReaderId::GO_BINARY));
        let go = FlagState { go_binary_off: true, ..FlagState::DEFAULT };
        let s = Selection::default_for(&go);
        assert!(s.runs(ReaderId::BINARY_TIER) && !s.runs(ReaderId::GO_BINARY));
        let no_db = FlagState { package_db_off: true, ..FlagState::DEFAULT };
        assert_eq!(ids(Selection::default_for(&no_db).ran()), ["file"]);
        let off = FlagState { file_tier_off: true, ..FlagState::DEFAULT };
        assert!(!Selection::default_for(&off).runs(ReaderId::FILE_TIER));
    }

    #[test]
    fn bare_terms_replace_the_default_set() {
        let s = parse("npm,cargo").unwrap();
        assert_eq!(ids(s.ran()), ["cargo", "npm"]);
        assert!(s.differs());
        assert_eq!(s.deselected().len(), ALL_CATALOGERS.len() - 2 - 2);
        assert!(s.added().is_empty());
    }

    #[test]
    fn prefixed_terms_edit_the_default_set_in_order() {
        let s = parse("-npm").unwrap();
        assert!(!s.runs(ReaderId::NPM));
        assert_eq!(ids(&s.deselected()), ["npm"]);
        // The later term wins.
        assert!(parse("-npm,+npm").unwrap().runs(ReaderId::NPM));
        assert!(!parse("+npm,-npm").unwrap().runs(ReaderId::NPM));
        let s = parse("-ecosystem:maven,+gradle").unwrap();
        assert!(s.runs(ReaderId::GRADLE) && !s.runs(ReaderId::MAVEN) && !s.runs(ReaderId::SCALA));
    }

    #[test]
    fn a_tag_selects_every_cataloger_carrying_it() {
        let s = parse("ecosystem:pypi").unwrap();
        assert_eq!(ids(s.ran()), ["pants", "pip"]);
        let s = parse("evidence:installed-db").unwrap();
        for id in ["dpkg", "apk", "alpm", "brew", "opkg", "rpm"] {
            assert!(s.ran().iter().any(|r| r.as_str() == id), "{id}");
        }
    }

    #[test]
    fn a_selection_equal_to_the_default_set_does_not_differ() {
        let s = parse("+npm").unwrap();
        assert!(!s.differs());
        let s = parse("-nix_closure").unwrap();
        assert!(!s.differs(), "the closure read is not in the default set without --nix-closure");
    }

    /// Spec 1961 (FR-016): `go_crypto` runs only with `--cbom`. Without it,
    /// naming it is refused as kept out; with it, `-go_crypto` deselects it.
    #[test]
    fn s1961_go_crypto_needs_cbom() {
        assert_eq!(
            Selection::parse("+go_crypto", &FlagState::DEFAULT).unwrap_err(),
            SelectionError::Contradicts { term: "+go_crypto".into(), flag: "the absence of --cbom" }
        );
        let cbom = FlagState::DEFAULT.with_cbom(true);
        assert!(Selection::default_for(&cbom).runs(ReaderId::GO_CRYPTO));
        let off = Selection::parse("-go_crypto", &cbom).unwrap();
        assert!(!off.runs(ReaderId::GO_CRYPTO));
        assert_eq!(off.deselected(), [ReaderId::GO_CRYPTO].into());
    }

    #[test]
    fn removing_everything_is_allowed() {
        let all: Vec<String> = ALL_CATALOGERS.iter().map(|c| format!("-{}", c.id().as_str())).collect();
        let s = parse(&all.join(",")).unwrap();
        assert!(s.ran().is_empty());
        assert_eq!(s.deselected().len(), ALL_CATALOGERS.len() - 2);
    }

    #[test]
    fn malformed_values_are_refused() {
        assert_eq!(parse(""), Err(SelectionError::EmptyTerm));
        assert_eq!(parse("npm,,pip"), Err(SelectionError::EmptyTerm));
        assert_eq!(parse("-"), Err(SelectionError::EmptyTerm));
        assert_eq!(parse("npm,-pip"), Err(SelectionError::Mixed));
        assert_eq!(parse("+npm,pip"), Err(SelectionError::Mixed));
    }

    #[test]
    fn unknown_terms_are_all_named() {
        assert_eq!(
            parse("-nope,-ecosystem:nope,-npm,-colour:red"),
            Err(SelectionError::Unknown(vec!["-nope".into(), "-ecosystem:nope".into(), "-colour:red".into()]))
        );
        assert_eq!(
            parse("nope").unwrap_err().to_string(),
            "--catalogers: unknown cataloger or tag: nope"
        );
    }

    #[test]
    fn an_identifier_a_flag_keeps_out_contradicts_it() {
        let all = FlagState { binary_tier_off: true, go_binary_off: true, ..FlagState::DEFAULT };
        assert_eq!(
            Selection::parse("+binary", &all),
            Err(SelectionError::Contradicts { term: "+binary".into(), flag: "--no-binary-scan=all" })
        );
        let go = FlagState { go_binary_off: true, ..FlagState::DEFAULT };
        assert_eq!(
            Selection::parse("go_binary,npm", &go).unwrap_err().to_string(),
            "--catalogers: go_binary contradicts --no-binary-scan=go"
        );
        let no_db = FlagState { package_db_off: true, ..FlagState::DEFAULT };
        assert!(matches!(Selection::parse("+npm", &no_db), Err(SelectionError::Contradicts { .. })));
        let off = FlagState { file_tier_off: true, ..FlagState::DEFAULT };
        assert!(matches!(Selection::parse("+file", &off), Err(SelectionError::Contradicts { .. })));
        assert!(matches!(parse("+nix_closure"), Err(SelectionError::Contradicts { .. })));
    }

    #[test]
    fn a_removal_never_contradicts() {
        let all = FlagState { binary_tier_off: true, go_binary_off: true, ..FlagState::DEFAULT };
        assert!(Selection::parse("-binary", &all).is_ok());
        let closure = FlagState { closure_requested: true, ..FlagState::DEFAULT };
        let s = Selection::parse("-nix_closure", &closure).unwrap();
        assert_eq!(ids(&s.deselected()), ["nix_closure"]);
    }

    fn all_mode() -> FlagState {
        FlagState { binary_tier_off: true, go_binary_off: true, ..FlagState::DEFAULT }
    }

    fn go_mode() -> FlagState {
        FlagState { go_binary_off: true, ..FlagState::DEFAULT }
    }

    /// Spec 1956 (FR-001): each `--no-binary-scan` mode deselects its
    /// catalogers, so the document records them as `--catalogers` would.
    #[test]
    fn s1956_each_mode_deselects_its_catalogers() {
        let s = Selection::default_for(&all_mode());
        assert_eq!(ids(&s.deselected()), ["binary", "go_binary"]);
        assert!(!s.runs(ReaderId::BINARY_TIER) && !s.runs(ReaderId::GO_BINARY));
        let record: serde_json::Value = serde_json::from_str(&s.record().unwrap()).unwrap();
        assert_eq!(record["deselected"], serde_json::json!(["binary", "go_binary"]));
        let s = Selection::default_for(&go_mode());
        assert_eq!(ids(&s.deselected()), ["go_binary"]);
        assert!(s.runs(ReaderId::BINARY_TIER));
    }

    /// The flag's catalogers are in the default set; the flag removes them,
    /// it does not keep them out.
    #[test]
    fn s1956_the_flag_removes_rather_than_keeps_out() {
        let all = all_mode();
        assert_eq!(all.removes(ReaderId::BINARY_TIER), Some("--no-binary-scan=all"));
        assert_eq!(all.removes(ReaderId::GO_BINARY), Some("--no-binary-scan=all"));
        assert_eq!(go_mode().removes(ReaderId::GO_BINARY), Some("--no-binary-scan=go"));
        assert_eq!(go_mode().removes(ReaderId::BINARY_TIER), None);
        assert_eq!(FlagState::DEFAULT.removes(ReaderId::GO_BINARY), None);
        assert_eq!(all.keeps_out(ReaderId::BINARY_TIER), None);
        assert_eq!(all.keeps_out(ReaderId::GO_BINARY), None);
    }

    /// The removals come after the operator's terms, whatever they are.
    #[test]
    fn s1956_the_flag_removes_after_the_terms() {
        let s = Selection::parse("-npm", &all_mode()).unwrap();
        assert_eq!(ids(&s.deselected()), ["binary", "go_binary", "npm"]);
        let s = Selection::parse("npm,cargo", &all_mode()).unwrap();
        assert_eq!(ids(s.ran()), ["cargo", "npm"]);
        assert!(s.deselected().contains(&ReaderId::BINARY_TIER) && s.deselected().contains(&ReaderId::GO_BINARY));
        // Removed by both the flag and a term: one deselection.
        let s = Selection::parse("-binary", &all_mode()).unwrap();
        assert_eq!(ids(&s.deselected()), ["binary", "go_binary"]);
    }

    /// US2 (FR-003): a selection cannot add back what the flag removes, by
    /// name (refused, with the contract's messages) or by tag (skipped).
    #[test]
    fn s1956_a_selection_cannot_add_back_what_the_flag_removes() {
        let all = all_mode();
        assert_eq!(
            Selection::parse("binary,npm", &all).unwrap_err().to_string(),
            "--catalogers: binary contradicts --no-binary-scan=all"
        );
        assert_eq!(
            Selection::parse("+go_binary", &all).unwrap_err().to_string(),
            "--catalogers: +go_binary contradicts --no-binary-scan=all"
        );
        assert_eq!(
            Selection::parse("+go_binary", &go_mode()).unwrap_err().to_string(),
            "--catalogers: +go_binary contradicts --no-binary-scan=go"
        );
        assert!(Selection::parse("+binary", &go_mode()).is_ok(), "go mode keeps the binary tier");
        let s = Selection::parse("+evidence:binary", &all).unwrap();
        assert!(!s.runs(ReaderId::BINARY_TIER) && !s.runs(ReaderId::GO_BINARY));
        assert_eq!(ids(&s.deselected()), ["binary", "go_binary"]);
    }

    /// Research R4: under `--no-package-db` the binary catalogers are kept
    /// out first, so the flag has nothing to deselect.
    #[test]
    fn s1956_no_package_db_leaves_the_flag_nothing_to_deselect() {
        let s = Selection::default_for(&FlagState { package_db_off: true, ..all_mode() });
        assert!(s.deselected().is_empty() && !s.differs());
        let s = Selection::default_for(&FlagState { package_db_off: true, ..go_mode() });
        assert!(s.deselected().is_empty() && !s.differs());
    }

    #[test]
    fn a_tag_expands_over_what_no_flag_keeps_out() {
        let all = FlagState { binary_tier_off: true, go_binary_off: true, ..FlagState::DEFAULT };
        let s = Selection::parse("evidence:binary", &all).unwrap();
        assert!(s.ran().is_empty(), "{:?}", ids(s.ran()));
        let s = parse("evidence:binary").unwrap();
        assert_eq!(ids(s.ran()), ["binary", "go_binary"]);
    }
}
