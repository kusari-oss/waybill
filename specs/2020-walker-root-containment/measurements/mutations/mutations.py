"""Spec 2020's mutations: (id, file, old, new, nextest args). Decision points only."""
W = "waybill-cli/src/scan_fs/walk_registry/walker.rs"
S = "waybill-cli/src/scan_fs/walk.rs"
A = ["--lib", "--bins", "--test", "it", "-E", "test(/scan_root_containment::|binary_symlink|installed_lib_us1::|walk::tests|walk_registry/)"]
M = [
    ("W1 a directory out of the root is walked", W, "        if !canonical.starts_with(&self.canonical_root) {", "        if false {", A),
    ("W2 an escaping file link is dispatched as itself", W, "    let rel = link.strip_prefix(root).ok()?;", "    return Some(link.to_path_buf());\n    #[allow(unreachable_code)]\n    let rel = link.strip_prefix(root).ok()?;", A),
    ("W3 a link inside the root is not dispatched", W, "    if std::fs::canonicalize(link).is_ok_and(|c| c.starts_with(canonical_root)) {\n        return Some(link.to_path_buf());", "    if false {\n        return Some(link.to_path_buf());", A),
    ("S1 safe_walk yields an escaping file link", S, "            if entry.file_type().is_ok_and(|t| t.is_symlink())\n                && !std::fs::canonicalize(&path).is_ok_and(|c| c.starts_with(canonical_rootfs))", "            if false\n                && !std::fs::canonicalize(&path).is_ok_and(|c| c.starts_with(canonical_rootfs))", A),
]
