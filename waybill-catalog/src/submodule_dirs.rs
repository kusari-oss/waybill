//! The directories of the git submodules a scan found. The git submodule
//! reader writes them; the CMake reader takes them as an input.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// Each emitted submodule's directory (canonical, absolute) mapped to its
/// PURL. Spec 1537 (research R3): the declared-requirements pass uses it to
/// find the project that owns a file under a submodule. Not a wire field.
pub type SubmoduleDirs = BTreeMap<PathBuf, String>;

/// The identifier of [`DIRS`], for a cataloger that declares it as an input.
pub const DIRS_ID: &str = "git-submodule-dirs";

/// Spec 1693: every emitted submodule's directory. The CMake reader takes
/// it as an input, and later passes of the scan read it. Internal: the
/// paths are absolute, so it is never serialised. Always returned, empty
/// when there is no submodule.
pub static DIRS: crate::facts::FactDecl<SubmoduleDirs> =
    crate::facts::FactDecl {
        id: DIRS_ID,
        rule: crate::facts::Rule::KeepFirst,
        to_json: None,
    };
