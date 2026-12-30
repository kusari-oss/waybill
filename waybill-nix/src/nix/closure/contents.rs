//! Milestone 1378 (#1396) — what is compiled into a closure member's output.
//!
//! The closure tier enumerates derivations. A Go or Rust program's
//! dependencies are not derivations: nixpkgs fetches them as one bundle and
//! compiles them into the binary. Measured, a closure scan of `gh` listed 0
//! Go modules where the binary holds 163, and of `ripgrep` 0 crates where the
//! binary records 42.
//!
//! This pass reads each member's outputs that are **already present** in the
//! store and attaches what the binaries declare. It never builds or fetches
//! (spec FR-002): realising an output runs a build, and that is a different
//! decision from reading a file that is there.
//!
//! Because presence is a property of the machine and not of the project, the
//! pass says what it did not read as loudly as what it did — per member
//! (C214) and for the document (C213). On a developer machine about one
//! output in ten is present; on a fresh runner, none.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use waybill_common::resolution::{
    EnrichmentProvenance, Relationship, RelationshipType, ResolvedComponent,
};
use waybill_common::types::purl::{encode_purl_segment, Purl};

use super::derivation::store_basename;
use super::emit;
use super::member_key::{key_of_component, key_of_derivation, MemberKey};
use super::ClassifiedClosure;
use waybill_catalog::embedded_contents::{EmbeddedContents, SelfDescription, SelfEcosystem};
use waybill_catalog::entry::PackageDbEntry;

/// C213 — document scope: how many members were read.
pub const ANN_NIX_CLOSURE_CONTENTS: &str = "waybill:nix-closure-contents";
/// C214 — per member: whether its outputs were examined.
pub const ANN_CLOSURE_CONTENTS: &str = "waybill:closure-contents";
/// C215 — per member: the identity a binary in its output reports for itself.
pub const ANN_BINARY_IDENTITY: &str = "waybill:closure-binary-identity";

/// Where outputs are looked for: nix's own `NIX_STORE_DIR`, else `/nix/store`.
pub fn store_dir() -> PathBuf {
    match std::env::var_os("NIX_STORE_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from("/nix/store"),
    }
}

/// Whether a member's outputs were examined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadState {
    /// Every declared output was present and examined. Says nothing about
    /// whether anything was found: a C program is `Read` and yields nothing.
    Read,
    /// Some outputs present and examined, some absent.
    Partial,
    /// No declared output is present.
    Absent,
    /// A present output could not be examined.
    Failed,
    /// The member declares no output path at all.
    NoOutputs,
}

impl ReadState {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Partial => "partial",
            Self::Absent => "absent",
            Self::Failed => "failed",
            Self::NoOutputs => "no-outputs",
        }
    }

    /// Whether the strict opt-in accepts this state for the closure root.
    ///
    /// `Partial` passes: which output holds the program is not knowable from
    /// the closure, and a root whose `out` was fetched while its `doc` was
    /// not has been read where it matters.
    pub fn satisfies_strict(self) -> bool {
        matches!(self, Self::Read | Self::Partial)
    }

    fn from_counts(declared: usize, present: usize, failed: bool) -> Self {
        if declared == 0 {
            Self::NoOutputs
        } else if failed {
            Self::Failed
        } else if present == 0 {
            Self::Absent
        } else if present == declared {
            Self::Read
        } else {
            Self::Partial
        }
    }
}

/// What became of the closure root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootState {
    Member(ReadState),
    /// The closure names no single root, or the root is not a component.
    None,
}

impl RootState {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Member(s) => s.wire(),
            Self::None => "none",
        }
    }
}

/// C213.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsRecord {
    pub members: usize,
    pub read: usize,
    pub partial: usize,
    pub absent: usize,
    pub failed: usize,
    pub no_outputs: usize,
    /// Members from which at least one module was recovered.
    pub yielded: usize,
    /// Distinct recovered modules per ecosystem. Both keys are always
    /// present: a zero says "looked, found none", which an absent key cannot.
    pub modules: BTreeMap<&'static str, usize>,
    pub root: RootState,
}

impl ContentsRecord {
    /// Any member whose contents this scan cannot vouch for.
    pub fn has_unread(&self) -> bool {
        self.absent + self.failed + self.partial > 0
    }

    pub fn is_consistent(&self) -> bool {
        self.members == self.read + self.partial + self.absent + self.failed + self.no_outputs
            && self.yielded <= self.read + self.partial + self.failed
    }

    pub fn wire(&self) -> String {
        // Inserted in sorted order so the bytes do not depend on whether
        // `serde_json` preserves insertion order.
        let mut modules = serde_json::Map::new();
        for (k, v) in &self.modules {
            modules.insert((*k).to_string(), (*v).into());
        }
        let mut o = serde_json::Map::new();
        o.insert("absent".into(), self.absent.into());
        o.insert("failed".into(), self.failed.into());
        o.insert("members".into(), self.members.into());
        o.insert("modules".into(), serde_json::Value::Object(modules));
        o.insert("no-outputs".into(), self.no_outputs.into());
        o.insert("partial".into(), self.partial.into());
        o.insert("read".into(), self.read.into());
        o.insert("root".into(), self.root.wire().into());
        o.insert("schema".into(), "waybill-nix-closure-contents/v1".into());
        o.insert("yielded".into(), self.yielded.into());
        serde_json::Value::Object(o).to_string()
    }
}

/// How a member's binary-reported identity was settled (the C215 `status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityStatus {
    /// The registry knows this name at this version; the member's primary
    /// identifier is now the candidate.
    Confirmed,
    /// The registry answered and does not know it.
    Declined,
    /// Not asked, or the answer could not be had.
    Unchecked(UncheckedReason),
    /// The member's binaries name more than one program.
    Ambiguous,
    /// The closure gives the member no version to join the name to.
    NoVersion,
    /// The member already carries an ecosystem identifier.
    Existing,
    /// Another component already holds the candidate identifier.
    Collision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UncheckedReason {
    Disabled,
    Unreachable,
    Unkeyable,
}

impl UncheckedReason {
    fn wire(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Unreachable => "unreachable",
            Self::Unkeyable => "unkeyable",
        }
    }
}

impl IdentityStatus {
    fn wire(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Declined => "declined",
            Self::Unchecked(_) => "unchecked",
            Self::Ambiguous => "ambiguous",
            Self::NoVersion => "no-version",
            Self::Existing => "existing",
            Self::Collision => "collision",
        }
    }
}

/// A member whose binaries describe themselves, and what follows from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityFinding {
    /// Index of the member in the component slice `read` was given.
    pub member: usize,
    pub ecosystem: Option<SelfEcosystem>,
    /// The module path or crate name the binary reported.
    pub name: Option<String>,
    /// The closure's version in the form the ecosystem's registry keys on
    /// (Go: with the `v` the closure does not carry).
    pub version: Option<String>,
    pub candidate: Option<Purl>,
    /// The version the binary reports for itself, only when it differs from
    /// the closure's.
    pub binary_version: Option<String>,
    /// Settled without asking, when `Some`. `None` means: ask the registry.
    pub settled: Option<IdentityStatus>,
}

impl IdentityFinding {
    /// deps.dev's system name for this candidate.
    pub fn registry_system(&self) -> Option<&'static str> {
        Some(match self.ecosystem? {
            SelfEcosystem::Golang => "golang",
            SelfEcosystem::Cargo => "cargo",
        })
    }
}

/// What the pass found.
#[derive(Debug)]
pub struct ContentsOutcome {
    /// Recovered modules not already present in the component set.
    pub components: Vec<ResolvedComponent>,
    /// `(member index, module PURL)`. Held by index rather than by PURL
    /// because the member's PURL may still be promoted; materialise with
    /// [`ContentsOutcome::relationships`] once identities are settled.
    edges: BTreeSet<(usize, String)>,
    pub identities: Vec<IdentityFinding>,
    pub record: ContentsRecord,
    /// `name version` of the closure root, for messages.
    pub root_label: Option<String>,
}

impl ContentsOutcome {
    /// Member → module dependency edges, read against the members' final
    /// identifiers.
    pub fn relationships(&self, components: &[ResolvedComponent]) -> Vec<Relationship> {
        self.edges
            .iter()
            .filter_map(|(member, module)| {
                let from = components.get(*member)?.purl.as_str();
                (from != module).then(|| Relationship {
                    from: from.to_string(),
                    to: module.clone(),
                    // FR-007 — the ordinary dependency relationship, the one
                    // construct all three formats share with one meaning.
                    relationship_type: RelationshipType::DependsOn,
                    provenance: EnrichmentProvenance {
                        source: "nix-closure-contents".to_string(),
                        // Not `nix-build-graph`: this edge was read from the
                        // binary's own record of what was linked into it, so
                        // it is a declared edge and scope propagation may
                        // traverse it.
                        data_type: "embedded-build-info".to_string(),
                    },
                })
            })
            .collect()
    }
}

#[derive(Default)]
struct MemberOutputs {
    outputs: Vec<PathBuf>,
    is_root: bool,
}

/// Read the present outputs of every closure member.
///
/// Stamps C214 on each member in `components`. Returns the recovered modules,
/// the edges to them, the identities binaries reported, and the C213 record.
///
/// `read_embedded` is the binary tier's reader of what is compiled into the
/// binaries under a path (`scan_fs::binary::embedded::embedded_contents`), and
/// `to_component` the component a recovered module becomes
/// (`scan_fs::binary::embedded::component_from_entry`), both in the scanner,
/// which passes them in (spec 2025).
pub fn read(
    closure: &ClassifiedClosure,
    components: &mut [ResolvedComponent],
    store: &Path,
    read_embedded: &dyn Fn(&Path) -> EmbeddedContents,
    to_component: &dyn Fn(&PackageDbEntry) -> ResolvedComponent,
) -> ContentsOutcome {
    // 1. Which outputs belong to which member.
    let mut members: BTreeMap<MemberKey, MemberOutputs> = BTreeMap::new();
    // Milestone 1377 (#1398) — the evaluated package: the closure's sole
    // unconsumed derivation, emitted whatever its role. `None` when several
    // derivations are unconsumed and the closure does not say which was
    // evaluated; then no member is the root.
    let evaluated = closure.graph.evaluated.as_deref();
    for (key, drv) in &closure.raw.derivations {
        let Some(role) = closure.roles.get(key).copied() else {
            continue;
        };
        let is_root = evaluated == Some(key.as_str());
        if !is_root && !emit::emits_as_component(role, drv) {
            continue;
        }
        let Some(mk) = key_of_derivation(drv, key) else {
            continue;
        };
        let slot = members.entry(mk).or_default();
        slot.outputs
            .extend(drv.output_paths().map(|p| store.join(store_basename(p))));
        slot.is_root |= is_root;
    }

    // 2. Which component each member became. First match wins, as it does
    //    for the edge builder's join.
    let mut index: HashMap<MemberKey, usize> = HashMap::new();
    for (i, c) in components.iter().enumerate() {
        if let Some(k) = key_of_component(c) {
            index.entry(k).or_insert(i);
        }
    }
    let existing_purls: HashMap<String, usize> = components
        .iter()
        .enumerate()
        .map(|(i, c)| (c.purl.as_str().to_string(), i))
        .collect();

    let mut record = ContentsRecord {
        members: 0,
        read: 0,
        partial: 0,
        absent: 0,
        failed: 0,
        no_outputs: 0,
        yielded: 0,
        modules: BTreeMap::from([("cargo", 0usize), ("golang", 0usize)]),
        root: RootState::None,
    };
    let mut root_label = None;
    let mut edges: BTreeSet<(usize, String)> = BTreeSet::new();
    // module PURL → entry. Whether a module is in the artifact is NOT
    // decided here: milestone 1423 moved that to the scope pass, which reads
    // the host → module edges below against the runtime closure, so exactly
    // one place decides presence.
    let mut recovered: BTreeMap<String, PackageDbEntry> = BTreeMap::new();
    let mut identities = Vec::new();

    // 3. Read.
    for (mk, m) in &members {
        let Some(&member) = index.get(mk) else {
            // Emitted by the closure tier but not found in the slice: the
            // name yielded no valid PURL. Nothing to stamp or attach to.
            continue;
        };
        let declared = m.outputs.len();
        let mut present = 0usize;
        let mut failed = false;
        let mut selfs: Vec<SelfDescription> = Vec::new();
        let mut yielded = false;
        for output in &m.outputs {
            // `symlink_metadata`, so an output that is itself a symlink
            // counts as present without following it out of the store.
            if output.symlink_metadata().is_err() {
                continue;
            }
            present += 1;
            let found = read_embedded(output);
            failed |= found.failed;
            selfs.extend(found.self_descriptions);
            for entry in found.modules {
                yielded = true;
                let purl = entry.purl.as_str().to_string();
                edges.insert((member, purl.clone()));
                recovered.entry(purl).or_insert(entry);
            }
        }

        let state = ReadState::from_counts(declared, present, failed);
        record.members += 1;
        match state {
            ReadState::Read => record.read += 1,
            ReadState::Partial => record.partial += 1,
            ReadState::Absent => record.absent += 1,
            ReadState::Failed => record.failed += 1,
            ReadState::NoOutputs => record.no_outputs += 1,
        }
        record.yielded += usize::from(yielded);
        if m.is_root {
            record.root = RootState::Member(state);
            let c = &components[member];
            root_label = Some(if c.version.is_empty() {
                c.name.clone()
            } else {
                format!("{} {}", c.name, c.version)
            });
        }
        components[member].extra_annotations.insert(
            ANN_CLOSURE_CONTENTS.to_string(),
            serde_json::Value::String(state.wire().to_string()),
        );

        if let Some(finding) = identity_finding(member, &components[member], &selfs, &existing_purls)
        {
            identities.push(finding);
        }
    }

    // 4. Recovered modules become components, unless the document already
    //    has one at that identifier — then only the edge is new.
    let mut new_components = Vec::new();
    for (purl, entry) in recovered {
        if let Some(kind) = module_ecosystem(&entry.purl) {
            *record.modules.entry(kind).or_default() += 1;
        }
        if existing_purls.contains_key(&purl) {
            continue;
        }
        new_components.push(to_component(&entry));
    }

    debug_assert!(record.is_consistent(), "C213 counts must add up: {record:?}");
    ContentsOutcome {
        components: new_components,
        edges,
        identities,
        record,
        root_label,
    }
}

fn module_ecosystem(purl: &Purl) -> Option<&'static str> {
    match purl.ecosystem() {
        "golang" => Some("golang"),
        "cargo" => Some("cargo"),
        _ => None,
    }
}

/// What a member's binaries say the member is, if anything.
fn identity_finding(
    member: usize,
    component: &ResolvedComponent,
    selfs: &[SelfDescription],
    existing_purls: &HashMap<String, usize>,
) -> Option<IdentityFinding> {
    let distinct: BTreeSet<(SelfEcosystem, &str)> =
        selfs.iter().map(|s| (s.ecosystem, s.name.as_str())).collect();
    let mut it = distinct.iter();
    let (ecosystem, name) = *it.next()?;
    let mut finding = IdentityFinding {
        member,
        ecosystem: None,
        name: None,
        version: None,
        candidate: None,
        binary_version: None,
        settled: None,
    };
    if it.next().is_some() {
        // Measured: `cargo-auditable` ships two binaries with different root
        // crates. Neither is "the" program.
        finding.settled = Some(IdentityStatus::Ambiguous);
        return Some(finding);
    }
    finding.ecosystem = Some(ecosystem);
    finding.name = Some(name.to_string());

    let closure_version = component.version.trim();
    if closure_version.is_empty() {
        finding.settled = Some(IdentityStatus::NoVersion);
        return Some(finding);
    }
    let bare = closure_version.strip_prefix('v').unwrap_or(closure_version);
    // Measured against deps.dev: Go's registry keys on `v2.93.0` and answers
    // the closure's `2.93.0` with the same 404 it gives a version that does
    // not exist. cargo keys on the bare form.
    let registry_version = match ecosystem {
        SelfEcosystem::Golang => format!("v{bare}"),
        SelfEcosystem::Cargo => bare.to_string(),
    };
    let coordinate = match ecosystem {
        SelfEcosystem::Golang => format!(
            "pkg:golang/{}@{}",
            name.split('/').map(encode_purl_segment).collect::<Vec<_>>().join("/"),
            encode_purl_segment(&registry_version)
        ),
        SelfEcosystem::Cargo => format!(
            "pkg:cargo/{}@{}",
            encode_purl_segment(name),
            encode_purl_segment(&registry_version)
        ),
    };
    finding.version = Some(registry_version);
    finding.candidate = Purl::new(&coordinate).ok();

    // The version the binary reports for itself, when it disagrees.
    finding.binary_version = selfs
        .iter()
        .filter_map(|s| s.version.as_deref())
        .find(|v| v.strip_prefix('v').unwrap_or(v) != bare)
        .map(str::to_string);

    let Some(candidate) = &finding.candidate else {
        finding.settled = Some(IdentityStatus::Unchecked(UncheckedReason::Unkeyable));
        return Some(finding);
    };
    if component.purl.ecosystem() != "generic" {
        finding.settled = Some(IdentityStatus::Existing);
    } else if existing_purls
        .get(candidate.as_str())
        .is_some_and(|&holder| holder != member)
    {
        finding.settled = Some(IdentityStatus::Collision);
    }
    Some(finding)
}

/// Record how a finding was settled, promoting the member when confirmed.
///
/// The one place the member's identifier changes, and it changes only for
/// [`IdentityStatus::Confirmed`] (FR-012b): an unconfirmed join is recorded
/// and never presented as the identifier.
pub fn apply_identity(
    components: &mut [ResolvedComponent],
    finding: &IdentityFinding,
    status: IdentityStatus,
) {
    let Some(component) = components.get_mut(finding.member) else {
        return;
    };
    let mut o = serde_json::Map::new();
    if let Some(v) = &finding.binary_version {
        o.insert("binary-version".into(), v.clone().into());
    }
    if let Some(c) = &finding.candidate {
        o.insert("candidate".into(), c.as_str().into());
    }
    if let IdentityStatus::Unchecked(reason) = status {
        o.insert("reason".into(), reason.wire().into());
    }
    o.insert("status".into(), status.wire().into());
    component.extra_annotations.insert(
        ANN_BINARY_IDENTITY.to_string(),
        serde_json::Value::String(serde_json::Value::Object(o).to_string()),
    );
    if status == IdentityStatus::Confirmed {
        if let Some(candidate) = &finding.candidate {
            component.purl = candidate.clone();
        }
    }
}
