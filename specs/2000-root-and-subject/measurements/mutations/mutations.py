"""Spec 2000's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
G = "waybill-cli/src/generate/graph_completeness/mod.rs"
R = "waybill-cli/src/generate/root_selector.rs"
P = "waybill-cli/src/scan_fs/component_passes.rs"
A = ["-E", "test(/^root_and_subject::/) | test(/root_selector::/) | test(/graph_completeness::/) | test(/component_passes::/) | test(/^root_when_reader_lost::/) | test(/^subject_and_reach::/)"]
M = [
    ("G1 the stale index is kept", G,
     "Some(j) => crate::generate::root_selector::ResolvedRootSubject::MainModule(j),",
     "Some(_) => crate::generate::root_selector::ResolvedRootSubject::MainModule(*i),", A),
    ("L1 the derived directories are ignored", R,
     "let dirs: Vec<PathBuf> = derived.unwrap_or_else(|| {", "let dirs: Vec<PathBuf> = derived.filter(|_| false).unwrap_or_else(|| {", A),
    ("L2 a candidate with two directories counts", R,
     "        [one] => Some(PathBuf::from(one)),\n        _ => None,",
     "        [one] => Some(PathBuf::from(one)),\n        [first, ..] => Some(PathBuf::from(first)),\n        _ => None,", A),
    ("S1 marked main modules stay candidates", R,
     ".filter(|&i| !components[i].extra_annotations.contains_key(IN_SUBMODULE_KEY))", ".filter(|_| true)", A),
    ("S2 the mark goes on non-main modules", R,
     "if subs.is_empty() || !is_main_module(c) {\n            continue;\n        }\n        let roots",
     "if subs.is_empty() || is_main_module(c) {\n            continue;\n        }\n        let roots", A),
    ("S3 the pass is not run", P,
     "    Step::Pass(&MARK_IN_SUBMODULE),\n", "", A),
]
