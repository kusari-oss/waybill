"""Spec 2004's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
PO = "waybill-cli/src/scan_fs/passed_over.rs"
RQ = "waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs"
FL = "waybill-cli/src/scan_fs/catalog/failures.rs"
RS = "waybill-cli/src/generate/root_selector.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
CO = "waybill-cli/src/generate/cyclonedx/compositions.rs"
GC = "waybill-cli/src/generate/graph_completeness/mod.rs"
DB = "waybill-cli/src/scan_fs/package_db/mod.rs"
CE = "waybill-cli/src/report/census.rs"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/passed_over/) | test(/^pip_truth_ii::/) | test(/requirements_txt::/) | test(/^repo_report/) | test(/census::/) | test(/root_selector::/)"]
M = [
    ("E1 -e before a VCS line is skipped again", RQ,
     "let line = editable_target(line).unwrap_or(line);",
     'let line = editable_target(line).filter(|t| !t.starts_with("git+")).unwrap_or(line);', A),
    ("L1 a skipped file is a known gap", FL,
     "Reason::DirectorySkipped => Loss::Skipped,", "Reason::DirectorySkipped => Loss::KnownGap,", A),
    ("L2 a skipped file withdraws the subject", RS,
     "        Loss::Skipped => None,\n", "        Loss::Skipped => Some(None),\n", A),
    ("L3 a skipped file is a lost reader", SC,
     "Loss::InputUnavailable | Loss::Chosen | Loss::InputChosen | Loss::Skipped => false,",
     "Loss::InputUnavailable | Loss::Chosen | Loss::InputChosen => false,\n        Loss::Skipped => true,", A),
    ("L4 a skipped file leaves the root's claim", CO,
     "Loss::KnownGap | Loss::Chosen | Loss::Partial | Loss::Skipped => loss = Some(Aggregate::Incomplete),",
     "Loss::KnownGap | Loss::Chosen | Loss::Partial => loss = Some(Aggregate::Incomplete),\n            Loss::Skipped => {}", A),
    ("G1 an empty document with a skipped file is partial", GC,
     """        // As for unread declarations: an empty document is not a complete
        // graph when inputs went unread.
        result.value = if result.total_count == 0 || result.value == GraphCompletenessValue::Unknown {""",
     """        // As for unread declarations: an empty document is not a complete
        // graph when inputs went unread.
        result.value = if result.value == GraphCompletenessValue::Unknown {""", A),
    ("G2 C348 does not lower completeness", GC,
     "    if kinds.is_empty() {\n        return result;\n    }\n    result.reason_codes.push(ReasonCode::InputsWithoutReader",
     "    if true {\n        return result;\n    }\n    result.reason_codes.push(ReasonCode::InputsWithoutReader", A),
    ("C1 C348 leaves the root's claim", CO,
     "            .map(|_| Aggregate::Incomplete)\n    });", "            .map(|_| Aggregate::Incomplete)\n            .filter(|_| false)\n    });", A),
    ("K1 any setup.py is setuptools", PO,
     '"setup.py" if imports_setuptools(&dir.join(name)) => "python-setuptools",', '"setup.py" => "python-setuptools",', A),
    ("K2 a Pipfile beside its lock is listed", PO,
     'if name == "Pipfile" && dir.join("Pipfile.lock").is_file() {', 'if name == "Pipfile" && false {', A),
    ("K3 Nix is a kind", PO,
     '        if eco == "nix" {\n            return None;\n        }\n', "", A),
    ("K4 any environment.yml is conda", PO,
     '"environment.yml" | "environment.yaml" if declares_conda_dependencies(&dir.join(name)) => "python-conda",',
     '"environment.yml" | "environment.yaml" => "python-conda",', A),
    ("D7 a build tree is looked into", PO,
     "fn is_build_output(dir: &Path) -> bool {\n", "fn is_build_output(dir: &Path) -> bool {\n    let _ = dir;\n    return false;\n    #[allow(unreachable_code)]\n", A),
    ("W1 the listed dot-directories are not opened", PO,
     "    opened.extend(LISTED_DOT_DIRECTORIES);\n", "", A),
    ("W2 a reader that did not run passes over its files", PO,
     "if let Some(reader) = reader_of(&name).filter(|r| ran.contains(r)) {", "if let Some(reader) = reader_of(&name) {", A),
    ("R1 a file a component lists is reported", PO,
     "found.skipped.iter().filter(|(_, f)| !read.contains(f))", "found.skipped.iter().filter(|_| true)", A),
    ("I1 an image scan collects too", DB,
     "    if ctx.scan_mode == crate::scan_fs::ScanMode::Path {\n        if let Some(r) = register(\"passed-over\"",
     "    if true {\n        if let Some(r) = register(\"passed-over\"", A),
    ("P1 repo report counts the registration as a claim", CE,
     "!self.catch_all.contains(id) && *id != ReaderId::PASSED_OVER", "!self.catch_all.contains(id)", A),
]
