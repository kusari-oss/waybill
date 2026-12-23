"""Spec 1997 (T017): the decision points, one mutation each. (id, file, old, new, nextest args)."""
W = "waybill-cli/src/scan_fs/workspace_root.rs"
P = "waybill-cli/src/generate/split.rs"
E = "waybill-cli/src/scan_fs/package_db/elixir.rs"
R = "waybill-cli/src/scan_fs/package_db/erlang.rs"
T = ["--bins", "--test", "beam_readers", "--test", "scope_propagation_ecosystems", "--test", "post_move_reader_fixes"]
M = [
    ("W1 an OTP application is named by its src/", W, '        Some(src) if normalized.ends_with(".app.src") && src.file_name().is_some_and(|n| n == "src") => src,', '        Some(src) if false && src.file_name().is_some_and(|n| n == "src") => src,', T),
    ("P1 split names the src/ directory", P, "        if otp {\n            return dir.parent().map(PathBuf::from).unwrap_or_default();\n        }", "        if otp && false {\n            return dir.parent().map(PathBuf::from).unwrap_or_default();\n        }", T),
    ("E1 the lock's dependency list is not read", E, "    let deps = top_level_lists(after_atom).get(1).map(|l| parse_hex_deps(l)).unwrap_or_default();", "    let deps = top_level_lists(after_atom).get(0).map(|l| parse_hex_deps(l)).unwrap_or_default();", T),
    ("E2 a missing optional dependency is named", E, "                .filter(|(name, optional)| !optional || locked.contains(name.as_str()))", "                .filter(|(_name, _optional)| true)", T),
    ("E3 a missing required dependency is not named", E, "                .filter(|(name, optional)| !optional || locked.contains(name.as_str()))", "                .filter(|(name, _optional)| locked.contains(name.as_str()))", T),
    ("E4 a transitive entry is runtime again", E, "                    LifecycleScope::Runtime\n                }\n            });\n", "                    LifecycleScope::Runtime\n                }\n            })\n            .or(Some(LifecycleScope::Runtime));\n", T),
    ("E5 optional is not recognised", E, '            out.push((name, body.contains("optional: true")));', "            out.push((name, false));", T),
    ("R1 profile dependencies are dropped beside a lock", R, "                if decl.profile.is_none() || locked.contains(decl.name.as_str()) {", "                if true {", T),
    ("R2 a locked name is emitted again", R, "                if decl.profile.is_none() || locked.contains(decl.name.as_str()) {", "                if decl.profile.is_none() {", T),
]
