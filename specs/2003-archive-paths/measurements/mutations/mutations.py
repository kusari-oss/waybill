"""Spec 2003's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
MOD = "waybill-cli/src/scan_fs/mod.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
EP = "waybill-cli/src/scan_fs/package_db/exclude_path.rs"
WK = "waybill-cli/src/scan_fs/file_tier/walker.rs"
MG = "waybill-cli/src/scan_fs/archive/merge.rs"
CP = "waybill-cli/src/cli/command_passes.rs"
SR = "waybill-cli/src/scan_fs/package_db/cmake/searches.rs"
CM = "waybill-cli/src/scan_fs/package_db/cmake.rs"
PJ = "waybill-cli/src/cli/pre_join_passes.rs"
YR = "waybill-cli/src/scan_fs/package_db/yocto/recipe.rs"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/^archive_paths::/) | test(/^file_tier_archive_catalogers::/) | test(/^declared_document_rows::/) | test(/^five_readers::/) | test(/searches::/) | test(/exclude_path::/)"]
M = [
    ("X1 a member is scanned with no exclusions", SC,
     "    let member_exclude_set = exclude_set.patterns_only();", "    let member_exclude_set = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();", A),
    ("X2 a member keeps the literals too", EP,
     "    pub fn patterns_only(&self) -> Self {\n        Self {", "    pub fn patterns_only(&self) -> Self {\n        if self.is_empty() || !self.is_empty() {\n            return self.clone();\n        }\n        Self {", A),
    ("K1 a member's walker stats are dropped", MOD,
     "        result.archives.member_file_inventory.add_skips(&stats);", "        let _ = stats;", A),
    ("K2 the merge drops nested members' stats", MG,
     "    into.member_file_inventory.add_skips(&archives.member_file_inventory);", "", A),
    ("K3 the resolved pass does not add the members' stats", CP,
     "        stats.add_skips(&s.archive_file_inventory);", "", A),
    ("K4 build directories are not added", WK,
     "        self.build_dir_skipped += other.build_dir_skipped;", "", A),
    ("F1 C237 does not sum", SR,
     "    out.read += member.read;", "", A),
    ("F2 C237 sums nothing", SR,
     "    Some(out)\n}", "    let _ = out;\n    None\n}", A),
    ("B1 a member reads the operator's build trees", CM,
     "    let is_member = crate::scan_fs::archive::member_name(scan_root).is_some();", "    let is_member = false;", A),
    ("L1 the workspace member is found from the canonical root only", MOD,
     "                    .or_else(|| also_root.and_then(|r| workspace_root::derive_workspace_root(p, r, mode)))\n", "", A),
    ("L2 the given root is never passed", PJ,
     "        let given = (canonical_root != s.root_path).then_some(s.root_path.as_path());", "        let given: Option<&std::path::Path> = None;", A),
    ("Y1 appends keep their absolute path", YR,
     ".and_then(|s| crate::scan_fs::declared_attach::relative(s, rootfs, &canonical_root))", ".and_then(|_| None::<std::path::PathBuf>)", A),
]
