"""Spec 1998's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
N = "waybill-cli/src/scan_fs/package_db/npm/mod.rs"
W = "waybill-cli/src/scan_fs/package_db/npm/walk.rs"
C = "waybill-cli/src/scan_fs/catalog/mod.rs"
F = "waybill-cli/src/scan_fs/catalog/failures.rs"
A = ["-E", "binary(npm_truth_ii) | binary(cataloger_errors) | binary(file_owners) | binary(root_when_reader_lost) | binary(post_move_reader_fixes) | binary(cataloger_reachability) | test(/npm::/) | test(/catalog::/)"]
M = [
    ("K1 lockfile-not-read is a failure, not a known gap", F,
     "Reason::UnsupportedDatabaseFormat | Reason::LockfileNotRead => Loss::KnownGap,\n            Reason::UndeclaredFact |",
     "Reason::UnsupportedDatabaseFormat => Loss::KnownGap,\n            Reason::LockfileNotRead | Reason::UndeclaredFact |", A),
    ("K2 the wire string changes", C,
     'Reason::LockfileNotRead => "lockfile-not-read",', 'Reason::LockfileNotRead => "lockfile-unread",', A),
    ("F1 a passed-over lockfile is not recorded", N,
     "output = output.with_known_gap(KnownGap::LOCKFILE_NOT_READ, path);", "let _ = path;", A),
    ("P1 the lockfile read is recorded too", N,
     "if name != read_lock && path.is_file()", "if path.is_file()", A),
    ("P2 a v1 lockfile is also passed over", N,
     "&& path.is_file() && !skipped_v1.contains(&path) {", "&& path.is_file() {", A),
    ("P3 lockfiles are recorded with none read", N,
     "if let Some(read_lock) = read_lock {\n            for name in", "{\n            let read_lock = read_lock.unwrap_or(\"\");\n            for name in", A),
    ("P4 package-lock.json is not marked read", N,
     'read_lock = Some("package-lock.json");', "", A),
    ("R1 every project is a member", N,
     "let member = matches!(role, workspace_members::ProjectRole::Member { .. });", "let member = true;", A),
    ("R2 the reason ignores the role", W,
     'if member { "workspace member; no lockfile-resolved version" } else', 'if true { "workspace member; no lockfile-resolved version" } else', A),
    ("V1 an alias stays versionless", W,
     "&a.aliased_version,", '"^0",', A),
]
