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
    lockfile: Option<&'a str>,
}

struct Graph<'a> {
    out: HashMap<&'a str, Vec<Edge<'a>>>,
    main_modules: HashSet<&'a str>,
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
    let mut out: HashMap<&str, Vec<Edge<'a>>> = HashMap::new();
    for r in relationships {
        let Some(kind) = kind_of(r, &proc_macros) else { continue };
        let source = r.provenance.source.as_str();
        let lockfile = crate::scan_fs::lock_scope::is_lockfile(source).then_some(source);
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
            if let (Some(ctx), Some(lock)) = (context, e.lockfile) {
                if ctx != lock {
                    continue;
                }
            }
            let next_context = if g.main_modules.contains(e.to) { None } else { e.lockfile.or(context) };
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

fn walk<'a>(g: &Graph<'a>, seeds: &[&'a str], configured: &'a [ConfiguredRoot]) -> Sets<'a> {
    let mut runtime = reach(g, seeds, |k| k == Kind::Normal);
    let normal_or_proc = reach(g, seeds, |k| matches!(k, Kind::Normal | Kind::ProcMacro));
    let mut build_all = reach(g, seeds, |k| k != Kind::Dev);
    let mut all = reach(g, seeds, |_| true);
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
/// `configured` lists the configurations applied to crates that are roots.
/// A configured crate is not walked from as a root; its sets stand in for
/// its walk. Another root that reaches it walks its edges unconfigured.
pub(crate) fn derive(
    roots: &[String],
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

    let with = walk(&g, &unconfigured_seeds, &applied);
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
        let without = walk(&g, &all_seeds, &[]);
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

    fn scope_of(d: &DerivedScopes, name: &str) -> Option<LifecycleScope> {
        d.scope.get(&p(name)).copied()
    }

    #[test]
    fn kinds_give_runtime_build_and_development() {
        let comps = vec![comp("fw", true, false), comp("cfgif", false, false), comp("cc", false, false),
                         comp("hex", false, false), comp("leaf", false, false)];
        let rels = vec![rel("fw", "cfgif", N, "/w/Cargo.lock"), rel("fw", "cc", B, "/w/Cargo.lock"),
                        rel("fw", "hex", D, "/w/Cargo.lock"), rel("hex", "leaf", N, "/w/Cargo.lock")];
        let d = derive(&[p("fw")], &comps, &rels, &[]);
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
        let whole = derive(&[p("fw"), p("tool")], &comps, &rels, &[]);
        assert_eq!(scope_of(&whole, "hex"), Some(LifecycleScope::Runtime));
        // From `fw` alone (its `--split` document): a dev dependency.
        let fw = derive(&[p("fw")], &comps, &rels, &[]);
        assert_eq!(scope_of(&fw, "hex"), Some(LifecycleScope::Development));
        assert_eq!(scope_of(&fw, "tool"), None, "not reached from fw");
        // Build beats development.
        let rels2 = vec![rel("fw", "hex", D, "/w/Cargo.lock"), rel("fw", "hex", B, "/w/Cargo.lock")];
        assert_eq!(scope_of(&derive(&[p("fw")], &comps, &rels2, &[]), "hex"), Some(LifecycleScope::Build));
    }

    #[test]
    fn a_proc_macro_and_what_only_it_uses_are_build() {
        let comps = vec![comp("fw", true, false), comp("derive", false, true), comp("syn", false, false),
                         comp("lib", false, false)];
        let rels = vec![rel("fw", "derive", N, "/w/Cargo.lock"), rel("derive", "syn", N, "/w/Cargo.lock"),
                        rel("fw", "lib", N, "/w/Cargo.lock")];
        let d = derive(&[p("fw")], &comps, &rels, &[]);
        assert_eq!(scope_of(&d, "derive"), Some(LifecycleScope::Build));
        assert_eq!(scope_of(&d, "syn"), Some(LifecycleScope::Build));
        assert!(d.proc_macro.contains(&p("derive")) && d.proc_macro.contains(&p("syn")));
        assert_eq!(scope_of(&d, "lib"), Some(LifecycleScope::Runtime));
        // `syn` used normally by `lib` too: runtime, and not proc-macro.
        let mut rels2 = rels.clone();
        rels2.push(rel("lib", "syn", N, "/w/Cargo.lock"));
        let d2 = derive(&[p("fw")], &comps, &rels2, &[]);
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
        let app = derive(&[p("app")], &comps, &rels, &[]);
        assert_eq!(scope_of(&app, "leaf"), Some(LifecycleScope::Runtime));
        assert_eq!(scope_of(&app, "leaf2"), None, "the other lockfile's edge is not followed");
        let both = derive(&[p("app"), p("runner")], &comps, &rels, &[]);
        assert_eq!(scope_of(&both, "leaf2"), Some(LifecycleScope::Runtime));
        // An edge with no lockfile is followed from any context.
        let mut rels2 = rels.clone();
        rels2.push(rel("shared", "leaf2", N, "binary-tier"));
        assert_eq!(scope_of(&derive(&[p("app")], &comps, &rels2, &[]), "leaf2"), Some(LifecycleScope::Runtime));
        // A main module clears the context: `app` reaches `runner`, whose own edges are followed.
        let mut rels3 = rels.clone();
        rels3.push(rel("app", "runner", N, "/r/app/Cargo.lock"));
        assert_eq!(scope_of(&derive(&[p("app")], &comps, &rels3, &[]), "leaf2"), Some(LifecycleScope::Runtime));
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
        let rom = derive(&[p("rom")], &comps, &rels, std::slice::from_ref(&conf));
        assert_eq!(scope_of(&rom, "drivers"), Some(LifecycleScope::Runtime));
        assert_eq!(scope_of(&rom, "derive"), Some(LifecycleScope::Build));
        assert!(rom.proc_macro.contains(&p("derive")));
        assert_eq!(scope_of(&rom, "cc"), Some(LifecycleScope::Build));
        assert_eq!(scope_of(&rom, "emu"), Some(LifecycleScope::Development));
        assert_eq!(scope_of(&rom, "windows"), None);
        assert_eq!(rom.outside_configuration, [p("windows")].into_iter().collect());
        // The whole document: `tool` reaches `drivers` and walks it unconfigured.
        let whole = derive(&[p("rom"), p("tool")], &comps, &rels, std::slice::from_ref(&conf));
        assert_eq!(scope_of(&whole, "windows"), Some(LifecycleScope::Runtime));
        assert!(whole.outside_configuration.is_empty());
        // A configuration for a crate that is not a root is not applied.
        let tool = derive(&[p("tool")], &comps, &rels, std::slice::from_ref(&conf));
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
        let first = derive(&roots, &comps, &rels, &[]);
        rels.reverse();
        let mut comps2 = comps.clone();
        comps2.reverse();
        let mut roots2 = roots.clone();
        roots2.reverse();
        assert_eq!(derive(&roots2, &comps2, &rels, &[]), first);
    }
}
