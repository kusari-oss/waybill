// The version rule's pure part (spec 1691), shared by `build.rs` and
// `tests/version_development.rs` so the rule that is tested is the rule
// that runs. No I/O here: `build.rs` asks git and passes the answers in.
#![allow(dead_code)]

/// What git said about the workspace, when the workspace is its own
/// repository.
pub struct GitState {
    /// Every tag at `HEAD`, as git prints them.
    pub tags_at_head: Vec<String>,
    /// No tracked file differs from `HEAD`.
    pub clean: bool,
}

/// The version a build reports when `WAYBILL_VERSION` is unset.
///
/// - No git metadata of its own: the manifest's version (a source archive
///   is the release it was made from).
/// - `HEAD` exactly at a clean `v<version>` tag: that version. A stable
///   tag that differs from the manifest is an error naming both.
/// - Anything else: the next patch after the manifest's, with `-dev`.
///   SemVer orders `X.Y.Z-dev` *before* `X.Y.Z`, so the suffix goes on the
///   next patch, never on the released version.
pub fn decide(manifest: &str, git: Option<&GitState>) -> Result<String, String> {
    let Some(git) = git else {
        return Ok(manifest.to_string());
    };
    if git.clean {
        if let Some(v) = choose_tag(&git.tags_at_head, manifest)? {
            return Ok(v);
        }
    }
    next_dev(manifest)
}

/// `X.Y.Z[-pre][+build]` → `X.Y.(Z+1)-dev`.
pub fn next_dev(manifest: &str) -> Result<String, String> {
    let core = manifest.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<&str> = core.split('.').collect();
    let nums: Option<Vec<u64>> = parts.iter().map(|p| p.parse::<u64>().ok()).collect();
    match nums.as_deref() {
        Some([major, minor, patch]) => Ok(format!("{major}.{minor}.{}-dev", patch + 1)),
        _ => Err(format!("the manifest version {manifest:?} is not X.Y.Z")),
    }
}

/// The version of the release tag at `HEAD`, if there is one.
///
/// Only `v<SemVer>` tags count. `v<manifest>` wins; then a stable tag;
/// then a pre-release (a nightly). A stable tag that is not the
/// manifest's version is an error: the tag and the manifest disagree
/// about what is being released.
pub fn choose_tag(tags: &[String], manifest: &str) -> Result<Option<String>, String> {
    let mut versions: Vec<&str> = tags
        .iter()
        .filter_map(|t| t.trim().strip_prefix('v'))
        .filter(|v| is_valid_semver(v))
        .collect();
    versions.sort_unstable();
    if versions.contains(&manifest) {
        return Ok(Some(manifest.to_string()));
    }
    if let Some(stable) = versions.iter().find(|v| !v.contains('-')) {
        return Err(format!(
            "HEAD is at the release tag v{stable}, but Cargo.toml's version is {manifest}. \
             A release tag must be on a commit whose Cargo.toml states that version."
        ));
    }
    Ok(versions.last().map(|v| v.to_string()))
}

/// Minimal SemVer validator matching the subset waybill emits: an
/// `X.Y.Z` core (no leading zeros) with optional `-<pre>` and `+<build>`
/// segments of dot-separated `[0-9A-Za-z-]+` identifiers.
pub fn is_valid_semver(s: &str) -> bool {
    let (main_and_pre, build) = match s.find('+') {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    let (core, pre) = match main_and_pre.find('-') {
        Some(i) => (&main_and_pre[..i], Some(&main_and_pre[i + 1..])),
        None => (main_and_pre, None),
    };
    let core_parts: Vec<&str> = core.split('.').collect();
    if core_parts.len() != 3 || !core_parts.iter().all(|p| is_valid_semver_numeric(p)) {
        return false;
    }
    pre.is_none_or(is_valid_semver_identifier_list) && build.is_none_or(is_valid_semver_identifier_list)
}

fn is_valid_semver_numeric(s: &str) -> bool {
    !s.is_empty() && !(s.len() > 1 && s.starts_with('0')) && s.chars().all(|c| c.is_ascii_digit())
}

fn is_valid_semver_identifier_list(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}
