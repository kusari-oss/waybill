//! Spec 1976 (#2020, #2052, #2021): a cargo component's scope, derived per
//! document from where the document's walk starts.
//!
//! The cargo reader used to give each lockfile entry one scope for the whole
//! scan: runtime when it lay in the closure of the union of every member's
//! `[dependencies]`. A crate one member uses only for tests was runtime as
//! soon as another used it, and `--split` copied that scope into every
//! sub-document, so a firmware crate's document listed its emulator and test
//! harness as shipped.
//!
//! [`derive`] walks typed edges from a set of roots instead:
//! - **Runtime:** reached through normal edges alone.
//! - **Build:** otherwise reached through a build edge, or through an edge
//!   into a proc-macro crate (`waybill:cargo-proc-macro`). What only
//!   proc-macro edges reach is listed in [`DerivedScopes::proc_macro`].
//! - **Development:** otherwise reached through a dev (or test) edge.
//!
//! The walk carries a **lockfile context** (research R6). An edge emitted
//! from a lock entry records the lockfile as `provenance.source`.
//! - **Entering** a node through such an edge sets the context to that
//!   lockfile.
//! - **Leaving** a node takes only edges with no lockfile, or the context's
//!   lockfile.
//! - **Entering a main module** clears the context: its own edges are its
//!   project's.
//!
//! One package pinned by two lockfiles is one node with both lockfiles'
//! edges (the deduplicator merges them). The context keeps each project's
//! walk on its own lockfile's edges (#2052).
//!
//! A **configured root** (an operator's `--cargo-build-args`, applied) adds
//! cargo's own sets for that crate's build instead of walking its edges.
//! Those sets are closed, so the walk does not continue from them for that
//! root. Components the unconfigured walk reaches and the configured one
//! does not are [`DerivedScopes::outside_configuration`].

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use waybill_common::resolution::{LifecycleScope, Relationship, RelationshipType, ResolvedComponent};

/// The internal annotation marking a proc-macro crate (research R4).
pub(crate) const PROC_MACRO_KEY: &str = "waybill:cargo-proc-macro";

const COMPONENT_ROLE_KEY: &str = "waybill:component-role";
const MAIN_MODULE_ROLE: &str = "main-module";

/// Cargo's own sets for one configured crate, as package URLs (research R1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ConfiguredRoot {
    /// The configured crate itself.
    pub(crate) purl: String,
    /// `cargo tree -e normal,no-proc-macro`.
    pub(crate) image: BTreeSet<String>,
    /// In `-e normal`, not in the image: proc-macros and what only they use.
    pub(crate) proc_macro: BTreeSet<String>,
    /// In `-e normal,build`, not in `-e normal`.
    pub(crate) build: BTreeSet<String>,
    /// In `-e normal,build,dev`, not in `-e normal,build`.
    pub(crate) dev: BTreeSet<String>,
}

/// The result of one walk, for `pkg:cargo` components only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DerivedScopes {
    pub(crate) scope: HashMap<String, LifecycleScope>,
    /// Build only because of a proc-macro (C62 `proc-macro`).
    pub(crate) proc_macro: HashSet<String>,
    /// Reached without the configurations, not with them (C60/C61).
    pub(crate) outside_configuration: HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    Build,
    ProcMacro,
    Dev,
}

struct Edge<'a> {
    to: &'a str,
    kind: Kind,
    lockfile: Option<String>,
}

struct Graph<'a> {
    out: HashMap<&'a str, Vec<Edge<'a>>>,
    main_modules: HashSet<&'a str>,
}

/// The ecosystem part of a package URL string (`pkg:<type>/…`).
fn ecosystem_of(purl: &str) -> &str {
    purl.strip_prefix("pkg:").and_then(|rest| rest.split('/').next()).unwrap_or("")
}

/// Each relationship's lockfile (research R6): its `provenance.source` when
/// that is a lockfile. When the source is a project directory
/// (`path+file://<dir>`, how npm and pip record a main module), it is the
/// one lockfile of the project's ecosystem in that directory, by spec
/// 1676's rule (`LockScopes::of`), read from the lockfiles the other
/// relationships record.
fn edge_lockfiles(relationships: &[Relationship]) -> Vec<Option<String>> {
    use crate::scan_fs::lock_scope::{is_lockfile, LockScopes};
    let scopes = LockScopes::new(
        relationships
            .iter()
            .filter(|r| is_lockfile(&r.provenance.source))
            .map(|r| (ecosystem_of(&r.from), r.provenance.source.as_str())),
    );
    relationships
        .iter()
        .map(|r| scopes.of(ecosystem_of(&r.from), &r.provenance.source).map(str::to_string))
        .collect()
}

fn kind_of(r: &Relationship, proc_macros: &HashSet<&str>) -> Option<Kind> {
    if !crate::resolve::scope_propagation::is_declared_edge(r) {
        return None;
    }
    if proc_macros.contains(r.to.as_str()) {
        return Some(Kind::ProcMacro);
    }
    Some(match r.relationship_type {
        RelationshipType::DependsOn | RelationshipType::OptionalDependsOn => Kind::Normal,
        RelationshipType::BuildDependsOn => Kind::Build,
        RelationshipType::DevDependsOn | RelationshipType::TestDependsOn => Kind::Dev,
        // Not a dependency; `is_declared_edge` already refused it.
        RelationshipType::Provides => return None,
    })
}

fn graph<'a>(components: &'a [ResolvedComponent], relationships: &'a [Relationship]) -> Graph<'a> {
    let proc_macros: HashSet<&str> = components
        .iter()
        .filter(|c| c.extra_annotations.get(PROC_MACRO_KEY).and_then(|v| v.as_bool()) == Some(true))
        .map(|c| c.purl.as_str())
        .collect();
    let main_modules: HashSet<&str> = components
        .iter()
        .filter(|c| c.extra_annotations.get(COMPONENT_ROLE_KEY).and_then(|v| v.as_str()) == Some(MAIN_MODULE_ROLE))
        .map(|c| c.purl.as_str())
        .collect();
    let lockfiles = edge_lockfiles(relationships);
    let mut out: HashMap<&str, Vec<Edge>> = HashMap::new();
    for (r, lockfile) in relationships.iter().zip(lockfiles) {
        let Some(kind) = kind_of(r, &proc_macros) else { continue };
        out.entry(r.from.as_str()).or_default().push(Edge { to: r.to.as_str(), kind, lockfile });
    }
    Graph { out, main_modules }
}

/// Everything reached from `seeds` through edges whose kind `follow`
/// accepts, with the lockfile context of the module documentation.
fn reach<'a>(g: &Graph<'a>, seeds: &[&'a str], follow: impl Fn(Kind) -> bool) -> HashSet<&'a str> {
    let mut seen_states: HashSet<(&str, Option<&str>)> = HashSet::new();
    let mut reached: HashSet<&str> = HashSet::new();
    let mut queue: VecDeque<(&str, Option<&str>)> = VecDeque::new();
    for &s in seeds {
        if seen_states.insert((s, None)) {
            reached.insert(s);
            queue.push_back((s, None));
        }
    }
    while let Some((node, context)) = queue.pop_front() {
        for e in g.out.get(node).into_iter().flatten() {
            if !follow(e.kind) {
                continue;
            }
            if let (Some(ctx), Some(lock)) = (context, e.lockfile.as_deref()) {
                if ctx != lock {
                    continue;
                }
            }
            let next_context = if g.main_modules.contains(e.to) { None } else { e.lockfile.as_deref().or(context) };
            if seen_states.insert((e.to, next_context)) {
                reached.insert(e.to);
                queue.push_back((e.to, next_context));
            }
        }
    }
    reached
}

struct Sets<'a> {
    runtime: HashSet<&'a str>,
    build: HashSet<&'a str>,
    proc_macro: HashSet<&'a str>,
    dev: HashSet<&'a str>,
}

fn walk<'a>(g: &Graph<'a>, seeds: &[&'a str], build_seeds: &[&'a str], configured: &'a [ConfiguredRoot]) -> Sets<'a> {
    let both: Vec<&str> = seeds.iter().chain(build_seeds).copied().collect();
    let mut runtime = reach(g, seeds, |k| k == Kind::Normal);
    let mut normal_or_proc = reach(g, seeds, |k| matches!(k, Kind::Normal | Kind::ProcMacro));
    normal_or_proc.extend(reach(g, build_seeds, |k| matches!(k, Kind::Normal | Kind::ProcMacro)));
    let mut build_all = reach(g, &both, |k| k != Kind::Dev);
    let mut all = reach(g, &both, |_| true);
    let mut proc_macro: HashSet<&str> = normal_or_proc.difference(&runtime).copied().collect();
    for c in configured {
        runtime.insert(c.purl.as_str());
        runtime.extend(c.image.iter().map(String::as_str));
        proc_macro.extend(c.proc_macro.iter().map(String::as_str));
        build_all.extend(c.proc_macro.iter().chain(&c.build).map(String::as_str));
        all.extend(c.image.iter().chain(&c.proc_macro).chain(&c.build).chain(&c.dev).map(String::as_str));
        all.insert(c.purl.as_str());
    }
    let build: HashSet<&str> = build_all.difference(&runtime).copied().collect();
    proc_macro.retain(|p| build.contains(p));
    let dev: HashSet<&str> = all.iter().filter(|p| !runtime.contains(*p) && !build.contains(*p)).copied().collect();
    Sets { runtime, build, proc_macro, dev }
}

/// Derives the scopes of the `pkg:cargo` components reached from `roots`.
///
/// `build_roots` are starting points that are themselves build-time: the
/// whole document's proc-macro members. They and what only they reach are
/// Build, as a proc-macro is wherever an edge reaches it.
///
/// `configured` lists the configurations applied to crates that are roots.
/// A configured crate is not walked from as a root; its sets stand in for
/// its walk. Another root that reaches it walks its edges unconfigured.
pub(crate) fn derive(
    roots: &[String],
    build_roots: &[String],
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    configured: &[ConfiguredRoot],
) -> DerivedScopes {
    let g = graph(components, relationships);
    let configured_roots: HashSet<&str> = configured.iter().map(|c| c.purl.as_str()).collect();
    let all_seeds: Vec<&str> = roots.iter().map(String::as_str).collect();
    let unconfigured_seeds: Vec<&str> =
        all_seeds.iter().copied().filter(|r| !configured_roots.contains(r)).collect();
    let applied: Vec<ConfiguredRoot> =
        configured.iter().filter(|c| all_seeds.contains(&c.purl.as_str())).cloned().collect();

    let build_seeds: Vec<&str> = build_roots.iter().map(String::as_str).collect();
    let with = walk(&g, &unconfigured_seeds, &build_seeds, &applied);
    let cargo: HashSet<&str> =
        components.iter().map(|c| c.purl.as_str()).filter(|p| p.starts_with("pkg:cargo/")).collect();
    let mut out = DerivedScopes::default();
    for (set, scope) in [
        (&with.runtime, LifecycleScope::Runtime),
        (&with.build, LifecycleScope::Build),
        (&with.dev, LifecycleScope::Development),
    ] {
        for p in set.iter().filter(|p| cargo.contains(*p)) {
            out.scope.insert((*p).to_string(), scope);
        }
    }
    out.proc_macro = with.proc_macro.iter().filter(|p| cargo.contains(*p)).map(|p| (*p).to_string()).collect();
    if !applied.is_empty() {
        let without = walk(&g, &all_seeds, &build_seeds, &[]);
        let reached_with: HashSet<&str> =
            with.runtime.iter().chain(&with.build).chain(&with.dev).copied().collect();
        out.outside_configuration = without
            .runtime
            .iter()
            .chain(&without.build)
            .chain(&without.dev)
            .filter(|p| cargo.contains(*p) && !reached_with.contains(*p))
            .map(|p| (*p).to_string())
            .collect();
    }
    out
}

/// Spec 1976 (#2052, research R6): what a `--split` projection reaches from
/// its subject, over the relationships `follows` accepts,
/// with the lockfile context of the module documentation. Returns the
/// reached package URLs and the indices of the relationships the walk
/// followed.
pub(crate) fn project_reach(
    root: &str,
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    follows: impl Fn(&RelationshipType) -> bool,
) -> (HashSet<String>, BTreeSet<usize>) {
    let main_modules: HashSet<&str> = components
        .iter()
        .filter(|c| c.extra_annotations.get(COMPONENT_ROLE_KEY).and_then(|v| v.as_str()) == Some(MAIN_MODULE_ROLE))
        .map(|c| c.purl.as_str())
        .collect();
    let lockfiles = edge_lockfiles(relationships);
    // (relationship index, target, lockfile) per source.
    type Out<'r> = HashMap<&'r str, Vec<(usize, &'r str, Option<&'r str>)>>;
    let mut out: Out<'_> = HashMap::new();
    for (i, r) in relationships.iter().enumerate().filter(|(_, r)| follows(&r.relationship_type)) {
        out.entry(r.from.as_str()).or_default().push((i, r.to.as_str(), lockfiles[i].as_deref()));
    }
    let mut reached: HashSet<String> = HashSet::from([root.to_string()]);
    let mut followed: BTreeSet<usize> = BTreeSet::new();
    let mut seen: HashSet<(&str, Option<&str>)> = HashSet::from([(root, None)]);
    let mut queue: VecDeque<(&str, Option<&str>)> = VecDeque::from([(root, None)]);
    while let Some((node, context)) = queue.pop_front() {
        for &(i, to, lockfile) in out.get(node).into_iter().flatten() {
            if let (Some(ctx), Some(lock)) = (context, lockfile) {
                if ctx != lock {
                    continue;
                }
            }
            followed.insert(i);
            let next = if main_modules.contains(to) { None } else { lockfile.or(context) };
            reached.insert(to.to_string());
            if seen.insert((to, next)) {
                queue.push_back((to, next));
            }
        }
    }
    (reached, followed)
}

/// A `--split` document's cargo scopes (research R5): derived from its
/// subject alone, and written onto the projected components.
pub(crate) fn apply_split_document(
    subject: &str,
    components: &mut [ResolvedComponent],
    relationships: &[Relationship],
    configured: &[ConfiguredRoot],
) {
    if !subject.starts_with("pkg:cargo/") && !components.iter().any(|c| c.purl.as_str().starts_with("pkg:cargo/")) {
        return;
    }
    let derived = derive(&[subject.to_string()], &[], components, relationships, configured);
    write_scopes(components, &derived);
    record_cargo_metadata(components, relationships, &derived, |cs, rs| {
        derive(&[subject.to_string()], &[], cs, rs, configured)
    });
}

/// Spec 1990 (#2134, research R5): writes C345 `{"source": "cargo-home",
/// "from": "cargo metadata", "decided": ["scope"]}` on each cargo component
/// whose scope in this document `cargo metadata` decided. It is measured:
/// `rederive` runs again without what `cargo metadata` told the reader (its
/// proc-macro marks and build-only edges, the cargo reader's
/// `waybill:cargo-metadata-facts`), and a component whose scope then differs,
/// or whose activation the reader took from it, gets the record. A record
/// from another document's derivation is replaced.
fn record_cargo_metadata(
    components: &mut [ResolvedComponent],
    relationships: &[Relationship],
    derived: &DerivedScopes,
    rederive: impl Fn(&[ResolvedComponent], &[Relationship]) -> DerivedScopes,
) {
    use crate::scan_fs::package_db::cargo::sections::METADATA_FACTS_KEY;
    let fact = |c: &ResolvedComponent, f: &str| {
        c.extra_annotations.get(METADATA_FACTS_KEY).and_then(|v| v.get(f)).and_then(|v| v.as_bool()) == Some(true)
    };
    if !components.iter().any(|c| c.extra_annotations.contains_key(METADATA_FACTS_KEY)) {
        return;
    }
    let mut without_components = components.to_vec();
    for c in without_components.iter_mut().filter(|c| fact(c, "proc-macro")) {
        c.extra_annotations.remove(PROC_MACRO_KEY);
    }
    let build_from: HashSet<&str> =
        components.iter().filter(|c| fact(c, "build")).map(|c| c.purl.as_str()).collect();
    let mut without_relationships = relationships.to_vec();
    for r in without_relationships.iter_mut() {
        if r.relationship_type == RelationshipType::BuildDependsOn && build_from.contains(r.from.as_str()) {
            r.relationship_type = RelationshipType::DependsOn;
        }
    }
    let without = rederive(&without_components, &without_relationships);
    const KEY: &str = "waybill:management-source";
    for c in components.iter_mut().filter(|c| c.purl.as_str().starts_with("pkg:cargo/")) {
        let purl = c.purl.as_str();
        let decided = fact(c, "activation") || derived.scope.get(purl) != without.scope.get(purl);
        if let Some(serde_json::Value::Array(elements)) = c.extra_annotations.get_mut(KEY) {
            elements.retain(|e| !(e["source"] == "cargo-home" && e["from"] == "cargo metadata"));
            if elements.is_empty() {
                c.extra_annotations.remove(KEY);
            }
        }
        if decided {
            crate::scan_fs::package_db::add_management_records(
                &mut c.extra_annotations,
                [("cargo-home".to_string(), "cargo metadata".to_string(), "scope")],
            );
        }
    }
}

/// C61's key, and its value for a crate an applied configuration leaves out
/// (research R7).
pub(crate) const BUILD_INCLUSION_DERIVATION_KEY: &str = "waybill:build-inclusion-derivation";
pub(crate) const DERIVATION_CARGO_CONFIGURATION: &str = "cargo-configuration";

/// C62's value for a cargo component that is Build only because of a
/// proc-macro (research R7).
pub(crate) const DERIVATION_PROC_MACRO: &str = "proc-macro";

/// Writes a derivation onto the `pkg:cargo` components it covers.
///
/// - **Runtime** replaces a scope the reader set (a reader's `Optional`
///   stays, since optional means it may ship). Where the reader set none,
///   none stays: the two read the same in every format.
/// - **Build and Development** are written as derived.
/// - **C62 `proc-macro`** is written on proc-macro-only Build components and
///   removed from any other component that carried it.
/// - Components the walk did not reach keep what they had.
pub(crate) fn write_scopes(components: &mut [ResolvedComponent], derived: &DerivedScopes) {
    use crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION;
    use waybill_common::resolution::BuildInclusion;
    for c in components.iter_mut() {
        let purl = c.purl.as_str();
        // C60/C61 (research R7): outside an applied configuration in this
        // document, or no longer (a mark copied from another document).
        let marked = c.extra_annotations.get(BUILD_INCLUSION_DERIVATION_KEY).and_then(|v| v.as_str())
            == Some(DERIVATION_CARGO_CONFIGURATION);
        if derived.outside_configuration.contains(purl) {
            c.build_inclusion = Some(BuildInclusion::NotNeeded);
            c.extra_annotations
                .insert(BUILD_INCLUSION_DERIVATION_KEY.to_string(), DERIVATION_CARGO_CONFIGURATION.into());
        } else if marked {
            c.build_inclusion = None;
            c.extra_annotations.remove(BUILD_INCLUSION_DERIVATION_KEY);
        }
        let purl = c.purl.as_str();
        let Some(scope) = derived.scope.get(purl).copied() else { continue };
        c.lifecycle_scope = match (scope, c.lifecycle_scope) {
            (LifecycleScope::Runtime, None) => None,
            (LifecycleScope::Runtime, Some(LifecycleScope::Optional)) => Some(LifecycleScope::Optional),
            (s, _) => Some(s),
        };
        let is_proc_macro = scope == LifecycleScope::Build && derived.proc_macro.contains(purl);
        let carries = c.extra_annotations.get(ANN_SCOPE_DERIVATION).and_then(|v| v.as_str()) == Some(DERIVATION_PROC_MACRO);
        if is_proc_macro {
            c.extra_annotations.insert(ANN_SCOPE_DERIVATION.to_string(), DERIVATION_PROC_MACRO.into());
        } else if carries {
            c.extra_annotations.remove(ANN_SCOPE_DERIVATION);
        }
    }
}

/// The cargo workspace members: every `pkg:cargo` main module.
pub(crate) fn cargo_members(components: &[ResolvedComponent]) -> Vec<String> {
    let mut out: Vec<String> = components
        .iter()
        .filter(|c| c.purl.as_str().starts_with("pkg:cargo/"))
        .filter(|c| c.extra_annotations.get(COMPONENT_ROLE_KEY).and_then(|v| v.as_str()) == Some(MAIN_MODULE_ROLE))
        .map(|c| c.purl.as_str().to_string())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// `pass:cargo-scopes` (research R5): the whole document's cargo scopes,
/// derived from every workspace member, since the document's subject
/// reaches every member.
pub(crate) fn apply_whole_document(
    components: &mut [ResolvedComponent],
    relationships: &[Relationship],
    configured: &[ConfiguredRoot],
) {
    let members = cargo_members(components);
    if members.is_empty() {
        return;
    }
    let is_proc_macro = |purl: &str| {
        components.iter().any(|c| {
            c.purl.as_str() == purl && c.extra_annotations.get(PROC_MACRO_KEY).and_then(|v| v.as_bool()) == Some(true)
        })
    };
    let (build_roots, roots): (Vec<String>, Vec<String>) = members.into_iter().partition(|m| is_proc_macro(m));
    let derived = derive(&roots, &build_roots, components, relationships, configured);
    write_scopes(components, &derived);
    // Members' proc-macro marks are their manifests', never `cargo
    // metadata`'s, so the same partition serves the second derivation.
    record_cargo_metadata(components, relationships, &derived, |cs, rs| derive(&roots, &build_roots, cs, rs, configured));
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::EnrichmentProvenance;

    fn p(name: &str) -> String {
        format!("pkg:cargo/{name}@1.0.0")
    }

    fn comp(name: &str, main: bool, proc_macro: bool) -> ResolvedComponent {
        let mut c = crate::generate::graph_completeness::test_support::mk_component(&p(name));
        if main {
            c.extra_annotations.insert(COMPONENT_ROLE_KEY.into(), MAIN_MODULE_ROLE.into());
        }
        if proc_macro {
            c.extra_annotations.insert(PROC_MACRO_KEY.into(), true.into());
        }
        c
    }

    fn rel(from: &str, to: &str, t: RelationshipType, lock: &str) -> Relationship {
        Relationship {
            from: p(from),
            to: p(to),
            relationship_type: t,
            provenance: EnrichmentProvenance { source: lock.to_string(), data_type: "package-database-depends".into() },
        }
    }

    use RelationshipType::{BuildDependsOn as B, DependsOn as N, DevDependsOn as D};

    fn derive_t(roots: &[String], comps: &[ResolvedComponent], rels: &[Relationship], conf: &[ConfiguredRoot]) -> DerivedScopes {
        derive(roots, &[], comps, rels, conf)
    }

    /// Spec 1990 (research R5): a scope that `cargo metadata`'s facts
    /// decided carries C345; one they did not decide carries none, and a
    /// record another document's derivation left is removed.
    #[test]
    fn s1990_scopes_cargo_metadata_decided_are_recorded() {
        use crate::scan_fs::package_db::cargo::sections::METADATA_FACTS_KEY;
        let mut derive_ = comp("serde_derive", false, true);
        derive_.extra_annotations.insert(METADATA_FACTS_KEY.into(), serde_json::json!({"proc-macro": true}));
        let mut stale = comp("serde", false, false);
        stale.extra_annotations.insert(
            "waybill:management-source".into(),
            serde_json::json!([{"source": "cargo-home", "from": "cargo metadata", "decided": ["scope"]}]),
        );
        let mut comps = vec![comp("app", true, false), stale, derive_, comp("syn", false, false)];
        let rels = vec![
            rel("app", "serde", N, "/w/Cargo.lock"),
            rel("serde", "serde_derive", N, "/w/Cargo.lock"),
            rel("serde_derive", "syn", N, "/w/Cargo.lock"),
        ];
        apply_whole_document(&mut comps, &rels, &[]);
        let record = serde_json::json!([{"source": "cargo-home", "from": "cargo metadata", "decided": ["scope"]}]);
        let c345 = |n: &str| comps.iter().find(|c| c.purl.as_str() == p(n)).unwrap().extra_annotations.get("waybill:management-source").cloned();
        assert_eq!(c345("serde_derive"), Some(record.clone()));
        assert_eq!(c345("syn"), Some(record));
        assert_eq!(c345("serde"), None, "a runtime crate either way records nothing, and a stale record goes");
        assert_eq!(c345("app"), None);
    }

    #[test]
    fn a_proc_macro_member_is_a_build_root() {
        let comps = vec![comp("fw", true, false), comp("derive", true, true), comp("syn", false, false)];
        let rels = vec![rel("fw", "derive", N, "/w/Cargo.lock"), rel("derive", "syn", N, "/w/Cargo.lock")];
        let d = derive(&[p("fw")], &[p("derive")], &comps, &rels, &[]);
        assert_eq!(scope_of(&d, "derive"), Some(LifecycleScope::Build));
        assert_eq!(scope_of(&d, "syn"), Some(LifecycleScope::Build));
        assert!(d.proc_macro.contains(&p("derive")) && d.proc_macro.contains(&p("syn")));
    }

    fn scope_of(d: &DerivedScopes, name: &str) -> Option<LifecycleScope> {
        d.scope.get(&p(name)).copied()
    }

    #[test]
    fn kinds_give_runtime_build_and_development() {
        let comps = vec![comp("fw", true, false), comp("cfgif", false, false), comp("cc", false, false),
                         comp("hex", false, false), comp("leaf", false, false)];
        let rels = vec![rel("fw", "cfgif", N, "/w/Cargo.lock"), rel("fw", "cc", B, "/w/Cargo.lock"),
                        rel("fw", "hex", D, "/w/Cargo.lock"), rel("hex", "leaf", N, "/w/Cargo.lock")];
        let d = derive_t(&[p("fw")], &comps, &rels, &[]);
        assert_eq!(scope_of(&d, "fw"), Some(LifecycleScope::Runtime));
        assert_eq!(scope_of(&d, "cfgif"), Some(LifecycleScope::Runtime));
        assert_eq!(scope_of(&d, "cc"), Some(LifecycleScope::Build));
        assert_eq!(scope_of(&d, "hex"), Some(LifecycleScope::Development));
        assert_eq!(scope_of(&d, "leaf"), Some(LifecycleScope::Development), "below a dev edge");
    }

    #[test]
    fn the_strongest_path_wins() {
        let comps = vec![comp("fw", true, false), comp("tool", true, false), comp("hex", false, false)];
        let rels = vec![rel("fw", "hex", D, "/w/Cargo.lock"), rel("tool", "hex", N, "/w/Cargo.lock")];
        // From both members (the whole document): `tool` ships `hex`.
        let whole = derive_t(&[p("fw"), p("tool")], &comps, &rels, &[]);
        assert_eq!(scope_of(&whole, "hex"), Some(LifecycleScope::Runtime));
        // From `fw` alone (its `--split` document): a dev dependency.
        let fw = derive_t(&[p("fw")], &comps, &rels, &[]);
        assert_eq!(scope_of(&fw, "hex"), Some(LifecycleScope::Development));
        assert_eq!(scope_of(&fw, "tool"), None, "not reached from fw");
        // Build beats development.
        let rels2 = vec![rel("fw", "hex", D, "/w/Cargo.lock"), rel("fw", "hex", B, "/w/Cargo.lock")];
        assert_eq!(scope_of(&derive_t(&[p("fw")], &comps, &rels2, &[]), "hex"), Some(LifecycleScope::Build));
    }

    #[test]
    fn a_proc_macro_and_what_only_it_uses_are_build() {
        let comps = vec![comp("fw", true, false), comp("derive", false, true), comp("syn", false, false),
                         comp("lib", false, false)];
        let rels = vec![rel("fw", "derive", N, "/w/Cargo.lock"), rel("derive", "syn", N, "/w/Cargo.lock"),
                        rel("fw", "lib", N, "/w/Cargo.lock")];
        let d = derive_t(&[p("fw")], &comps, &rels, &[]);
        assert_eq!(scope_of(&d, "derive"), Some(LifecycleScope::Build));
        assert_eq!(scope_of(&d, "syn"), Some(LifecycleScope::Build));
        assert!(d.proc_macro.contains(&p("derive")) && d.proc_macro.contains(&p("syn")));
        assert_eq!(scope_of(&d, "lib"), Some(LifecycleScope::Runtime));
        // `syn` used normally by `lib` too: runtime, and not proc-macro.
        let mut rels2 = rels.clone();
        rels2.push(rel("lib", "syn", N, "/w/Cargo.lock"));
        let d2 = derive_t(&[p("fw")], &comps, &rels2, &[]);
        assert_eq!(scope_of(&d2, "syn"), Some(LifecycleScope::Runtime));
        assert!(!d2.proc_macro.contains(&p("syn")));
    }

    #[test]
    fn the_lockfile_context_keeps_a_walk_on_its_own_lockfile() {
        // `shared` is pinned by two lockfiles; each pins a different `leaf`.
        let comps = vec![comp("app", true, false), comp("runner", true, false), comp("shared", false, false),
                         comp("leaf", false, false), comp("leaf2", false, false)];
        let rels = vec![
            rel("app", "shared", N, "/r/app/Cargo.lock"),
            rel("shared", "leaf", N, "/r/app/Cargo.lock"),
            rel("runner", "shared", N, "/r/runner/Cargo.lock"),
            rel("shared", "leaf2", N, "/r/runner/Cargo.lock"),
        ];
        let app = derive_t(&[p("app")], &comps, &rels, &[]);
        assert_eq!(scope_of(&app, "leaf"), Some(LifecycleScope::Runtime));
        assert_eq!(scope_of(&app, "leaf2"), None, "the other lockfile's edge is not followed");
        let both = derive_t(&[p("app"), p("runner")], &comps, &rels, &[]);
        assert_eq!(scope_of(&both, "leaf2"), Some(LifecycleScope::Runtime));
        // An edge with no lockfile is followed from any context.
        let mut rels2 = rels.clone();
        rels2.push(rel("shared", "leaf2", N, "binary-tier"));
        assert_eq!(scope_of(&derive_t(&[p("app")], &comps, &rels2, &[]), "leaf2"), Some(LifecycleScope::Runtime));
        // A main module clears the context: `app` reaches `runner`, whose own edges are followed.
        let mut rels3 = rels.clone();
        rels3.push(rel("app", "runner", N, "/r/app/Cargo.lock"));
        assert_eq!(scope_of(&derive_t(&[p("app")], &comps, &rels3, &[]), "leaf2"), Some(LifecycleScope::Runtime));
    }

    #[test]
    fn a_configured_root_contributes_only_its_sets() {
        let comps = vec![comp("rom", true, false), comp("drivers", false, false), comp("windows", false, false),
                         comp("derive", false, true), comp("cc", false, false), comp("emu", false, false),
                         comp("tool", true, false)];
        let rels = vec![
            rel("rom", "drivers", N, "/w/Cargo.lock"),
            rel("drivers", "windows", N, "/w/Cargo.lock"),
            rel("rom", "derive", N, "/w/Cargo.lock"),
            rel("rom", "cc", B, "/w/Cargo.lock"),
            rel("rom", "emu", D, "/w/Cargo.lock"),
            rel("tool", "drivers", N, "/w/Cargo.lock"),
        ];
        let conf = ConfiguredRoot {
            purl: p("rom"),
            image: [p("rom"), p("drivers")].into(),
            proc_macro: [p("derive")].into(),
            build: [p("cc")].into(),
            dev: [p("emu")].into(),
        };
        let rom = derive_t(&[p("rom")], &comps, &rels, std::slice::from_ref(&conf));
        assert_eq!(scope_of(&rom, "drivers"), Some(LifecycleScope::Runtime));
        assert_eq!(scope_of(&rom, "derive"), Some(LifecycleScope::Build));
        assert!(rom.proc_macro.contains(&p("derive")));
        assert_eq!(scope_of(&rom, "cc"), Some(LifecycleScope::Build));
        assert_eq!(scope_of(&rom, "emu"), Some(LifecycleScope::Development));
        assert_eq!(scope_of(&rom, "windows"), None);
        assert_eq!(rom.outside_configuration, [p("windows")].into_iter().collect());
        // The whole document: `tool` reaches `drivers` and walks it unconfigured.
        let whole = derive_t(&[p("rom"), p("tool")], &comps, &rels, std::slice::from_ref(&conf));
        assert_eq!(scope_of(&whole, "windows"), Some(LifecycleScope::Runtime));
        assert!(whole.outside_configuration.is_empty());
        // A configuration for a crate that is not a root is not applied.
        let tool = derive_t(&[p("tool")], &comps, &rels, std::slice::from_ref(&conf));
        assert!(tool.outside_configuration.is_empty());
        assert_eq!(scope_of(&tool, "windows"), Some(LifecycleScope::Runtime));
    }

    #[test]
    fn the_result_does_not_depend_on_order() {
        let comps = vec![comp("fw", true, false), comp("tool", true, false), comp("hex", false, false),
                         comp("derive", false, true), comp("syn", false, false), comp("cc", false, false)];
        let mut rels = vec![
            rel("fw", "hex", D, "/w/Cargo.lock"), rel("tool", "hex", N, "/w/Cargo.lock"),
            rel("fw", "derive", N, "/w/Cargo.lock"), rel("derive", "syn", N, "/w/Cargo.lock"),
            rel("fw", "cc", B, "/w/Cargo.lock"), rel("cc", "syn", N, "/w/Cargo.lock"),
        ];
        let roots = vec![p("fw"), p("tool")];
        let first = derive_t(&roots, &comps, &rels, &[]);
        rels.reverse();
        let mut comps2 = comps.clone();
        comps2.reverse();
        let mut roots2 = roots.clone();
        roots2.reverse();
        assert_eq!(derive_t(&roots2, &comps2, &rels, &[]), first);
    }
}
