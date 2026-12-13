//! Test scope for an installed tree's test payload (spec 1533, #1564).
//!
//! A post-pass over the finished component list. It runs in `scan_cmd`
//! after file-tier emission and before `--exclude-scope`, which is after
//! scope propagation, so a scope it sets can never seed propagation (FR-007,
//! research R2). A component is scoped only by a rule matching every one of
//! its own paths (research R6).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use waybill_common::resolution::{LifecycleScope, Relationship, ResolvedComponent};

mod naming;

/// C226: the document-scope coverage record.
pub(crate) const ANN_TEST_SCOPE_COVERAGE: &str = "waybill:test-scope-coverage";

/// What made a file test payload. Ordered strongest first, so the minimum
/// of several is the strongest and the maximum the weakest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TestRule {
    ExportedTargetsTestPackage,
    CtestDeclaration,
    /// Spec 1686: named by an `include()`d discovery script of the one
    /// recognised shape. After `CtestDeclaration`, so a file an `add_test`
    /// also names keeps the direct declaration.
    CtestDiscoveryScript,
    TestDirectory,
    /// Spec 1706 (#1896): a program carrying a test framework's runner,
    /// framework string or own `main` (`binary::test_runner`). Weakest: a
    /// declaration or a directory keeps its own derivation.
    TestRunner,
    /// Spec 1706: the same, for a benchmark framework only.
    BenchmarkRunner,
    /// Spec 1715 (#1913): a file a test-scoped program names in its own
    /// read-only data (`naming`). After the per-component rules.
    NamedByTest,
    /// Spec 1715 (#1896): a file component under an example, sample,
    /// benchmark or documentation directory of an installed tree.
    /// Development, not Test.
    InstalledExampleDirectory,
    /// Spec 1715: a file an [`Self::InstalledExampleDirectory`] program
    /// names. Development.
    NamedByExample,
    /// Spec 1716 (#1893, #1896): a test framework's library shipped beside a
    /// test-scoped program, owned by nothing and reached by no runtime
    /// evidence.
    TestFrameworkLibrary,
}

impl TestRule {
    pub(crate) const ALL: [TestRule; 4] = [
        TestRule::CtestDeclaration,
        TestRule::CtestDiscoveryScript,
        TestRule::ExportedTargetsTestPackage,
        TestRule::TestDirectory,
    ];

    /// Spec 1706: listed in C226 only when some file carried runner
    /// evidence, so a tree without it keeps its C226 (FR-011).
    pub(crate) const RUNNER: [TestRule; 2] = [TestRule::BenchmarkRunner, TestRule::TestRunner];

    /// Spec 1715: listed in C226 only when they scoped something, so a tree
    /// where none applies keeps its C226 (FR-010).
    pub(crate) const NAMING: [TestRule; 4] = [
        TestRule::InstalledExampleDirectory,
        TestRule::NamedByExample,
        TestRule::NamedByTest,
        TestRule::TestFrameworkLibrary,
    ];

    /// The scope the rule gives.
    pub(crate) fn scope(self) -> LifecycleScope {
        match self {
            Self::InstalledExampleDirectory | Self::NamedByExample => LifecycleScope::Development,
            Self::ExportedTargetsTestPackage
            | Self::CtestDeclaration
            | Self::CtestDiscoveryScript
            | Self::TestDirectory
            | Self::TestRunner
            | Self::BenchmarkRunner
            | Self::NamedByTest
            | Self::TestFrameworkLibrary => LifecycleScope::Test,
        }
    }

    /// C62 `waybill:lifecycle-scope-derivation` value.
    pub(crate) fn c62(self) -> &'static str {
        match self {
            Self::ExportedTargetsTestPackage => "exported-targets-test-package",
            Self::CtestDeclaration => "ctest-declaration",
            Self::CtestDiscoveryScript => "ctest-discovery-script",
            Self::TestDirectory => "test-directory",
            Self::TestRunner => "test-runner",
            Self::BenchmarkRunner => "benchmark-runner",
            Self::NamedByTest => "named-by-test",
            Self::InstalledExampleDirectory => "installed-example-directory",
            Self::NamedByExample => "named-by-example",
            Self::TestFrameworkLibrary => "test-framework-library",
        }
    }
}

/// FR-005: directory names matched exactly.
pub(crate) const TEST_DIRECTORIES: [&str; 5] = ["test", "tests", "unittests", "test_plugins", ".upstream-tests"];

/// FR-015: whether path rules run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstalledTree {
    Image,
    Recognised,
    NotRecognised,
}

impl InstalledTree {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Recognised => "recognised",
            Self::NotRecognised => "not-recognised",
        }
    }

    fn path_rules(self) -> bool {
        !matches!(self, Self::NotRecognised)
    }
}

/// Declared locations by outcome, and declaring files by kind.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct DeclarationCoverage {
    pub(crate) ctest: usize,
    pub(crate) exported_targets: usize,
    pub(crate) owned_by_os_package: usize,
    pub(crate) resolved: usize,
    pub(crate) not_shipped: usize,
    pub(crate) unresolved: usize,
    pub(crate) outside_root: usize,
}

/// What the declarations name (data-model "Declared locations").
#[derive(Debug, Default, Clone)]
pub(crate) struct TestDeclarations {
    /// Root-relative path → the strongest declaring rule.
    pub(crate) paths: BTreeMap<PathBuf, TestRule>,
    /// Installed-library components of declared test packages.
    pub(crate) package_purls: BTreeSet<String>,
    pub(crate) coverage: DeclarationCoverage,
}

impl TestDeclarations {
    /// Record `rule` for `rel`, keeping the strongest.
    pub(crate) fn declare(&mut self, rel: PathBuf, rule: TestRule) {
        self.paths.entry(rel).and_modify(|r| *r = (*r).min(rule)).or_insert(rule);
    }

    fn read_any(&self) -> bool {
        self.coverage.ctest + self.coverage.exported_targets + self.coverage.owned_by_os_package > 0
    }
}

/// Everything the pass needs from `scan_path`.
#[derive(Debug, Clone)]
pub(crate) struct Inputs {
    pub(crate) installed_tree: InstalledTree,
    pub(crate) declarations: TestDeclarations,
    /// The OS package databases' claims (FR-013).
    pub(crate) os_claimed_paths: HashSet<PathBuf>,
    #[cfg(unix)]
    pub(crate) os_claimed_inodes: HashSet<(u64, u64)>,
    /// `--include-test-binaries` (FR-012).
    pub(crate) include_test_binaries: bool,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            installed_tree: InstalledTree::NotRecognised,
            declarations: TestDeclarations::default(),
            os_claimed_paths: HashSet::new(),
            #[cfg(unix)]
            os_claimed_inodes: HashSet::new(),
            include_test_binaries: false,
        }
    }
}

/// C226 (contracts/wire.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestScopeCoverage {
    pub(crate) installed_tree: InstalledTree,
    pub(crate) declarations: DeclarationCoverage,
    pub(crate) scoped: BTreeMap<TestRule, usize>,
    /// Spec 1706 FR-008: per framework, files carrying its runner evidence
    /// by outcome. Empty when no file carried any.
    pub(crate) runner: BTreeMap<&'static str, RunnerCounts>,
    /// Spec 1715 FR-007: root-relative paths of files left runtime in a
    /// directory that holds payload a naming rule scoped.
    pub(crate) not_named: BTreeSet<String>,
    /// Spec 1715 FR-004: (path, evidence) for each file a rule would have
    /// scoped but runtime evidence held.
    pub(crate) kept_runtime: BTreeSet<(String, String)>,
}

/// Spec 1706: one framework's files by outcome.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RunnerCounts {
    /// Programs this rule scoped.
    pub(crate) scoped: usize,
    /// Libraries: never scoped by this rule (FR-006).
    pub(crate) library: usize,
    /// Files another rule had already scoped.
    pub(crate) already_scoped: usize,
}

impl TestScopeCoverage {
    /// Sorted-key JSON, or `None` when nothing was read and nothing scoped
    /// (FR-011).
    pub(crate) fn wire(&self, declarations_read: bool) -> Option<String> {
        let runner_seen = !self.runner.is_empty();
        if !declarations_read && !runner_seen && self.scoped.values().all(|n| *n == 0) && self.kept_runtime.is_empty() {
            return None;
        }
        let d = &self.declarations;
        let rules: Vec<TestRule> = if runner_seen {
            TestRule::ALL.iter().chain(TestRule::RUNNER.iter()).copied().collect()
        } else {
            TestRule::ALL.to_vec()
        };
        let mut scoped: serde_json::Map<String, serde_json::Value> = rules
            .iter()
            .map(|r| (r.c62().to_string(), serde_json::json!(self.scoped.get(r).copied().unwrap_or(0))))
            .collect();
        // Spec 1715 (FR-010): a naming rule only when it scoped something.
        for r in TestRule::NAMING {
            if let Some(n) = self.scoped.get(&r).copied().filter(|n| *n > 0) {
                scoped.insert(r.c62().to_string(), serde_json::json!(n));
            }
        }
        let mut v = serde_json::json!({
            "declarations": {
                "ctest": d.ctest,
                "exported-targets": d.exported_targets,
                "owned-by-os-package": d.owned_by_os_package,
            },
            "installed-tree": self.installed_tree.as_str(),
            "locations": {
                "not-shipped": d.not_shipped,
                "outside-root": d.outside_root,
                "resolved": d.resolved,
                "unresolved": d.unresolved,
            },
            "scoped": scoped,
        });
        if runner_seen {
            v["runner-evidence"] = serde_json::Value::Object(
                self.runner
                    .iter()
                    .map(|(fw, c)| {
                        (
                            fw.to_string(),
                            serde_json::json!({"already-scoped": c.already_scoped, "library": c.library, "scoped": c.scoped}),
                        )
                    })
                    .collect(),
            );
        }
        if !self.not_named.is_empty() {
            v["not-named"] = serde_json::json!(self.not_named);
        }
        if !self.kept_runtime.is_empty() {
            v["kept-runtime"] = serde_json::Value::Array(
                self.kept_runtime.iter().map(|(path, by)| serde_json::json!({"by": by, "path": path})).collect(),
            );
        }
        // serde_json's map is a BTreeMap here (no `preserve_order`), so keys
        // serialise sorted.
        Some(v.to_string())
    }
}

/// Which components this feature may scope (FR-008).
enum Kind {
    /// A binary file component: its own file.
    BinaryFile,
    /// A file-tier component: every path its content was seen at.
    FileTier,
    /// A #1531 installed-library component.
    InstalledLibrary,
}

fn kind(c: &ResolvedComponent) -> Option<Kind> {
    if c.binary_class.is_some() && c.binary_role.is_some() {
        return Some(Kind::BinaryFile);
    }
    let ann = |k: &str| c.extra_annotations.get(k).and_then(|v| v.as_str());
    if ann(crate::scan_fs::file_tier::COMPONENT_TIER_KEY) == Some(crate::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE) {
        return Some(Kind::FileTier);
    }
    // Spec 1710 (research R5): a versionless package is an installed
    // library as a record is.
    if matches!(
        waybill_common::types::vocab::source_mechanism(&c.extra_annotations),
        Some(waybill_common::types::vocab::SourceMechanism::PkgConfig | waybill_common::types::vocab::SourceMechanism::CmakePackageVersion | waybill_common::types::vocab::SourceMechanism::CmakePackageConfig)
    ) {
        return Some(Kind::InstalledLibrary);
    }
    None
}

/// `path` relative to whichever of `roots` it lies under.
fn root_relative(path: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let p = Path::new(path);
    if p.is_relative() {
        return Some(p.to_path_buf());
    }
    roots.iter().find_map(|r| p.strip_prefix(r).ok().map(Path::to_path_buf))
}

fn under_directory(rel: &Path, names: &[&str]) -> bool {
    let Some(parent) = rel.parent() else { return false };
    parent.components().any(|c| c.as_os_str().to_str().is_some_and(|s| names.contains(&s)))
}

/// The rule `rel` matches, if any: a declaration first, then a directory.
fn rule_for(rel: &Path, inputs: &Inputs, binary: bool) -> Option<TestRule> {
    if let Some(r) = inputs.declarations.paths.get(rel) {
        return Some(*r);
    }
    if inputs.installed_tree.path_rules() && under_directory(rel, &TEST_DIRECTORIES) {
        return Some(TestRule::TestDirectory);
    }
    // FR-012: #1524's own set, only for the binaries it would have skipped.
    if binary && inputs.include_test_binaries && under_directory(rel, &crate::scan_fs::binary::TEST_INPUT_DIRS) {
        return Some(TestRule::TestDirectory);
    }
    None
}

/// FR-013. File-tier paths are root-relative, binary paths absolute; a
/// claim is checked against the absolute form under the canonical root.
fn os_owned(path: &str, inputs: &Inputs, roots: &[PathBuf]) -> bool {
    #[cfg(unix)]
    let none = inputs.os_claimed_paths.is_empty() && inputs.os_claimed_inodes.is_empty();
    #[cfg(not(unix))]
    let none = inputs.os_claimed_paths.is_empty();
    if none {
        return false;
    }
    let p = Path::new(path);
    let abs = match roots.first() {
        Some(root) if p.is_relative() => root.join(p),
        _ => p.to_path_buf(),
    };
    crate::scan_fs::binary::is_path_claimed(
        &abs,
        &inputs.os_claimed_paths,
        #[cfg(unix)]
        &inputs.os_claimed_inodes,
    )
}

/// The pass. `roots` are the scan root canonicalised and as given (#1084).
/// Returns C226's wire value, `None` when there is nothing to report.
///
/// The document subject is never one of the kinds this pass reads: the root
/// selector picks main modules, and `--root-name` synthesises its own root.
pub(crate) fn apply(
    components: &mut [ResolvedComponent],
    relationships: &[Relationship],
    inputs: &Inputs,
    roots: &[PathBuf],
) -> Option<String> {
    let mut scoped: BTreeMap<TestRule, usize> = BTreeMap::new();
    let mut runner: BTreeMap<&'static str, RunnerCounts> = BTreeMap::new();
    for c in components.iter_mut() {
        // Spec 1706: the frameworks whose runner this binary carries.
        let frameworks: Vec<&'static str> = c
            .extra_annotations
            .get(crate::scan_fs::binary::test_runner::EVIDENCE_KEY)
            .map(crate::scan_fs::binary::test_runner::Evidence::frameworks_in)
            .unwrap_or_default();
        let mut count = |f: fn(&mut RunnerCounts)| {
            for fw in &frameworks {
                f(runner.entry(fw).or_default());
            }
        };
        if c.lifecycle_scope.is_some() {
            count(|r| r.already_scoped += 1);
            continue;
        }
        let Some(kind) = kind(c) else { continue };
        let rule = match kind {
            Kind::InstalledLibrary => inputs
                .declarations
                .package_purls
                .contains(c.purl.as_str())
                .then_some(TestRule::ExportedTargetsTestPackage),
            Kind::BinaryFile | Kind::FileTier => {
                let truncated = c.extra_annotations.contains_key(crate::scan_fs::file_tier::FILE_PATHS_TRUNCATED_KEY);
                let paths = &c.evidence.source_file_paths;
                if truncated || paths.is_empty() {
                    None
                } else {
                    // Every path must match; the weakest witness is recorded.
                    // Ownership is checked last: it costs a stat per path.
                    paths
                        .iter()
                        .map(|p| {
                            root_relative(p, roots)
                                .and_then(|rel| rule_for(&rel, inputs, matches!(kind, Kind::BinaryFile)))
                        })
                        .collect::<Option<Vec<TestRule>>>()
                        .and_then(|rules| rules.into_iter().max())
                        .filter(|_| !paths.iter().any(|p| os_owned(p, inputs, roots)))
                }
            }
        };
        let rule = match rule {
            Some(r) => {
                count(|r| r.already_scoped += 1);
                Some(r)
            }
            // Spec 1706 (FR-004, FR-006, FR-013, FR-014): a program carrying
            // a runner, wherever it sits; never a library, never a file an
            // OS package owns.
            None if !frameworks.is_empty() && matches!(kind, Kind::BinaryFile) => {
                let owned = c.evidence.source_file_paths.iter().any(|p| os_owned(p, inputs, roots));
                if c.binary_role != Some(waybill_common::resolution::BinaryRole::Application) {
                    count(|r| r.library += 1);
                    None
                } else if owned {
                    None
                } else {
                    count(|r| r.scoped += 1);
                    match crate::scan_fs::binary::test_runner::kind_of(&frameworks) {
                        Some(crate::scan_fs::binary::test_runner::FrameworkKind::Benchmark) => Some(TestRule::BenchmarkRunner),
                        Some(crate::scan_fs::binary::test_runner::FrameworkKind::Test) => Some(TestRule::TestRunner),
                        None => None,
                    }
                }
            }
            None => None,
        };
        let Some(rule) = rule else { continue };
        c.lifecycle_scope = Some(LifecycleScope::Test);
        c.extra_annotations.insert(
            crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION.to_string(),
            serde_json::Value::String(rule.c62().to_string()),
        );
        *scoped.entry(rule).or_default() += 1;
    }
    // Spec 1715 (#1913): what the test programs name (contracts/naming-rule.md).
    let index = naming::Index::new(components, relationships, inputs, roots);
    let mut not_named = BTreeSet::new();
    let mut kept_runtime = BTreeSet::new();
    let mut payload_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let test_namers: BTreeSet<usize> = (0..components.len()).filter(|&i| components[i].lifecycle_scope == Some(LifecycleScope::Test)).collect();
    let step = naming_step(components, &index, &test_namers, TestRule::NamedByTest);
    record_step(&step, &mut scoped, &mut payload_dirs, &mut kept_runtime);
    // Spec 1716 (#1893, #1896): a test framework's own library shipped for
    // the tests beside it. After step 2, so its payload counts as a test.
    framework_library_step(components, &index, inputs, roots, &mut scoped, &mut kept_runtime);
    // Spec 1715 (#1896, FR-006): samples and examples in an installed tree,
    // then what they name. After step 2, so a test's name wins.
    let examples = if inputs.installed_tree.path_rules() {
        example_step(components, &index, &mut scoped, &mut kept_runtime)
    } else {
        BTreeSet::new()
    };
    let step = naming_step(components, &index, &examples, TestRule::NamedByExample);
    record_step(&step, &mut scoped, &mut payload_dirs, &mut kept_runtime);
    collect_not_named(components, &index, &payload_dirs, &kept_runtime, &mut not_named);

    let total: usize = scoped.values().sum();
    if total > 0 {
        tracing::info!(
            scoped = total,
            installed_tree = inputs.installed_tree.as_str(),
            "test scope: installed-tree test payload scoped (spec 1533)"
        );
    }
    TestScopeCoverage {
        installed_tree: inputs.installed_tree,
        declarations: inputs.declarations.coverage.clone(),
        scoped,
        runner,
        not_named,
        kept_runtime,
    }
    .wire(inputs.declarations.read_any())
}

/// One naming step's decisions, applied to `components`.
struct NamingStep {
    rule: TestRule,
    scoped: usize,
    dirs: BTreeSet<PathBuf>,
    kept: BTreeSet<(String, String)>,
}

/// Runs one closure from `namers`, scopes what it reaches with `rule`, and
/// logs each decision (contracts/naming-rule.md, Diagnostics).
fn naming_step(
    components: &mut [ResolvedComponent],
    index: &naming::Index,
    namers: &BTreeSet<usize>,
    rule: TestRule,
) -> NamingStep {
    let closure = if namers.is_empty() { naming::Closure::default() } else { index.closure(components, namers) };
    let show = |i: usize| -> String {
        index
            .first_path(i)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| components.get(i).map(|c| c.purl.as_str().to_string()).unwrap_or_default())
    };
    let mut dirs = BTreeSet::new();
    let mut kept = BTreeSet::new();
    for (&t, (by, evidence)) in &closure.held {
        let (path, by) = (show(t), show(*by));
        tracing::debug!(target: "waybill::test_scope::naming", event = "held", path = %path, by = %by, evidence = evidence.wire());
        kept.insert((path, by));
    }
    for per_path in closure.scoped.values() {
        for (path, namer, arm) in per_path {
            dirs.insert(path.parent().map(Path::to_path_buf).unwrap_or_default());
            tracing::debug!(
                target: "waybill::test_scope::naming",
                event = "scoped",
                path = %path.display(),
                by = %show(*namer),
                arm = %arm.wire(),
                rule = rule.c62(),
            );
        }
    }
    for &t in closure.scoped.keys() {
        if let Some(c) = components.get_mut(t) {
            c.lifecycle_scope = Some(rule.scope());
            c.extra_annotations.insert(
                crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION.to_string(),
                serde_json::Value::String(rule.c62().to_string()),
            );
        }
    }
    NamingStep { rule, scoped: closure.scoped.len(), dirs, kept }
}

/// Spec 1716 (`contracts/framework-library-rule.md`): a library carrying a
/// test framework's runner evidence becomes Test when it ships beside a
/// test-scoped program, nothing owns it, and no runtime evidence reaches it.
/// One DEBUG event per such library records each signal and the decision.
fn framework_library_step(
    components: &mut [ResolvedComponent],
    index: &naming::Index,
    inputs: &Inputs,
    roots: &[PathBuf],
    scoped: &mut BTreeMap<TestRule, usize>,
    kept_runtime: &mut BTreeSet<(String, String)>,
) {
    use crate::scan_fs::binary::test_runner::{Evidence, EVIDENCE_KEY};
    use waybill_common::resolution::BinaryRole;
    let dir_of = |p: &Path| p.parent().map(Path::to_path_buf).unwrap_or_default();
    // Directories holding a test-scoped program.
    let test_dirs: BTreeSet<PathBuf> = components
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.binary_class.is_some()
                && c.binary_role == Some(BinaryRole::Application)
                && c.lifecycle_scope == Some(LifecycleScope::Test)
        })
        .flat_map(|(i, _)| index.paths(i).iter().map(|p| dir_of(p)).collect::<Vec<_>>())
        .collect();
    // (component, frameworks, beside, decision before the evidence check).
    let mut seen: Vec<(usize, String, bool, &'static str)> = Vec::new();
    let mut candidates: BTreeSet<usize> = BTreeSet::new();
    for (i, c) in components.iter().enumerate() {
        let Some(ev) = c.extra_annotations.get(EVIDENCE_KEY) else { continue };
        if c.binary_role == Some(BinaryRole::Application) || c.lifecycle_scope.is_some() {
            continue;
        }
        let frameworks = Evidence::frameworks_in(ev).join(",");
        let paths = index.paths(i);
        let beside = !paths.is_empty() && paths.iter().all(|p| test_dirs.contains(&dir_of(p)));
        let decision = if c.evidence.source_file_paths.iter().any(|p| os_owned(p, inputs, roots)) {
            "os-owned"
        } else if !index.is_target(i) {
            "not-eligible"
        } else if c.parent_purl.is_some() {
            "owned"
        } else if !beside {
            "not-beside"
        } else {
            candidates.insert(i);
            "candidate"
        };
        seen.push((i, frameworks, beside, decision));
    }
    let (chosen, held) = if candidates.is_empty() {
        (BTreeSet::new(), BTreeMap::new())
    } else {
        index.hold_fixpoint(components, &candidates)
    };
    let show = |i: usize| -> String {
        index
            .first_path(i)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| components.get(i).map(|c| c.purl.as_str().to_string()).unwrap_or_default())
    };
    for (i, frameworks, beside, decision) in &seen {
        let held_by = held.get(i).map(|(by, _)| show(*by));
        let decision = match (*decision, chosen.contains(i), &held_by) {
            ("candidate", true, _) => "scoped",
            ("candidate", false, Some(_)) => "held",
            ("candidate", false, None) => "copy-not-candidate",
            (d, _, _) => d,
        };
        let owner = components.get(*i).and_then(|c| c.parent_purl.clone()).unwrap_or_else(|| "none".to_string());
        tracing::debug!(
            target: "waybill::test_scope::framework_library",
            path = %show(*i),
            framework = %frameworks,
            beside_test = *beside,
            owner = %owner,
            held_by = %held_by.as_deref().unwrap_or("-"),
            decision = decision,
        );
    }
    for (&t, (by, evidence)) in &held {
        let (path, by) = (show(t), show(*by));
        tracing::debug!(target: "waybill::test_scope::naming", event = "held", path = %path, by = %by, evidence = evidence.wire());
        kept_runtime.insert((path, by));
    }
    let rule = TestRule::TestFrameworkLibrary;
    for &t in &chosen {
        if let Some(c) = components.get_mut(t) {
            c.lifecycle_scope = Some(rule.scope());
            c.extra_annotations.insert(
                crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION.to_string(),
                serde_json::Value::String(rule.c62().to_string()),
            );
        }
    }
    if !chosen.is_empty() {
        *scoped.entry(rule).or_default() += chosen.len();
        tracing::info!(scoped = chosen.len(), held = held.len(), "test scope: test framework libraries scoped (spec 1716)");
    }
}

/// The example-directory segment of a root-relative path, if any (FR-006):
/// spec 1618's names compared case-insensitively, or a name ending
/// `-samples` or `-examples`.
fn example_segment(rel: &Path) -> Option<String> {
    let parent = rel.parent()?;
    parent.components().find_map(|c| {
        let s = c.as_os_str().to_str()?;
        let low = s.to_ascii_lowercase();
        (crate::scan_fs::package_db::cmake::projects::EXAMPLE_DIRS.contains(&low.as_str())
            || low.ends_with("-samples")
            || low.ends_with("-examples"))
        .then(|| s.to_string())
    })
}

/// Step 3 (`contracts/example-directories.md`): file components every path
/// of which lies under an example directory become Development, unless
/// runtime evidence from outside them holds them. Returns those scoped.
fn example_step(
    components: &mut [ResolvedComponent],
    index: &naming::Index,
    scoped: &mut BTreeMap<TestRule, usize>,
    kept_runtime: &mut BTreeSet<(String, String)>,
) -> BTreeSet<usize> {
    let candidates: BTreeSet<usize> = (0..components.len())
        .filter(|&i| {
            index.is_target(i)
                && components[i].lifecycle_scope.is_none()
                && index.paths(i).iter().all(|p| example_segment(p).is_some())
        })
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    let (chosen, held) = index.hold_fixpoint(components, &candidates);
    let show = |i: usize| -> String {
        index
            .first_path(i)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| components.get(i).map(|c| c.purl.as_str().to_string()).unwrap_or_default())
    };
    for (&t, (by, evidence)) in &held {
        let (path, by) = (show(t), show(*by));
        tracing::debug!(target: "waybill::test_scope::naming", event = "held", path = %path, by = %by, evidence = evidence.wire());
        kept_runtime.insert((path, by));
    }
    let rule = TestRule::InstalledExampleDirectory;
    for &t in &chosen {
        for p in index.paths(t) {
            tracing::debug!(
                target: "waybill::test_scope::naming",
                event = "scoped",
                path = %p.display(),
                arm = %format!("example-directory:{}", example_segment(p).unwrap_or_default()),
                rule = rule.c62(),
            );
        }
    }
    for &t in &chosen {
        if let Some(c) = components.get_mut(t) {
            c.lifecycle_scope = Some(rule.scope());
            c.extra_annotations.insert(
                crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION.to_string(),
                serde_json::Value::String(rule.c62().to_string()),
            );
        }
    }
    if !chosen.is_empty() {
        *scoped.entry(rule).or_default() += chosen.len();
    }
    chosen
}

fn record_step(
    step: &NamingStep,
    scoped: &mut BTreeMap<TestRule, usize>,
    payload_dirs: &mut BTreeSet<PathBuf>,
    kept_runtime: &mut BTreeSet<(String, String)>,
) {
    if step.scoped > 0 {
        *scoped.entry(step.rule).or_default() += step.scoped;
    }
    payload_dirs.extend(step.dirs.iter().cloned());
    kept_runtime.extend(step.kept.iter().cloned());
}

/// FR-007: runtime file components every one of whose paths lies in a
/// directory holding payload a naming rule scoped, other than held ones.
fn collect_not_named(
    components: &[ResolvedComponent],
    index: &naming::Index,
    payload_dirs: &BTreeSet<PathBuf>,
    kept_runtime: &BTreeSet<(String, String)>,
    not_named: &mut BTreeSet<String>,
) {
    if payload_dirs.is_empty() {
        return;
    }
    let held: BTreeSet<&str> = kept_runtime.iter().map(|(p, _)| p.as_str()).collect();
    for (i, c) in components.iter().enumerate() {
        if c.lifecycle_scope.is_some_and(|s| s.is_non_runtime()) || !index.is_target(i) {
            continue;
        }
        let paths = index.paths(i);
        if paths.iter().all(|p| payload_dirs.contains(&p.parent().map(Path::to_path_buf).unwrap_or_default())) {
            if let Some(first) = paths.first().map(|p| p.to_string_lossy().into_owned()) {
                if !held.contains(first.as_str()) {
                    tracing::debug!(target: "waybill::test_scope::naming", event = "not-named", path = %first);
                    not_named.insert(first);
                }
            }
        }
    }
}

/// Whether `c` was scoped by this feature (SPDX 3 purpose, R8).
pub(crate) fn scoped_by_this_feature(c: &ResolvedComponent) -> bool {
    c.lifecycle_scope == Some(LifecycleScope::Test)
        && c
            .extra_annotations
            .get(crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION)
            .and_then(|v| v.as_str())
            .is_some_and(|v| {
                TestRule::ALL.iter().any(|r| r.c62() == v)
                    || v == TestRule::NamedByTest.c62()
                    || v == TestRule::TestFrameworkLibrary.c62()
            })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::generate::openvex::tests::mk_component;
    use waybill_common::resolution::BinaryRole;

    const ROOT: &str = "/scan-root";

    fn roots() -> Vec<PathBuf> {
        vec![PathBuf::from(ROOT)]
    }

    fn binary(purl: &str, rel: &str) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.binary_class = Some(waybill_common::types::vocab::BinaryClass::Elf);
        c.binary_role = Some(BinaryRole::Application);
        c.evidence.source_file_paths = vec![format!("{ROOT}/{rel}")];
        c
    }

    fn file_tier(purl: &str, rels: &[&str]) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.extra_annotations.insert(
            crate::scan_fs::file_tier::COMPONENT_TIER_KEY.into(),
            serde_json::json!(crate::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE),
        );
        c.evidence.source_file_paths = rels.iter().map(|r| format!("{ROOT}/{r}")).collect();
        c
    }

    fn installed(tree: InstalledTree) -> Inputs {
        Inputs { installed_tree: tree, ..Inputs::default() }
    }

    /// Spec 1715 FR-010: with no naming rule applied, C226 is the string it
    /// was before the spec, byte for byte; a naming rule's count appears
    /// only when non-zero, and `kept-runtime` alone makes C226 present.
    #[test]
    fn s1715_c226_is_unchanged_without_a_naming_rule() {
        let base = |scoped: BTreeMap<TestRule, usize>| TestScopeCoverage {
            installed_tree: InstalledTree::Recognised,
            declarations: DeclarationCoverage { ctest: 1, ..DeclarationCoverage::default() },
            scoped,
            runner: BTreeMap::new(),
            not_named: BTreeSet::new(),
            kept_runtime: BTreeSet::new(),
        };
        let before = r#"{"declarations":{"ctest":1,"exported-targets":0,"owned-by-os-package":0},"installed-tree":"recognised","locations":{"not-shipped":0,"outside-root":0,"resolved":0,"unresolved":0},"scoped":{"ctest-declaration":2,"ctest-discovery-script":0,"exported-targets-test-package":0,"test-directory":0}}"#;
        let scoped: BTreeMap<TestRule, usize> = [(TestRule::CtestDeclaration, 2)].into_iter().collect();
        assert_eq!(base(scoped.clone()).wire(true).as_deref(), Some(before));
        let mut zero = scoped;
        zero.insert(TestRule::NamedByTest, 0);
        assert_eq!(base(zero).wire(true).as_deref(), Some(before));
        let mut held = base(BTreeMap::new());
        held.declarations = DeclarationCoverage::default();
        assert_eq!(held.wire(false), None);
        held.kept_runtime.insert(("share/d/a".into(), "share/d/user".into()));
        let v: serde_json::Value = serde_json::from_str(&held.wire(false).unwrap()).unwrap();
        assert_eq!(v["kept-runtime"], serde_json::json!([{"by": "share/d/user", "path": "share/d/a"}]));
        assert!(v.get("not-named").is_none());
    }

    /// Spec 1715 FR-006: the directory names, case-insensitive, and the
    /// `-samples`/`-examples` suffixes; never a near miss.
    #[test]
    fn s1715_example_segments() {
        for (rel, want) in [
            ("share/x/Examples/a", Some("Examples")),
            ("libexec/x-samples/a", Some("x-samples")),
            ("share/x/docs/y/a", Some("docs")),
            ("share/x/benchmarks/a", Some("benchmarks")),
            ("share/x/exam/a", None),
            ("share/x/my-samples-dir/a", None),
            ("examples", None),
        ] {
            assert_eq!(example_segment(Path::new(rel)).as_deref(), want, "{rel}");
        }
    }

    fn named(mut c: ResolvedComponent, names: &[&str]) -> ResolvedComponent {
        c.extra_annotations.insert(
            crate::scan_fs::binary::file_names::NAMES_FILES_KEY.into(),
            serde_json::Value::Object(names.iter().map(|n| (n.to_string(), serde_json::json!("W"))).collect()),
        );
        c.extra_annotations.insert(crate::scan_fs::binary::file_names::COMPILED_SOURCE_DIRS_KEY.into(), serde_json::json!([]));
        c
    }

    /// Spec 1715 FR-006: samples in an installed tree are Development; a
    /// record, an unrecognised tree, a test's name and runtime evidence each
    /// keep the rule off.
    #[test]
    fn s1715_examples_are_development_unless_a_rule_or_evidence_says_otherwise() {
        let mut record = mk_component("pkg:generic/waybill-fixture-rec@1.0");
        waybill_common::types::vocab::set_source_mechanism(&mut record.extra_annotations, waybill_common::types::vocab::SourceMechanism::PkgConfig);
        record.evidence.source_file_paths = vec![format!("{ROOT}/share/x/samples/CMakeLists.txt")];
        let mut tester = named(binary("pkg:generic/t", "libexec/x-samples/t"), &["s-named"]);
        tester.lifecycle_scope = Some(LifecycleScope::Test);
        let mut cs = vec![
            binary("pkg:generic/s1", "libexec/x-samples/s1"),
            binary("pkg:generic/s-named", "libexec/x-samples/s-named"),
            binary("pkg:generic/s-held", "libexec/x-samples/s-held"),
            binary("pkg:generic/app", "bin/app"),
            record,
            tester,
        ];
        let rels = [Relationship {
            from: "pkg:generic/app".into(),
            to: "pkg:generic/s-held".into(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance { source: "t".into(), data_type: "linkage".into() },
        }];
        let wire = apply(&mut cs, &rels, &installed(InstalledTree::Recognised), &roots()).unwrap();
        assert_eq!((cs[0].lifecycle_scope, c62(&cs[0])), (Some(LifecycleScope::Development), Some("installed-example-directory")));
        assert_eq!((cs[1].lifecycle_scope, c62(&cs[1])), (Some(LifecycleScope::Test), Some("named-by-test")));
        assert_eq!(cs[2].lifecycle_scope, None);
        assert_eq!(cs[3].lifecycle_scope, None);
        assert_eq!(cs[4].lifecycle_scope, None, "a record is never a target");
        let v: serde_json::Value = serde_json::from_str(&wire).unwrap();
        assert_eq!(v["scoped"]["installed-example-directory"], 1);
        assert_eq!(v["kept-runtime"], serde_json::json!([{"by": "bin/app", "path": "libexec/x-samples/s-held"}]));
        assert!(!scoped_by_this_feature(&cs[0]), "Development is not test purpose");
        assert!(scoped_by_this_feature(&cs[1]));

        let mut cs = vec![binary("pkg:generic/s1", "libexec/x-samples/s1")];
        assert_eq!(apply(&mut cs, &[], &installed(InstalledTree::NotRecognised), &roots()), None);
        assert_eq!(cs[0].lifecycle_scope, None);
    }

    /// Spec 1716: a library carrying `framework`'s runner evidence at `rel`.
    fn framework_lib(purl: &str, rel: &str, framework: &str) -> ResolvedComponent {
        let mut c = binary(purl, rel);
        c.binary_role = Some(BinaryRole::SharedLibrary);
        c.extra_annotations.insert(
            crate::scan_fs::binary::test_runner::EVIDENCE_KEY.into(),
            serde_json::json!({ framework: ["defined-runner"] }),
        );
        c
    }

    fn test_prog(purl: &str, rel: &str) -> ResolvedComponent {
        let mut c = binary(purl, rel);
        c.lifecycle_scope = Some(LifecycleScope::Test);
        c
    }

    fn depends(from: &str, to: &str) -> Relationship {
        Relationship {
            from: from.into(),
            to: to.into(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance { source: "t".into(), data_type: "linkage".into() },
        }
    }

    /// Spec 1716: scope and C62 of the component with `purl` after `apply`.
    fn after(cs: &mut [ResolvedComponent], rels: &[Relationship], inputs: &Inputs, purl: &str) -> (Option<LifecycleScope>, Option<String>) {
        apply(cs, rels, inputs, &roots());
        let c = cs.iter().find(|c| c.purl.as_str() == purl).unwrap();
        (c.lifecycle_scope, c62(c).map(str::to_string))
    }

    const GT: &str = "pkg:generic/waybill-fixture-gt?file-sha256=01";
    const D: &str = "share/x/fixture_tests";

    #[test]
    fn s1716_a_framework_library_beside_a_test_is_test_payload() {
        for framework in ["googletest", "google-benchmark"] {
            let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), framework_lib(GT, &format!("{D}/libgt.so.1"), framework)];
            let got = after(&mut cs, &[], &installed(InstalledTree::Recognised), GT);
            assert_eq!(got, (Some(LifecycleScope::Test), Some("test-framework-library".into())), "{framework}");
            assert!(scoped_by_this_feature(&cs[1]));
        }
    }

    #[test]
    fn s1716_beside_means_beside_a_test_scoped_program() {
        // No test anywhere near.
        let mut cs = vec![test_prog("pkg:generic/t", "bin/t"), framework_lib(GT, "lib/libgt.so.1", "googletest")];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
        // Its only Test neighbour is a library, not a program.
        let mut other = framework_lib("pkg:generic/other?file-sha256=02", &format!("{D}/libother.so"), "googletest");
        other.lifecycle_scope = Some(LifecycleScope::Test);
        let mut cs = vec![other, framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest")];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
        // A second path with no test beside it.
        let mut two = framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest");
        two.evidence.source_file_paths.push(format!("{ROOT}/lib/libgt.so.1"));
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), two];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
    }

    #[test]
    fn s1716_an_owned_or_os_owned_library_is_not_a_candidate() {
        let mut owned = framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest");
        owned.parent_purl = Some("pkg:generic/waybill-fixture-gtest@1.0".into());
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), owned];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest")];
        let mut inputs = installed(InstalledTree::Image);
        inputs.os_claimed_paths.insert(PathBuf::from(format!("{ROOT}/{D}/libgt.so.1")));
        assert_eq!(after(&mut cs, &[], &inputs, GT).0, None);
    }

    /// A library whose path list was truncated may have a path beside no test
    /// that the list does not show (`is_target`).
    #[test]
    fn s1716_a_truncated_path_list_is_not_a_candidate() {
        let mut lib = framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest");
        lib.extra_annotations.insert(crate::scan_fs::file_tier::FILE_PATHS_TRUNCATED_KEY.into(), serde_json::json!(true));
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), lib];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
    }

    #[test]
    fn s1716_programs_and_libraries_without_evidence_are_never_candidates() {
        // A program with evidence is spec 1706's, never this rule's.
        let mut prog = framework_lib(GT, &format!("{D}/gt-prog"), "googletest");
        prog.binary_role = Some(BinaryRole::Application);
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), prog];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).1.as_deref(), Some("test-runner"));
        // A library with no evidence.
        let mut plain = binary(GT, &format!("{D}/libplain.so"));
        plain.binary_role = Some(BinaryRole::SharedLibrary);
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), plain];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
    }

    /// The step on its own: a program is never this rule's, even one no
    /// earlier rule scoped (through `apply`, spec 1706's rule scopes every
    /// such program first).
    #[test]
    fn s1716_the_step_never_takes_a_program() {
        let mut prog = framework_lib(GT, &format!("{D}/gt-prog"), "googletest");
        prog.binary_role = Some(BinaryRole::Application);
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), prog];
        let inputs = installed(InstalledTree::Recognised);
        let index = naming::Index::new(&cs, &[], &inputs, &roots());
        let (mut scoped, mut kept) = (BTreeMap::new(), BTreeSet::new());
        framework_library_step(&mut cs, &index, &inputs, &roots(), &mut scoped, &mut kept);
        assert_eq!(cs[1].lifecycle_scope, None);
        assert!(scoped.is_empty());
        // Positive control: the same file as a library is taken.
        cs[1].binary_role = Some(BinaryRole::SharedLibrary);
        framework_library_step(&mut cs, &index, &inputs, &roots(), &mut scoped, &mut kept);
        assert_eq!(cs[1].lifecycle_scope, Some(LifecycleScope::Test));
    }

    #[test]
    fn s1716_runtime_evidence_holds_a_framework_library() {
        // A runtime link.
        let mut cs = vec![
            test_prog("pkg:generic/t", &format!("{D}/t")),
            framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest"),
            binary("pkg:generic/app", "bin/app"),
        ];
        let wire = {
            let got = after(&mut cs, &[depends("pkg:generic/app", GT)], &installed(InstalledTree::Recognised), GT);
            assert_eq!(got.0, None);
            apply(&mut cs, &[depends("pkg:generic/app", GT)], &installed(InstalledTree::Recognised), &roots()).unwrap()
        };
        let v: serde_json::Value = serde_json::from_str(&wire).unwrap();
        assert_eq!(v["kept-runtime"], serde_json::json!([{"by": "bin/app", "path": format!("{D}/libgt.so.1")}]));
        // A runtime name, under spec 1715's relation.
        let user = named(binary("pkg:generic/user", &format!("{D}/user")), &["libgt.so.1"]);
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest"), user];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).0, None);
    }

    /// Edge case: a link from a test program is not runtime evidence.
    #[test]
    fn s1716_a_library_linked_only_by_tests_is_scoped() {
        let build = || vec![test_prog("pkg:generic/t", &format!("{D}/t")), framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest")];
        let mut cs = build();
        let got = after(&mut cs, &[depends("pkg:generic/t", GT)], &installed(InstalledTree::Recognised), GT);
        assert_eq!(got.1.as_deref(), Some("test-framework-library"));
        // Positive control: the same edge from a runtime program holds it.
        let mut cs = build();
        cs.push(binary("pkg:generic/app", "bin/app"));
        assert_eq!(after(&mut cs, &[depends("pkg:generic/app", GT)], &installed(InstalledTree::Recognised), GT).0, None);
    }

    #[test]
    fn s1716_copies_sharing_a_purl_are_scoped_together() {
        let mut far = framework_lib(GT, "lib/libgt.so.1", "googletest");
        far.parent_purl = None;
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest"), far];
        apply(&mut cs, &[], &installed(InstalledTree::Recognised), &roots());
        assert_eq!((cs[1].lifecycle_scope, cs[2].lifecycle_scope), (None, None));
    }

    #[test]
    fn s1716_a_scoped_library_keeps_its_derivation_and_output_is_deterministic() {
        let mut lib = framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest");
        lib.lifecycle_scope = Some(LifecycleScope::Test);
        lib.extra_annotations.insert(crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION.into(), serde_json::json!("test-directory"));
        let mut cs = vec![test_prog("pkg:generic/t", &format!("{D}/t")), lib];
        assert_eq!(after(&mut cs, &[], &installed(InstalledTree::Recognised), GT).1.as_deref(), Some("test-directory"));
        let build = || vec![test_prog("pkg:generic/t", &format!("{D}/t")), framework_lib(GT, &format!("{D}/libgt.so.1"), "googletest")];
        let (mut a, mut b) = (build(), build());
        assert_eq!(
            apply(&mut a, &[], &installed(InstalledTree::Recognised), &roots()),
            apply(&mut b, &[], &installed(InstalledTree::Recognised), &roots())
        );
    }

    fn c62(c: &ResolvedComponent) -> Option<&str> {
        c.extra_annotations.get(crate::resolve::scope_propagation::ANN_SCOPE_DERIVATION).and_then(|v| v.as_str())
    }

    #[test]
    fn strength_order_and_c62_values() {
        assert!(TestRule::ExportedTargetsTestPackage < TestRule::CtestDeclaration);
        assert!(TestRule::CtestDeclaration < TestRule::CtestDiscoveryScript);
        assert!(TestRule::CtestDiscoveryScript < TestRule::TestDirectory);
        let mut d = TestDeclarations::default();
        d.declare("bin/t".into(), TestRule::CtestDeclaration);
        d.declare("bin/t".into(), TestRule::ExportedTargetsTestPackage);
        d.declare("bin/t".into(), TestRule::CtestDeclaration);
        assert_eq!(d.paths[Path::new("bin/t")], TestRule::ExportedTargetsTestPackage);
        let values: Vec<&str> = TestRule::ALL.iter().map(|r| r.c62()).collect();
        assert_eq!(values, ["ctest-declaration", "ctest-discovery-script", "exported-targets-test-package", "test-directory"]);
    }

    /// FR-011: nothing read and nothing scoped → no C226.
    #[test]
    fn the_wire_record_and_its_absence() {
        let mut cs = vec![binary("pkg:generic/a?file-sha256=1", "bin/a")];
        assert_eq!(apply(&mut cs, &[], &installed(InstalledTree::NotRecognised), &roots()), None);
        let mut inputs = installed(InstalledTree::Recognised);
        inputs.declarations.coverage.ctest = 1;
        let wire = apply(&mut cs, &[], &inputs, &roots()).unwrap();
        assert_eq!(
            wire,
            r#"{"declarations":{"ctest":1,"exported-targets":0,"owned-by-os-package":0},"installed-tree":"recognised","locations":{"not-shipped":0,"outside-root":0,"resolved":0,"unresolved":0},"scoped":{"ctest-declaration":0,"ctest-discovery-script":0,"exported-targets-test-package":0,"test-directory":0}}"#
        );
    }

    #[test]
    fn a_declaration_scopes_in_any_tree() {
        let mut inputs = installed(InstalledTree::NotRecognised);
        inputs.declarations.declare("bin/t".into(), TestRule::CtestDeclaration);
        let mut cs = vec![binary("pkg:generic/t?file-sha256=1", "bin/t"), binary("pkg:generic/p?file-sha256=2", "bin/p")];
        apply(&mut cs, &[], &inputs, &roots());
        assert_eq!(cs[0].lifecycle_scope, Some(LifecycleScope::Test));
        assert_eq!(c62(&cs[0]), Some("ctest-declaration"));
        assert_eq!(cs[1].lifecycle_scope, None);
    }

    /// FR-005 and FR-015: exact names, and only in an installed tree.
    #[test]
    fn test_directories_match_exactly_and_only_when_installed() {
        let mk = || {
            vec![
                file_tier("pkg:generic/f1", &["share/p/tests/in.dat"]),
                file_tier("pkg:generic/f2", &["lib/test_plugins/x.so"]),
                file_tier("pkg:generic/f3", &["lib/x/.upstream-tests/t.cpp"]),
                file_tier("pkg:generic/f4", &["share/p/testing/in.dat"]),
                file_tier("pkg:generic/f5", &["share/attestation/x"]),
                file_tier("pkg:generic/f6", &["share/contest/x"]),
                file_tier("pkg:generic/f7", &["tests"]),
            ]
        };
        let mut cs = mk();
        apply(&mut cs, &[], &installed(InstalledTree::Recognised), &roots());
        let scoped: Vec<bool> = cs.iter().map(|c| c.lifecycle_scope.is_some()).collect();
        assert_eq!(scoped, [true, true, true, false, false, false, false]);
        assert_eq!(c62(&cs[0]), Some("test-directory"));
        let mut cs = mk();
        assert_eq!(apply(&mut cs, &[], &installed(InstalledTree::NotRecognised), &roots()), None);
        assert!(cs.iter().all(|c| c.lifecycle_scope.is_none()));
    }

    /// Research R6: every path must match, and the weakest witness is recorded.
    #[test]
    fn every_path_must_match() {
        let mut inputs = installed(InstalledTree::Image);
        inputs.declarations.declare("bin/t".into(), TestRule::CtestDeclaration);
        let mut cs = vec![
            file_tier("pkg:generic/both", &["lib/x.dat", "share/p/tests/x.dat"]),
            file_tier("pkg:generic/weakest", &["bin/t", "share/p/tests/t"]),
        ];
        apply(&mut cs, &[], &inputs, &roots());
        assert_eq!(cs[0].lifecycle_scope, None);
        assert_eq!(c62(&cs[1]), Some("test-directory"));
    }

    #[test]
    fn what_is_never_scoped() {
        let mut inputs = installed(InstalledTree::Image);
        inputs.declarations.declare("bin/t".into(), TestRule::CtestDeclaration);
        // Already scoped by its reader: untouched.
        let mut pre = binary("pkg:generic/t?file-sha256=1", "bin/t");
        pre.lifecycle_scope = Some(LifecycleScope::Development);
        // A truncated file-tier path list: not every path is known.
        let mut trunc = file_tier("pkg:generic/f", &["share/p/tests/x"]);
        trunc.extra_annotations.insert(crate::scan_fs::file_tier::FILE_PATHS_TRUNCATED_KEY.into(), serde_json::json!("true"));
        // An identity found inside a binary, and a package component.
        let mut embedded = mk_component("pkg:generic/zlib@1.3");
        embedded.evidence.source_file_paths = vec![format!("{ROOT}/bin/t")];
        let mut npm = mk_component("pkg:npm/x@1");
        npm.evidence.source_file_paths = vec![format!("{ROOT}/share/p/tests/x")];
        let mut cs = vec![pre, trunc, embedded, npm];
        apply(&mut cs, &[], &inputs, &roots());
        assert_eq!(cs[0].lifecycle_scope, Some(LifecycleScope::Development));
        assert!(c62(&cs[0]).is_none());
        assert!(cs[1..].iter().all(|c| c.lifecycle_scope.is_none()));
    }

    #[test]
    fn a_declared_test_package_component_is_scoped_by_purl() {
        let mut inputs = installed(InstalledTree::NotRecognised);
        inputs.declarations.package_purls.insert("pkg:generic/p-tests@1".into());
        let mk = |purl: &str| {
            let mut c = mk_component(purl);
            waybill_common::types::vocab::set_source_mechanism(&mut c.extra_annotations, waybill_common::types::vocab::SourceMechanism::CmakePackageVersion);
            c
        };
        let mut cs = vec![mk("pkg:generic/p-tests@1"), mk("pkg:generic/p@1")];
        apply(&mut cs, &[], &inputs, &roots());
        assert_eq!(c62(&cs[0]), Some("exported-targets-test-package"));
        assert_eq!(cs[1].lifecycle_scope, None);
    }

    /// FR-012: #1524's set, binaries only, recognition not required.
    #[test]
    fn include_test_binaries_scopes_what_1524_skips() {
        let mut inputs = installed(InstalledTree::NotRecognised);
        inputs.include_test_binaries = true;
        let mut cs = vec![
            binary("pkg:generic/a?file-sha256=1", "llvm/test/Inputs/core"),
            binary("pkg:generic/b?file-sha256=2", "src/Inputs/x.o"),
            file_tier("pkg:generic/f", &["llvm/test/x.ll"]),
        ];
        apply(&mut cs, &[], &inputs, &roots());
        assert_eq!(c62(&cs[0]), Some("test-directory"));
        assert_eq!(c62(&cs[1]), Some("test-directory"));
        assert_eq!(cs[2].lifecycle_scope, None);
    }

    /// FR-013.
    #[test]
    fn an_os_owned_file_is_not_scoped() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("usr/share/p/tests")).unwrap();
        let owned = root.join("usr/share/p/tests/a");
        let free = root.join("usr/share/p/tests/b");
        std::fs::write(&owned, b"a").unwrap();
        std::fs::write(&free, b"b").unwrap();
        let mut inputs = installed(InstalledTree::Image);
        inputs.os_claimed_paths.insert(owned.clone());
        // File-tier paths are root-relative, as the orphan walker writes them.
        let mk = |p: &Path, purl: &str| {
            let mut c = file_tier(purl, &[]);
            c.evidence.source_file_paths = vec![p.strip_prefix(&root).unwrap().to_string_lossy().into_owned()];
            c
        };
        let mut cs = vec![mk(&owned, "pkg:generic/a"), mk(&free, "pkg:generic/b")];
        apply(&mut cs, &[], &inputs, &[root]);
        assert_eq!(cs[0].lifecycle_scope, None);
        assert_eq!(cs[1].lifecycle_scope, Some(LifecycleScope::Test));
    }
}
