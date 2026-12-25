"""Spec 2008's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks). Decision points only."""
P = "waybill-cli/src/scan_fs/package_db/"
L = "crate::scan_fs::catalog::losses::"
GS = "crate::scan_fs::walk_registry::ReaderId::GIT_SUBMODULE"
LY = "crate::scan_fs::walk_registry::ReaderId::YOCTO_LAYERS"
MY = "crate::scan_fs::walk_registry::ReaderId::YOCTO_MANIFEST"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/^installed_reader_losses::/) | test(/losses::/) | test(/s2007_attach|s2005_attach/) | test(/^binary_hashes_version_files::/)"]
M = [
    # git-submodule
    ("G1 a section with no path is not recorded", P + "git_submodule/gitmodules.rs",
     f"            {L}unreadable({GS}, declared_in);\n            return;\n        }};", "            return;\n        };", A),
    ("G2 an unsafe path is not recorded", P + "git_submodule/gitmodules.rs",
     f"            {L}form_not_read({GS}, &format!(\"submodule \\\"{{name}}\\\"\"), declared_in);\n", "", A),
    ("G3 an unreadable .gitmodules is not recorded", P + "git_submodule/mod.rs",
     f"            {L}unreadable({GS}, file);\n", "", A),
    ("G4 a gitlink with no PURL is not recorded", P + "git_submodule/mod.rs",
     f"                    {L}unnamed({GS}, &path.to_string_lossy(), &d.declared_in);\n", "", A),
    # installed-lib
    ("I1 an unread version is not recorded", P + "installed_lib/resolve.rs",
     f"            losses::form_not_read(ReaderId::INSTALLED_LIB, &record.name, &record.path);\n", "", A),
    ("I2 a malformed file is not recorded", P + "installed_lib/resolve.rs",
     "            losses::lost(ReaderId::INSTALLED_LIB, &record.path, why);\n", "", A),
    ("I3 an oversize file is unreadable-entry, not limit-reached", P + "installed_lib/resolve.rs",
     "let why = if over { losses::Lost::Limit } else { losses::Lost::Unreadable };",
     "let why = if over { losses::Lost::Unreadable } else { losses::Lost::Unreadable };", A),
    ("I4 an unrecognised location is recorded", P + "installed_lib/resolve.rs",
     "        SkipReason::OwnedByOsPackage | SkipReason::UnrecognisedLocation => {}\n        SkipReason::UnresolvedVersion",
     "        SkipReason::OwnedByOsPackage => {}\n        SkipReason::UnrecognisedLocation | SkipReason::UnresolvedVersion", A),
    ("I5 the post-pass's C255 entries are dropped", "waybill-cli/src/scan_fs/mod.rs",
     "            cataloger_failures.extend(failures);\n", "            drop(failures);\n", A),
    ("I6 the post-pass's C341 items are dropped", "waybill-cli/src/scan_fs/mod.rs",
     "            if !unnamed.is_empty() {\n                let mut items",
     "            if false && !unnamed.is_empty() {\n                let mut items", A),
    ("I7 the post-pass runs with no sink", "waybill-cli/src/scan_fs/joined_entry_passes.rs",
     "        s.installed_lib_losses = losses;\n", "        drop(losses);\n", A),
    # ipk
    ("P1 an archive not read is not recorded", P + "ipk_file.rs",
     "                crate::scan_fs::catalog::losses::lost(ReaderId::IPK_FILE, path, why);\n", "", A),
    ("P2 an oversize control is unreadable-entry", P + "ipk_file.rs",
     "                    IpkParseError::ControlOversize { .. } => crate::scan_fs::catalog::losses::Lost::Limit,\n", "", A),
    # therock
    ("T1 an unreadable manifest is not recorded", P + "therock/mod.rs",
     f"            {L}unreadable(ReaderId::THEROCK, path);\n", "", A),
    ("T2 a pin that is not a commit is not recorded", P + "therock/mod.rs",
     f"            {L}form_not_read(ReaderId::THEROCK, &format!(\"{{}} {{}}\", s.submodule_name, s.pin_sha), path);\n", "", A),
    ("T3 a submodule with no PURL is not recorded", P + "therock/mod.rs",
     f"            {L}unnamed(ReaderId::THEROCK, &s.submodule_path, path);\n", "", A),
    ("T4 TheRock's commit is not recorded", P + "therock/mod.rs",
     f"        {L}form_not_read(ReaderId::THEROCK, &format!(\"the_rock_commit {{}}\", manifest.the_rock_commit), path);\n", "", A),
    # yocto
    ("Y1 an unreadable layer.conf is not recorded", P + "yocto/layer_conf.rs", f"            {L}unreadable({LY}, path);\n", "", A),
    ("Y2 an unreadable image manifest is not recorded", P + "yocto/manifest.rs", f"            {L}unreadable({MY}, path);\n", "", A),
    ("Y3 a short manifest line is not recorded", P + "yocto/manifest.rs", f"            {L}unreadable({MY}, Path::new(source_path));\n", "", A),
    ("Y4 a recipe name with ${ is not recorded", P + "yocto/recipe.rs",
     f"        {L}form_not_read({LY}, filename, path);\n        return None;", "        return None;", A),
    ("Y5 PV git without SRCREV is not recorded", P + "yocto/recipe.rs",
     f"                    {L}form_not_read({LY}, filename, path);\n                    return None;", "                    return None;", A),
    ("Y6 an unreadable recipe body is not recorded", P + "yocto/recipe_body.rs", f"        {L}unreadable({LY}, path);\n        return None;", "        return None;", A),
    ("Y7 an unreadable include beside the recipe is not recorded", P + "yocto/recipe_body.rs", f"            {L}unreadable({LY}, &candidate);\n", "", A),
    ("Y8 an unreadable include in an ancestor is not recorded", P + "yocto/recipe_body.rs", f"                    {L}unreadable({LY}, &try_path);\n", "", A),
    ("Y9 the include depth limit is not recorded", P + "yocto/recipe_body.rs", f"        {L}lost({LY}, path, {L}Lost::Limit);\n", "", A),
]
