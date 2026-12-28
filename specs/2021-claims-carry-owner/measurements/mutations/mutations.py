"""Spec 2021's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (scripts/verify/mutate.py checks). Decision points only."""
O = "waybill-cli/src/scan_fs/package_db/owned_files.rs"
P = "waybill-cli/src/cli/command_passes.rs"
D = "waybill-cli/src/scan_fs/package_db/dpkg.rs"
OP = "waybill-cli/src/scan_fs/package_db/opkg.rs"
G = "waybill-cli/src/scan_fs/package_db/gem.rs"
N = "waybill-cli/src/scan_fs/package_db/npm/mod.rs"
B = "waybill-cli/src/scan_fs/package_db/brew.rs"
PI = "waybill-cli/src/scan_fs/package_db/pip/mod.rs"
A = ["--lib", "--bins", "--test", "it", "-E", "test(/bsi_owned_files::|owned_files::tests|dpkg::tests|apk::tests|alpm::tests|opkg::tests/)"]
M = [
    ("O1 no match by source", O, "            Owner::Source(p) => by_source.entry(rel(p)).or_default().push(owned),", "            Owner::Source(_) => {}", A),
    ("O2 no match by PURL", O, "        if let Some(o) = by_purl.get(c.purl.as_str()) {", "        if let Some(o) = by_purl.get(c.purl.as_str()).filter(|_| false) {", A),
    ("O3 no <name>:<arch> list", O, "            if let Some(o) = by_package.get(&(eco, name, None)).or_else(|| by_package.get(&(eco, name, arch.as_deref()))) {", "            if let Some(o) = by_package.get(&(eco, name, None)) {", A),
    ("O4 node_modules not skipped", O, "            if !skip_dirs.iter().any(|s| e.file_name() == *s) {", "            if true {", A),
    ("O5 a directory symlink is followed", O, "        let Ok(t) = e.file_type() else { continue };", "        let Ok(t) = std::fs::metadata(e.path()).map(|m| m.file_type()) else { continue };", A),
    ("O6 no adoption", O, "                if existing[i].parent_purl.is_none()\n", "                if false && existing[i].parent_purl.is_none()\n", A),
    ("O7 adoption not applied", P, "            s.components[i].parent_purl = Some(owner);", "            let _ = (i, owner);", A),
    ("R1 dpkg claims a relative line", D, "            let Some(stripped) = line.strip_prefix('/') else {\n                continue;\n            };", "            let stripped = line.strip_prefix('/').unwrap_or(line);", A),
    ("R2 opkg var/lib unread", OP, '    let extra = super::dpkg::list_ownership(rootfs, "var/lib/opkg/info", "opkg", false);', "    let extra = crate::scan_fs::catalog::Ownership::default();", A),
    ("G1 gem dir by name, not stem", G, '        out.push(owner.clone(), Owned::Under { dir: home.join("gems").join(stem), skip_dirs: &[] });', '        out.push(owner.clone(), Owned::Under { dir: home.join("gems").join(&fields.name), skip_dirs: &[] });', A),
    ("G2 no extensions", G, "                if d.is_dir() {\n                    out.push(owner.clone(), Owned::Under { dir: d, skip_dirs: &[] });", "                if false {\n                    out.push(owner.clone(), Owned::Under { dir: d, skip_dirs: &[] });", A),
    ("G3 no default gems", G, '        let dir = if dir.file_name().is_some_and(|n| n == "default") { dir.parent() } else { Some(dir) };', "        let dir = Some(dir);", A),
    ("N1 a project owns its tree", N, "        if in_node_modules {", "        if true {", A),
    ("N2 no scoped packages", N, "                || p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('@'))", "                || false", A),
    ("B1 no casks", B, '            comps.iter().position(|c| c.as_os_str() == ".metadata").and_then(|i| {', '            comps.iter().position(|c| c.as_os_str() == ".metadata").filter(|_| false).and_then(|i| {', A),
    ("P1 pip owns nothing", PI, "            if !owned.is_empty() {\n                ownership.push(", "            if false {\n                ownership.push(", A),
]
