"""Spec 2009's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks). Decision points only."""
P = "waybill-cli/src/scan_fs/package_db/"
L = "crate::scan_fs::catalog::losses::"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/^last_reader_losses::/) | test(/^scala::/) | test(/losses::/) | test(/s2007_attach|s2005_attach/)"]
M = [
    ("S1 a lock entry with no PURL is not recorded", P + "scala.rs",
     f"                {L}unnamed(crate::scan_fs::walk_registry::ReaderId::SCALA, &format!(\"{{}}:{{}}:{{}}\", entry.org, entry.name, entry.version), lock);\n", "", A),
    ("S2 a declared dependency with no PURL is not recorded", P + "scala.rs",
     f"            {L}unnamed(crate::scan_fs::walk_registry::ReaderId::SCALA, &format!(\"{{}}:{{}}:{{}}\", dep.group, dep.artifact, dep.version), &dep.declared_in);\n", "", A),
    ("S3 build.sbt's declarations carry no file", P + "scala.rs",
     "                for d in &mut deps {\n                    d.declared_in = path.clone();\n                }\n", "", A),
    ("S4 Dependencies.scala's declarations carry no file", P + "scala.rs",
     "            for d in &mut extracted {\n                d.declared_in = path.clone();\n            }\n", "", A),
    ("C1 cmake's package-search read failure is not recorded", P + "cmake.rs",
     f"                {L}unreadable(crate::scan_fs::walk_registry::ReaderId::CMAKE, path);\n", "", A),
    ("C2 the fetch pass's read failure is not recorded", P + "cmake/fetches.rs",
     f"            // Spec 2009 (#2181): counted in C231, and recorded.\n            {L}unreadable(crate::scan_fs::walk_registry::ReaderId::CMAKE, path);\n", "", A),
    ("C3 a file ending inside a command is not recorded", P + "cmake/fetches.rs",
     f"            // Spec 2009 (#2181, D2): the open command is not read.\n            {L}unreadable(crate::scan_fs::walk_registry::ReaderId::CMAKE, path);\n", "", A),
    ("O1 an unnamed stanza is not recorded", P + "opkg.rs",
     f"        {L}unreadable(crate::scan_fs::walk_registry::ReaderId::OPKG, Path::new(source_path));\n", "", A),
    ("O2 an absent Package: is dropped silently again", P + "opkg.rs",
     "    let name = stanza.name().unwrap_or_default().to_string();", "    let name = stanza.name()?.to_string();", A),
]
