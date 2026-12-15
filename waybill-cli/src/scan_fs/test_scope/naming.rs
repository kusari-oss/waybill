//! Spec 1715 (#1913, #1896): a file a test-scoped program names in its own
//! read-only data is test payload (`contracts/naming-rule.md`).
//!
//! The binary tier records what each binary names (`binary::file_names`);
//! this module decides which of those names reach a file, and runs the
//! closure that passes a scope on through helpers.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use waybill_common::resolution::{Relationship, RelationshipType, ResolvedComponent};

use super::{kind, os_owned, root_relative, Inputs};
use crate::scan_fs::binary::file_names::{COMPILED_SOURCE_DIRS_KEY, NAMES_FILES_KEY};

/// Install-layout directory names: the GNU installation directories'
/// base names plus multilib (research R2). Sharing one is no evidence: on
/// the ROCm SDK, `bin/` would have test-scoped `MIOpenDriver` and two
/// benchmark tools, and a `lib` segment `librocprofiler-sdk.so`.
pub(crate) const LAYOUT: [&str; 10] = ["bin", "sbin", "lib", "lib32", "lib64", "libexec", "include", "share", "etc", "var"];
/// Build-tree names: never a source segment that qualifies a directory
/// (FR-003).
pub(crate) const BUILD_TREE: [&str; 4] = ["src", "build", "test", "tests"];

/// Which arm of FR-003 a name reached a file by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Arm {
    SameDirectory,
    SourceSegment(String),
}

impl Arm {
    pub(crate) fn wire(&self) -> String {
        match self {
            Self::SameDirectory => "same-directory".to_string(),
            Self::SourceSegment(s) => format!("source-segment:{s}"),
        }
    }
}

/// What held a file runtime (FR-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Evidence {
    Name,
    Dependent,
}

impl Evidence {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Dependent => "dependent",
        }
    }
}

/// One component, as the rule sees it.
struct Node {
    /// Root-relative source paths, in the component's order.
    paths: Vec<PathBuf>,
    /// The tree file names it carries (empty for anything but a binary).
    names: BTreeSet<String>,
    /// Its compiled-source directory segments.
    dirs: BTreeSet<String>,
    /// A file component this rule may scope, ignoring its current scope:
    /// a binary or file-tier component, every path root-relative, not
    /// truncated, not OS-owned.
    target: bool,
    purl: String,
}

/// The static facts, built once per pass.
pub(crate) struct Index {
    nodes: Vec<Node>,
    /// Base name -> (component, path index).
    by_name: HashMap<String, Vec<(usize, usize)>>,
    /// PURL -> components carrying it.
    by_purl: HashMap<String, Vec<usize>>,
    /// Component -> components that depend on it at runtime
    /// (`DependsOn`, `OptionalDependsOn`).
    dependents: Vec<Vec<usize>>,
}

/// What one closure decided.
#[derive(Debug, Default)]
pub(crate) struct Closure {
    /// Scoped component -> per path: (path, namer, arm).
    pub(crate) scoped: BTreeMap<usize, Vec<(PathBuf, usize, Arm)>>,
    /// Held component -> (evidence component, evidence).
    pub(crate) held: BTreeMap<usize, (usize, Evidence)>,
}

fn runtime_dependency(t: &RelationshipType) -> bool {
    match t {
        RelationshipType::DependsOn | RelationshipType::OptionalDependsOn => true,
        // Spec 1960: `provides` is not a dependency, so it holds nothing.
        RelationshipType::DevDependsOn
        | RelationshipType::BuildDependsOn
        | RelationshipType::TestDependsOn
        | RelationshipType::Provides => false,
    }
}

fn string_set(v: Option<&serde_json::Value>) -> BTreeSet<String> {
    match v {
        Some(serde_json::Value::Object(o)) => o.keys().cloned().collect(),
        Some(serde_json::Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => BTreeSet::new(),
    }
}

fn segments(dir: &Path) -> impl Iterator<Item = &str> {
    dir.components().filter_map(|c| match c {
        Component::Normal(s) => s.to_str(),
        _ => None,
    })
}

impl Index {
    pub(crate) fn new(components: &[ResolvedComponent], relationships: &[Relationship], inputs: &Inputs, roots: &[PathBuf]) -> Index {
        let mut nodes = Vec::with_capacity(components.len());
        let mut by_name: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        let mut by_purl: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, c) in components.iter().enumerate() {
            by_purl.entry(c.purl.as_str().to_string()).or_default().push(i);
            let rel: Vec<Option<PathBuf>> = c.evidence.source_file_paths.iter().map(|p| root_relative(p, roots)).collect();
            let paths: Vec<PathBuf> = rel.iter().flatten().cloned().collect();
            let truncated = c.extra_annotations.contains_key(crate::scan_fs::file_tier::FILE_PATHS_TRUNCATED_KEY);
            let target = matches!(kind(c), Some(super::Kind::BinaryFile | super::Kind::FileTier))
                && !paths.is_empty()
                && rel.iter().all(Option::is_some)
                && !truncated
                && !c.evidence.source_file_paths.iter().any(|p| os_owned(p, inputs, roots));
            if target {
                for (pi, p) in paths.iter().enumerate() {
                    if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                        by_name.entry(n.to_string()).or_default().push((i, pi));
                    }
                }
            }
            nodes.push(Node {
                paths,
                names: string_set(c.extra_annotations.get(NAMES_FILES_KEY)),
                dirs: string_set(c.extra_annotations.get(COMPILED_SOURCE_DIRS_KEY)),
                target,
                purl: c.purl.as_str().to_string(),
            });
        }
        let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); components.len()];
        for r in relationships.iter().filter(|r| runtime_dependency(&r.relationship_type)) {
            if let (Some(froms), Some(tos)) = (by_purl.get(&r.from), by_purl.get(&r.to)) {
                for &t in tos {
                    dependents[t].extend(froms.iter().copied());
                }
            }
        }
        for d in &mut dependents {
            d.sort_unstable();
            d.dedup();
        }
        Index { nodes, by_name, by_purl, dependents }
    }

    /// Root-relative first path of a component, for the wire and logs.
    pub(crate) fn first_path(&self, i: usize) -> Option<&Path> {
        self.nodes.get(i).and_then(|n| n.paths.first()).map(PathBuf::as_path)
    }

    /// Whether `i` is a file component this rule may scope (scope aside).
    pub(crate) fn is_target(&self, i: usize) -> bool {
        self.nodes.get(i).is_some_and(|n| n.target)
    }

    /// The root-relative paths of a component.
    pub(crate) fn paths(&self, i: usize) -> &[PathBuf] {
        self.nodes.get(i).map(|n| n.paths.as_slice()).unwrap_or(&[])
    }

    /// Every (target component, path index, arm) `namer` reaches.
    pub(crate) fn reaches(&self, namer: usize) -> Vec<(usize, usize, Arm)> {
        let Some(n) = self.nodes.get(namer) else { return Vec::new() };
        let own_dirs: BTreeSet<&Path> = n.paths.iter().map(|p| p.parent().unwrap_or(Path::new(""))).collect();
        let mut out = Vec::new();
        for name in &n.names {
            for &(t, pi) in self.by_name.get(name).map(Vec::as_slice).unwrap_or(&[]) {
                if t == namer {
                    continue;
                }
                let dir = self.nodes[t].paths[pi].parent().unwrap_or(Path::new(""));
                let arm = if own_dirs.contains(dir) {
                    let last = segments(dir).last();
                    (!last.is_some_and(|s| LAYOUT.contains(&s))).then_some(Arm::SameDirectory)
                } else {
                    segments(dir)
                        .filter(|s| n.dirs.contains(*s) && !LAYOUT.contains(s) && !BUILD_TREE.contains(s))
                        .min()
                        .map(|s| Arm::SourceSegment(s.to_string()))
                };
                if let Some(arm) = arm {
                    out.push((t, pi, arm));
                }
            }
        }
        out
    }

    /// The fixed point (`contracts/naming-rule.md`, Closure): what
    /// `namers0` reach, minus what runtime evidence holds. A target is
    /// eligible only with no scope; evidence comes from components that are
    /// not non-runtime and lie outside the reached set.
    pub(crate) fn closure(&self, components: &[ResolvedComponent], namers0: &BTreeSet<usize>) -> Closure {
        let eligible = |t: usize| self.nodes[t].target && components.get(t).is_some_and(|c| c.lifecycle_scope.is_none());
        let mut blocked: BTreeSet<usize> = BTreeSet::new();
        let mut held: BTreeMap<usize, (usize, Evidence)> = BTreeMap::new();
        loop {
            // S: what the namers reach, never entering a blocked target.
            let mut hits: BTreeMap<usize, BTreeMap<usize, (usize, Arm)>> = BTreeMap::new();
            let mut s: BTreeSet<usize> = BTreeSet::new();
            let mut frontier: Vec<usize> = namers0.iter().copied().collect();
            loop {
                for &n in &frontier {
                    for (t, pi, arm) in self.reaches(n) {
                        if namers0.contains(&t) || s.contains(&t) || blocked.contains(&t) || !eligible(t) {
                            continue;
                        }
                        hits.entry(t).or_default().entry(pi).or_insert((n, arm));
                    }
                }
                let full = |t: usize| hits.get(&t).is_some_and(|h| h.len() == self.nodes[t].paths.len());
                let new: Vec<usize> = hits
                    .keys()
                    .copied()
                    .filter(|&t| !s.contains(&t) && full(t))
                    .filter(|&t| self.copies(t).iter().all(|&u| u == t || full(u) || non_runtime(components, u)))
                    .collect();
                if new.is_empty() {
                    break;
                }
                s.extend(new.iter().copied());
                frontier = new;
            }
            let new_held = self.evidence(components, &s, namers0);
            if new_held.is_empty() {
                let scoped_out = s
                    .into_iter()
                    .map(|t| {
                        let h = hits.remove(&t).unwrap_or_default();
                        let per_path = h.into_iter().map(|(pi, (n, arm))| (self.nodes[t].paths[pi].clone(), n, arm)).collect();
                        (t, per_path)
                    })
                    .collect();
                return Closure { scoped: scoped_out, held };
            }
            for (t, e) in new_held {
                blocked.insert(t);
                held.entry(t).or_insert(e);
            }
        }
    }

    /// FR-006 with FR-004 (`contracts/example-directories.md`): of
    /// `candidates`, those no runtime evidence from outside them holds, and
    /// whose copies are all candidates or non-runtime. A held candidate stays
    /// runtime, so it is evidence against the rest.
    pub(crate) fn hold_fixpoint(
        &self,
        components: &[ResolvedComponent],
        candidates: &BTreeSet<usize>,
    ) -> (BTreeSet<usize>, BTreeMap<usize, (usize, Evidence)>) {
        let mut s = candidates.clone();
        let mut held: BTreeMap<usize, (usize, Evidence)> = BTreeMap::new();
        loop {
            let before = s.len();
            let snapshot = s.clone();
            s.retain(|&t| self.copies(t).iter().all(|&u| u == t || snapshot.contains(&u) || non_runtime(components, u)));
            let h = self.evidence(components, &s, &BTreeSet::new());
            if h.is_empty() && s.len() == before {
                return (s, held);
            }
            for (t, e) in h {
                s.remove(&t);
                held.entry(t).or_insert(e);
            }
        }
    }

    /// Runtime evidence against `s`: a component outside `s` and `namers0`,
    /// not non-runtime, that names a member of `s` or depends on it.
    fn evidence(
        &self,
        components: &[ResolvedComponent],
        s: &BTreeSet<usize>,
        namers0: &BTreeSet<usize>,
    ) -> BTreeMap<usize, (usize, Evidence)> {
        let outside = |r: usize| !s.contains(&r) && !namers0.contains(&r) && !non_runtime(components, r);
        let mut out: BTreeMap<usize, (usize, Evidence)> = BTreeMap::new();
        for r in (0..self.nodes.len()).filter(|&r| !self.nodes[r].names.is_empty() && outside(r)) {
            for (t, _, _) in self.reaches(r) {
                if s.contains(&t) {
                    out.entry(t).or_insert((r, Evidence::Name));
                }
            }
        }
        for &t in s {
            if let Some(&d) = self.dependents[t].iter().find(|&&d| outside(d)) {
                out.entry(t).or_insert((d, Evidence::Dependent));
            }
        }
        out
    }

    fn copies(&self, t: usize) -> &[usize] {
        self.by_purl.get(&self.nodes[t].purl).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn non_runtime(components: &[ResolvedComponent], i: usize) -> bool {
    components.get(i).and_then(|c| c.lifecycle_scope).is_some_and(|s| s.is_non_runtime())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::generate::openvex::tests::mk_component;
    use waybill_common::resolution::{BinaryRole, EnrichmentProvenance, LifecycleScope};

    const ROOT: &str = "/scan-root";

    fn roots() -> Vec<PathBuf> {
        vec![PathBuf::from(ROOT)]
    }

    /// A binary at `rels`, naming `names`, with compiled-source `dirs`.
    fn bin(purl: &str, rels: &[&str], names: &[&str], dirs: &[&str]) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.binary_class = Some(waybill_common::types::vocab::BinaryClass::Elf);
        c.binary_role = Some(BinaryRole::Application);
        c.evidence.source_file_paths = rels.iter().map(|r| format!("{ROOT}/{r}")).collect();
        if !names.is_empty() {
            c.extra_annotations.insert(
                NAMES_FILES_KEY.into(),
                serde_json::Value::Object(names.iter().map(|n| (n.to_string(), serde_json::json!("W"))).collect()),
            );
            c.extra_annotations.insert(COMPILED_SOURCE_DIRS_KEY.into(), serde_json::json!(dirs));
        }
        c
    }

    fn test_bin(purl: &str, rel: &str, names: &[&str], dirs: &[&str]) -> ResolvedComponent {
        let mut c = bin(purl, &[rel], names, dirs);
        c.lifecycle_scope = Some(LifecycleScope::Test);
        c
    }

    fn edge(from: &str, to: &str, t: RelationshipType) -> Relationship {
        Relationship {
            from: from.into(),
            to: to.into(),
            relationship_type: t,
            provenance: EnrichmentProvenance { source: "test".into(), data_type: "linkage".into() },
        }
    }

    /// The closure from every Test component: scoped PURLs, held PURLs.
    fn run_with(cs: &[ResolvedComponent], rels: &[Relationship], inputs: &Inputs) -> (Vec<String>, Vec<(String, String, Evidence)>) {
        let idx = Index::new(cs, rels, inputs, &roots());
        let namers: BTreeSet<usize> = (0..cs.len()).filter(|&i| cs[i].lifecycle_scope == Some(LifecycleScope::Test)).collect();
        let c = idx.closure(cs, &namers);
        let scoped = c.scoped.keys().map(|&i| cs[i].purl.as_str().to_string()).collect();
        let held = c.held.iter().map(|(&t, &(by, e))| (cs[t].purl.as_str().to_string(), cs[by].purl.as_str().to_string(), e)).collect();
        (scoped, held)
    }

    fn run(cs: &[ResolvedComponent], rels: &[Relationship]) -> (Vec<String>, Vec<(String, String, Evidence)>) {
        run_with(cs, rels, &Inputs::default())
    }

    fn p(n: &str) -> String {
        format!("pkg:generic/{n}")
    }

    #[test]
    fn a_name_reaches_a_file_in_the_same_directory() {
        let cs = vec![test_bin(&p("t"), "share/x/tests_x/t", &["h"], &[]), bin(&p("h"), &["share/x/tests_x/h"], &[], &[])];
        let idx = Index::new(&cs, &[], &Inputs::default(), &roots());
        assert_eq!(idx.reaches(0), vec![(1, 0, Arm::SameDirectory)]);
        assert_eq!(run(&cs, &[]).0, vec![p("h")]);
    }

    #[test]
    fn the_same_directory_does_not_count_in_a_layout_directory() {
        let cs = vec![test_bin(&p("t"), "opt/x/bin/t", &["tool"], &[]), bin(&p("tool"), &["opt/x/bin/tool"], &[], &[])];
        assert!(run(&cs, &[]).0.is_empty());
    }

    #[test]
    fn a_source_segment_reaches_another_directory() {
        let cs = vec![
            test_bin(&p("k64"), "bin/k64", &["k.hsaco"], &["b", "kit", "suites"]),
            bin(&p("k1"), &["share/kit/gfxa/k.hsaco"], &[], &[]),
            bin(&p("k2"), &["share/other/k.hsaco"], &[], &[]),
        ];
        let idx = Index::new(&cs, &[], &Inputs::default(), &roots());
        assert_eq!(idx.reaches(0), vec![(1, 0, Arm::SourceSegment("kit".into()))]);
        assert_eq!(run(&cs, &[]).0, vec![p("k1")]);
    }

    #[test]
    fn layout_and_build_tree_segments_never_qualify() {
        for seg in ["lib", "src", "test", "share", "bin"] {
            let cs = vec![
                test_bin(&p("t"), "bin/t", &["x"], &[seg]),
                bin(&p("x"), &[&format!("opt/{seg}/x")], &[], &[]),
            ];
            assert!(run(&cs, &[]).0.is_empty(), "{seg}");
        }
    }

    #[test]
    fn the_programs_own_name_is_not_a_segment() {
        let cs = vec![test_bin(&p("solo"), "bin/solo", &["s.hsaco"], &["other"]), bin(&p("s"), &["share/solo/s.hsaco"], &[], &[])];
        assert!(run(&cs, &[]).0.is_empty());
    }

    #[test]
    fn a_component_is_scoped_only_when_every_path_is_reached() {
        let cs = vec![test_bin(&p("t"), "share/d/t", &["a"], &[]), bin(&p("a"), &["share/d/a", "share/e/a"], &[], &[])];
        assert!(run(&cs, &[]).0.is_empty());
    }

    #[test]
    fn copies_sharing_a_purl_are_scoped_together_or_not_at_all() {
        let mut lone = bin(&p("x"), &["share/e/x"], &[], &[]);
        lone.parent_purl = Some("pkg:generic/container".into());
        let cs = vec![test_bin(&p("t"), "share/d/t", &["x"], &[]), bin(&p("x"), &["share/d/x"], &[], &[]), lone];
        assert!(run(&cs, &[]).0.is_empty());
        let mut both = bin(&p("x"), &["share/f/x"], &[], &[]);
        both.parent_purl = Some("pkg:generic/container".into());
        let cs = vec![
            test_bin(&p("t"), "share/d/t", &["x"], &[]),
            bin(&p("x"), &["share/d/x"], &[], &[]),
            test_bin(&p("t2"), "share/f/t2", &["x"], &[]),
            both,
        ];
        assert_eq!(run(&cs, &[]).0, vec![p("x"), p("x")]);
    }

    #[test]
    fn a_runtime_name_holds_a_file() {
        let cs = vec![
            test_bin(&p("t"), "share/d/t", &["a"], &[]),
            bin(&p("a"), &["share/d/a"], &[], &[]),
            bin(&p("user"), &["share/d/user"], &["a"], &[]),
        ];
        assert_eq!(run(&cs, &[]), (vec![], vec![(p("a"), p("user"), Evidence::Name)]));
    }

    #[test]
    fn a_runtime_dependent_holds_a_file_and_a_dev_dependent_does_not() {
        let cs = vec![
            test_bin(&p("t"), "share/d/t", &["b.so"], &[]),
            bin(&p("b.so"), &["share/d/b.so"], &[], &[]),
            bin(&p("linker"), &["opt/bin/linker"], &[], &[]),
        ];
        let runtime = [edge(&p("linker"), &p("b.so"), RelationshipType::DependsOn)];
        assert_eq!(run(&cs, &runtime), (vec![], vec![(p("b.so"), p("linker"), Evidence::Dependent)]));
        let dev = [edge(&p("linker"), &p("b.so"), RelationshipType::DevDependsOn)];
        assert_eq!(run(&cs, &dev).0, vec![p("b.so")]);
    }

    #[test]
    fn a_runtime_library_naming_its_own_copy_elsewhere_holds_nothing() {
        let cs = vec![
            test_bin(&p("t"), "share/r/tests_r/t", &["c.bin"], &[]),
            bin(&p("c1"), &["share/r/tests_r/c.bin"], &[], &[]),
            bin(&p("r2"), &["lib/r2/libr2.so"], &["c.bin"], &["b", "r2", "src"]),
            bin(&p("c2"), &["lib/r2/hsaco/c.bin"], &[], &[]),
        ];
        assert_eq!(run(&cs, &[]), (vec![p("c1")], vec![]));
    }

    #[test]
    fn a_helper_chain_and_a_cycle_are_scoped() {
        let cs = vec![
            test_bin(&p("t"), "share/d/t", &["a"], &[]),
            bin(&p("a"), &["share/d/a"], &["b"], &[]),
            bin(&p("b"), &["share/d/b"], &["a", "c"], &[]),
            bin(&p("c"), &["share/d/c"], &[], &[]),
        ];
        assert_eq!(run(&cs, &[]).0, vec![p("a"), p("b"), p("c")]);
    }

    #[test]
    fn a_cycle_with_a_runtime_member_stays_runtime() {
        let cs = vec![
            test_bin(&p("t"), "share/d/t", &["e"], &[]),
            bin(&p("e"), &["share/d/e"], &["f"], &[]),
            bin(&p("f"), &["share/d/f"], &["e"], &[]),
            bin(&p("f-user"), &["share/d/f-user"], &["f"], &[]),
        ];
        assert_eq!(
            run(&cs, &[]),
            (vec![], vec![(p("e"), p("f"), Evidence::Name), (p("f"), p("f-user"), Evidence::Name)])
        );
    }

    #[test]
    fn records_os_owned_and_truncated_components_are_never_targets() {
        let mut record = bin(&p("rec"), &["share/d/rec"], &[], &[]);
        record.binary_class = None;
        record.binary_role = None;
        waybill_common::types::vocab::set_source_mechanism(&mut record.extra_annotations, waybill_common::types::vocab::SourceMechanism::PkgConfig);
        let mut truncated = bin(&p("tr"), &["share/d/tr"], &[], &[]);
        truncated.extra_annotations.insert(crate::scan_fs::file_tier::FILE_PATHS_TRUNCATED_KEY.into(), serde_json::json!(true));
        let owned = bin(&p("os"), &["share/d/os"], &[], &[]);
        let cs = vec![test_bin(&p("t"), "share/d/t", &["rec", "tr", "os"], &[]), record, truncated, owned];
        let inputs = Inputs {
            os_claimed_paths: [PathBuf::from(format!("{ROOT}/share/d/os"))].into_iter().collect(),
            ..Inputs::default()
        };
        assert!(run_with(&cs, &[], &inputs).0.is_empty());
    }

    #[test]
    fn a_held_candidate_is_evidence_against_the_rest() {
        // FR-006's hold: `app` links s1, s1 names s2, so both stay runtime;
        // s3 has no evidence against it.
        let cs = vec![
            bin(&p("s1"), &["share/x/examples/s1"], &["s2"], &[]),
            bin(&p("s2"), &["share/x/examples/s2"], &[], &[]),
            bin(&p("s3"), &["share/x/examples/s3"], &[], &[]),
            bin(&p("app"), &["bin/app"], &[], &[]),
        ];
        let rels = [edge(&p("app"), &p("s1"), RelationshipType::DependsOn)];
        let idx = Index::new(&cs, &rels, &Inputs::default(), &roots());
        let (chosen, held) = idx.hold_fixpoint(&cs, &[0, 1, 2].into_iter().collect());
        assert_eq!(chosen, [2].into_iter().collect());
        assert_eq!(held.into_iter().collect::<Vec<_>>(), vec![(0, (3, Evidence::Dependent)), (1, (0, Evidence::Name))]);
    }

    #[test]
    fn the_first_namer_in_component_order_is_recorded() {
        let cs = vec![
            test_bin(&p("t1"), "share/d/t1", &["a"], &[]),
            test_bin(&p("t2"), "share/d/t2", &["a"], &[]),
            bin(&p("a"), &["share/d/a"], &[], &[]),
        ];
        let idx = Index::new(&cs, &[], &Inputs::default(), &roots());
        let namers: BTreeSet<usize> = [0, 1].into_iter().collect();
        let c = idx.closure(&cs, &namers);
        assert_eq!(c.scoped[&2], vec![(PathBuf::from("share/d/a"), 0, Arm::SameDirectory)]);
    }

    /// Spec 1960 (clarification 2): `provides` is not a dependency, so it
    /// holds nothing out of test scope.
    #[test]
    fn s1960_provides_is_not_a_runtime_dependency() {
        use waybill_common::resolution::RelationshipType;
        assert!(!runtime_dependency(&RelationshipType::Provides));
        assert!(runtime_dependency(&RelationshipType::DependsOn), "control");
    }
}
