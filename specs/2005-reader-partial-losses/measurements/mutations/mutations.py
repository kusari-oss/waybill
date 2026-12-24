"""Spec 2005's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
P = "waybill-cli/src/scan_fs/package_db/"
D = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
U = "crate::scan_fs::catalog::losses::unreadable(crate::scan_fs::walk_registry::ReaderId::"
N = "crate::scan_fs::catalog::losses::unnamed(crate::scan_fs::walk_registry::ReaderId::"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/^reader_partial_losses::/) | test(/losses::/) | test(/s2005_attach/) | test(/byte_identity::malformed/)"]
def drop(call):  # the one site's call, removed
    return call, "let _ = ();"
M = [
    ("A1 attach records no lost file", D, "            self.failures.push(CatalogFailure {\n                cataloger: id.as_str(),\n                reason: Reason::UnreadableEntry,",
     "            let _ = &rel;\n            #[allow(unreachable_code)]\n            if true { continue; }\n            self.failures.push(CatalogFailure {\n                cataloger: id.as_str(),\n                reason: Reason::UnreadableEntry,", A),
    ("A2 attach records for a lost cataloger", D, "if !kept(&self.statuses, &id) || !seen.insert((id, rel.clone())) {", "if !seen.insert((id, rel.clone())) {", A),
    ("A3 attach names a file twice", D, "if !kept(&self.statuses, &id) || !seen.insert((id, rel.clone())) {", "if !kept(&self.statuses, &id) || (!seen.insert((id, rel.clone())) && false) {", A),
    ("A4 attach drops the unnamed", D, "                Some((_, output)) => output.append_unnamed(&UNNAMED_DECLARATIONS, item),", "                Some(_) => {}", A),
    ("S1 npm bun.lock", P + "npm/bun_lock.rs", *drop(U + "NPM, &path);"), A),
    ("S2 pip uv.lock", P + "pip/uv_lock.rs", *drop(U + "PIP, &path);"), A),
    ("S3 pip uv.lock entry with no name", P + "pip/uv_lock.rs",
     "without a top-level `name` are unresolvable. Warn and skip.\n            // Spec 2005 (#2156): the document says so.\n            " + U + "PIP, std::path::Path::new(source_path));",
     "without a top-level `name` are unresolvable. Warn and skip.\n            // Spec 2005 (#2156): the document says so.\n            let _ = ();", A),
    ("S4 pip dynamic file", P + "pip/mod.rs", *drop(U + "PIP, &abs);"), A),
    ("S5 gradle lockfile line", P + "gradle/lockfile.rs",
     "let Some((coord, configs)) = line.split_once('=') else {\n            // Spec 2005 (#2156): the document says so.\n            " + U + "GRADLE, path);",
     "let Some((coord, configs)) = line.split_once('=') else {\n            // Spec 2005 (#2156): the document says so.\n            let _ = ();", A),
    ("S6 nuget packages.lock.json", P + "nuget/packages_lock.rs",
     "        Err(e) => {\n            // Spec 2005 (#2156): the document says so.\n            " + U + "NUGET, path);\n            tracing::warn!(\n                path = %path.display(),\n                error = %e,\n                \"failed to parse packages.lock.json",
     "        Err(e) => {\n            // Spec 2005 (#2156): the document says so.\n            let _ = ();\n            tracing::warn!(\n                path = %path.display(),\n                error = %e,\n                \"failed to parse packages.lock.json", A),
    ("S7 nuget .deps.json", P + "nuget/deps_json.rs",
     "        Err(e) => {\n            // Spec 2005 (#2156): the document says so.\n            " + U + "NUGET, path);\n            tracing::warn!(\n                path = %path.display(),\n                err = %e,\n                \"failed to parse .deps.json",
     "        Err(e) => {\n            // Spec 2005 (#2156): the document says so.\n            let _ = ();\n            tracing::warn!(\n                path = %path.display(),\n                err = %e,\n                \"failed to parse .deps.json", A),
    ("S8 nuget reference with no Include", P + "nuget/mod.rs", *drop(N + 'NUGET, &format!("<PackageReference Version=\\"{}\\">", r.version.as_deref().unwrap_or("")), project_path);'), A),
    ("S9 composer.json", P + "composer.rs", *drop(U + "COMPOSER, &composer_json_path);"), A),
    ("S10 composer lock entry name", P + "composer.rs", *drop(N + "COMPOSER, &pkg.name, std::path::Path::new(source_path));"), A),
    ("S11 cocoapods Podfile.lock", P + "cocoapods.rs", *drop(U + "COCOAPODS, &lockfile_path);"), A),
    ("S12 cocoapods PODS entry", P + "cocoapods.rs", *drop(U + "COCOAPODS, source_path_buf);"), A),
    ("S13 dart pubspec.yaml", P + "dart.rs",
     "            Err(err) => {\n                // Spec 2005 (#2156): the document says so.\n                " + U + "DART, &pubspec_path);",
     "            Err(err) => {\n                // Spec 2005 (#2156): the document says so.\n                let _ = ();", A),
    ("S14 dart manifest dependency name", P + "dart.rs", *drop(N + 'DART, &format!("{name} {constraint}"), pubspec_path);'), A),
]
