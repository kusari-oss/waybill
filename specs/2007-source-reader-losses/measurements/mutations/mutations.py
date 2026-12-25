"""Spec 2007's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks). Decision points only."""
P = "waybill-cli/src/scan_fs/package_db/"
C = "waybill-cli/src/scan_fs/catalog/"
L = "crate::scan_fs::catalog::losses::"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/^source_reader_losses::/) | test(/losses::/) | test(/s2007_attach|s2005_attach/) | test(/byte_identity::malformed/)"]
M = [
    ("S1 a limit is recorded as unreadable", C + "dispatch.rs", "Lost::Limit => Reason::LimitReached,", "Lost::Limit => Reason::UnreadableEntry,", A),
    ("S2 one file, two reasons, collapse", C + "dispatch.rs", "!seen.insert((id, rel.clone(), why))", "!seen.insert((id, rel.clone(), super::losses::Lost::Unreadable))", A),
    ("S3 form-not-read is recorded as name-not-a-purl", C + "dispatch.rs", "super::losses::Unnamed::FormNotRead => UnnamedReason::FormNotRead { reader: id.as_str() },", "super::losses::Unnamed::FormNotRead => UnnamedReason::NameNotAPurl { reader: id.as_str() },", A),
    ("S4 pip's fallback records are dropped", P + "pants/mod.rs", "            " + L + "record_as(crate::scan_fs::walk_registry::ReaderId::PANTS, pip_losses);", "            drop(pip_losses);", A),
    ("P1 a pex entry with no name", P + "pants/lockfile.rs", "    if req.project_name.trim().is_empty() {\n        // Spec 2007 (#2156): the document says so.\n        " + L + "unreadable(", "    if req.project_name.trim().is_empty() {\n        // Spec 2007 (#2156): the document says so.\n        let _ = (", A),
    ("P2 a pex entry's package URL", P + "pants/lockfile.rs", L + "unnamed(crate::scan_fs::walk_registry::ReaderId::PANTS,", "let _ = (crate::scan_fs::walk_registry::ReaderId::PANTS,", A),
    ("P3 a table-shaped resolve", P + "pants/mod.rs", L + "form_not_read(crate::scan_fs::walk_registry::ReaderId::PANTS,", "let _ = (crate::scan_fs::walk_registry::ReaderId::PANTS,", A),
    ("P4 a declared resolve that is not there", P + "pants/mod.rs", L + "unreadable(crate::scan_fs::walk_registry::ReaderId::PANTS, &joined);", "let _ = &joined;", A),
    ("P5 the pex reader records pants.toml with no lockfile", P + "pants/mod.rs", "    if pants_toml_lost && !out.is_empty() {", "    if pants_toml_lost {", A),
    ("P6 a pants lockfile neither Pex nor uv", P + "pants/mod.rs", "            // Spec 2007 (#2156): the document says so.\n            " + L + "unreadable(crate::scan_fs::walk_registry::ReaderId::PANTS, &candidate.path);\n            tracing::warn!(\n                lockfile = %candidate.path.display(),\n                \"pants-pex reader: parse failed", "            tracing::warn!(\n                lockfile = %candidate.path.display(),\n                \"pants-pex reader: parse failed", A),
    ("J1 a coursier metadata version is unreadable", P + "pants_jvm/mod.rs", "if msg.starts_with(\"unsupported metadata version\") {", "if msg.is_empty() {", A),
    ("J2 a coursier dependency coordinate", P + "pants_jvm/lockfile.rs", "                None => {\n                    // Spec 2007 (#2156): the document says so.\n                    " + L + "unreadable(", "                None => {\n                    // Spec 2007 (#2156): the document says so.\n                    let _ = (", A),
    ("G1 the go reader records pants.toml with no Go targets", P + "pants_go/mod.rs", "            // Spec 2007 (#2156, FR-006): as above.\n            if has_go_targets {", "            // Spec 2007 (#2156, FR-006): as above.\n            if true {", A),
    ("SH1 a non-literal source= is a target not read", P + "pants_shell/mod.rs", "                            " + L + "form_not_read(crate::scan_fs::walk_registry::ReaderId::PANTS_SHELL, snippet, build_file)", "                            " + L + "unreadable(crate::scan_fs::walk_registry::ReaderId::PANTS_SHELL, build_file)", A),
    ("SH2 the shell reader records pants.toml with no shell targets", P + "pants_shell/mod.rs", "                    if shell_targets_found > 0 {", "                    if true {", A),
    ("B1 bazel's MODULE.bazel", P + "bazel.rs", "            " + L + "unreadable(crate::scan_fs::walk_registry::ReaderId::BAZEL, path);\n            tracing::warn!(\n                path = %path.display(),\n                error = %e,\n                \"failed to read MODULE.bazel", "            tracing::warn!(\n                path = %path.display(),\n                error = %e,\n                \"failed to read MODULE.bazel", A),
    ("E1 a mix.lock with no entries", P + "elixir.rs", "            warned += 1;\n            // Spec 2007 (#2156): the document says so.\n            " + L + "unreadable(crate::scan_fs::walk_registry::ReaderId::ELIXIR, &lockfile_path);", "            warned += 1;", A),
    ("R1 a rebar.lock entry's package URL", P + "erlang.rs", L + "unnamed(crate::scan_fs::walk_registry::ReaderId::ERLANG, entry.name(),", "let _ = (crate::scan_fs::walk_registry::ReaderId::ERLANG, entry.name(),", A),
    ("H1 a second cabal is unreadable", P + "haskell.rs", L + "lost(crate::scan_fs::walk_registry::ReaderId::HASKELL, path, " + L + "Lost::NotRead);", L + "unreadable(crate::scan_fs::walk_registry::ReaderId::HASKELL, path);", A),
    ("H2 a git extra-dep's URL keeps its credentials", P + "haskell.rs", "&waybill::identifiers::sanitize::sanitize_declared_url(git, &manifest)", "git.as_str()", A),
    ("K1 an unresolved Kotlin dependency", P + "kotlin_dsl/build_script.rs", "            " + L + "form_not_read(crate::scan_fs::walk_registry::ReaderId::KOTLIN_DSL, &written, source_path);", "            let _ = &written;", A),
    ("SC1 a JSON file of another shape is an unread sbt lock", P + "scala.rs", "if msg.starts_with(\"read failed\") || msg.starts_with(\"JSON parse failed\") {", "if !msg.is_empty() {", A),
    ("SW1 an unknown Package.resolved version is unreadable", P + "swift/mod.rs", "if *version >= 0 => " + L + "Lost::UnsupportedVersion,", "if *version >= 0 => " + L + "Lost::Unreadable,", A),
    ("V1 a vcpkg overlay port", P + "vcpkg.rs", "                " + L + "unreadable(crate::scan_fs::walk_registry::ReaderId::VCPKG, &manifest_path);", "                let _ = &manifest_path;", A),
    ("HE1 a chart at the cap with no subcharts is recorded", P + "helm.rs", "        if has_subcharts {", "        if has_subcharts || true {", A),
    ("M1 maven's depth cap is unreadable", P + "maven.rs", L + "lost(crate::scan_fs::walk_registry::ReaderId::MAVEN, std::path::Path::new(outer_path_url), " + L + "Lost::Limit);\n        tracing::warn!(\n            outer = %outer_path_url,\n            depth = depth,", L + "unreadable(crate::scan_fs::walk_registry::ReaderId::MAVEN, std::path::Path::new(outer_path_url));\n        tracing::warn!(\n            outer = %outer_path_url,\n            depth = depth,", A),
    ("M2 a nested archive that is not a zip", P + "maven.rs", "        " + L + "unreadable(crate::scan_fs::walk_registry::ReaderId::MAVEN, std::path::Path::new(outer_path_url));", "        let _ = outer_path_url;", A),
]
