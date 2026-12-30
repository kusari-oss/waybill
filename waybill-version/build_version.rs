// The version rule's pure part (spec 1691), shared by `build.rs` and
// `tests/version_development.rs` so the rule that is tested is the rule
// that runs. No I/O here: `build.rs` looks for the checkout and passes the
// answer in.
#![allow(dead_code)]

/// The version a build reports when `WAYBILL_VERSION` is unset.
///
/// - Not a git checkout of its own (a source archive): the manifest's
///   version. A source archive is the release it was made from.
/// - A git checkout: the next patch after the manifest's, with `-dev`.
///   SemVer orders `X.Y.Z-dev` *before* `X.Y.Z`, so the suffix goes on the
///   next patch, never on the released version.
///
/// Nothing here depends on which commit is checked out, on tags, or on
/// whether the tree is clean. A build script cannot track those: cargo
/// re-runs it only when a watched file changes, so an answer read from
/// them goes stale. A release is named by the workflow that builds it
/// (`WAYBILL_VERSION`), never inferred.
pub fn decide(manifest: &str, git_checkout: bool) -> Result<String, String> {
    if git_checkout {
        next_dev(manifest)
    } else {
        Ok(manifest.to_string())
    }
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
