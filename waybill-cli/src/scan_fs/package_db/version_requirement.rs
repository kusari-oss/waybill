//! Spec 1984 (#2091): whether a declared version requirement names one
//! version. A range, a dynamic version, a branch or a placeholder is not a
//! version, so it never becomes a package URL's version.

/// The requirement grammars of the readers that write a declared version into
/// a package URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grammar {
    Composer,
    CocoaPods,
    Hex,
    /// `pom.xml`, Gradle (both DSLs) and sbt: Maven's version syntax.
    Maven,
    Nuget,
    Pub,
    Helm,
    /// Spec 1992 (#2111): a `package.json` dependency. npm reads a partial
    /// version as a range (`1.4` is `1.4.x`), so only a full SemVer version is
    /// exact (research R1).
    Npm,
}

/// The version `raw` names, with any exact operator removed, or `None` when
/// it names no single version (research R1).
///
/// "Not exact" is decided by what a range looks like, never by what a version
/// looks like: Maven's `r09` is a version (analyze I2). After the grammar's
/// exact operator is removed, a requirement is no version when it is empty or
/// `unspecified`; holds whitespace or one of `^ ~ < > = * | , ( ) [ ] ! @`; has
/// a dot-separated segment `x`, `X`, `*` or `+` (`1.+`; a `+` inside a segment
/// is build metadata, `1.2.3+build.5`); or is one of the grammar's dynamic
/// keywords or branches.
pub(crate) fn exact(grammar: Grammar, raw: &str) -> Option<String> {
    let v = strip_exact_operator(grammar, raw.trim())?;
    is_version(grammar, v).then(|| v.to_string())
}

/// `raw` without its grammar's exact operator: composer `=`/`==` and a
/// stability flag (`1.0.0@dev`), cocoapods and helm `=`, hex `==`, Maven and
/// NuGet `[v]`, Gradle's strict `v!!`.
fn strip_exact_operator(grammar: Grammar, raw: &str) -> Option<&str> {
    let v = match grammar {
        Grammar::Composer => {
            let v = raw.strip_prefix("==").or_else(|| raw.strip_prefix('=')).unwrap_or(raw).trim();
            match v.split_once('@') {
                Some((version, flag)) if !flag.is_empty() && flag.chars().all(|c| c.is_ascii_alphabetic()) => version,
                _ => v,
            }
        }
        Grammar::CocoaPods | Grammar::Helm => raw.strip_prefix('=').unwrap_or(raw),
        // npm's semver `clean`: one leading `=` or `v`.
        Grammar::Npm => raw.strip_prefix('=').or_else(|| raw.strip_prefix('v')).unwrap_or(raw),
        Grammar::Hex => raw.strip_prefix("==").unwrap_or(raw),
        Grammar::Maven | Grammar::Nuget => {
            let v = raw.strip_suffix("!!").filter(|_| grammar == Grammar::Maven).unwrap_or(raw);
            match v.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                Some(inner) if !inner.contains(',') => inner,
                _ => v,
            }
        }
        Grammar::Pub => raw,
    };
    Some(v.trim())
}

fn is_version(grammar: Grammar, v: &str) -> bool {
    const RANGE_CHARS: &[char] = &['^', '~', '<', '>', '=', '*', '|', ',', '(', ')', '[', ']', '!', '@'];
    if v.is_empty() || v == "unspecified" || v.chars().any(|c| c.is_whitespace() || RANGE_CHARS.contains(&c)) {
        return false;
    }
    if v.split('.').any(|s| matches!(s, "x" | "X" | "*" | "+")) {
        return false;
    }
    match grammar {
        Grammar::Composer => !v.starts_with("dev-") && !v.ends_with("-dev"),
        Grammar::Maven => !v.starts_with("latest.") && v != "RELEASE" && v != "LATEST",
        Grammar::Pub => v != "any",
        // A chart's version is a full SemVer 2 version: `1.2` names none as
        // written, whatever Helm's constraint library reads it as (R1).
        Grammar::Helm => {
            let core = v.split(['-', '+']).next().unwrap_or(v);
            core.split('.').count() >= 3
        }
        Grammar::Npm => is_full_semver(v),
        Grammar::CocoaPods | Grammar::Hex | Grammar::Nuget => true,
    }
}

/// `MAJOR.MINOR.PATCH`, numeric, then an optional `-prerelease` and `+build`
/// of SemVer's identifier characters.
fn is_full_semver(v: &str) -> bool {
    let (rest, build) = match v.split_once('+') {
        Some((r, b)) => (r, Some(b)),
        None => (v, None),
    };
    let (core, pre) = match rest.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (rest, None),
    };
    let ident = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && pre.is_none_or(ident)
        && build.is_none_or(ident)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::Grammar::{CocoaPods, Composer, Helm, Hex, Maven, Npm, Nuget, Pub};
    use super::*;

    /// Spec 1984 (A1, I1, I2): exact requirements, and the version each names.
    #[test]
    fn spec1984_exact_requirements() {
        let cases = [
            (Composer, "1.4.0", "1.4.0"),
            (Composer, "v1.4.0", "v1.4.0"),
            (Composer, "=1.4.0", "1.4.0"),
            (Composer, "==1.4.0", "1.4.0"),
            (Composer, "1.0.0@dev", "1.0.0"),
            (CocoaPods, "1.4.0", "1.4.0"),
            (CocoaPods, "= 1.4.0", "1.4.0"),
            (Hex, "1.4.0", "1.4.0"),
            (Hex, "== 1.4.0", "1.4.0"),
            (Maven, "1.4.0", "1.4.0"),
            (Maven, "[1.4.0]", "1.4.0"),
            (Maven, "1.4.0!!", "1.4.0"),
            (Maven, "r09", "r09"),
            (Maven, "1.0.0.Final", "1.0.0.Final"),
            (Maven, "1.0.0-beta.1", "1.0.0-beta.1"),
            (Nuget, "1.4.0", "1.4.0"),
            (Nuget, "[1.4.0]", "1.4.0"),
            (Pub, "1.4.0", "1.4.0"),
            (Pub, "1.2.3+build.5", "1.2.3+build.5"),
            (Helm, "1.4.0", "1.4.0"),
            (Helm, "=1.4.0", "1.4.0"),
            (Helm, "1.2.3+build.5", "1.2.3+build.5"),
            (Maven, "13.8+deb13u6", "13.8+deb13u6"),
        ];
        for (grammar, raw, want) in cases {
            assert_eq!(exact(grammar, raw).as_deref(), Some(want), "{grammar:?} {raw:?}");
        }
    }

    /// Spec 1984 (FR-001, FR-003, FR-012, A2): requirements that name no single
    /// version.
    #[test]
    fn spec1984_requirements_that_are_no_version() {
        let cases = [
            (Composer, "^1.2"),
            (Composer, "~1.2"),
            (Composer, ">=2.0 <3.0"),
            (Composer, "1.*"),
            (Composer, "*"),
            (Composer, "1.x"),
            (Composer, "dev-main"),
            (Composer, "1.x-dev"),
            (Composer, "^1.0 || ^2.0"),
            // A hyphen range: whitespace is its only range mark (T029, R06).
            (Composer, "1.0 - 2.0"),
            (CocoaPods, "~> 1.2"),
            (CocoaPods, ">= 2.0"),
            (CocoaPods, ""),
            (Hex, "~> 1.2"),
            (Hex, ">= 2.0.0 and < 3.0.0"),
            (Maven, "[1.0,2.0)"),
            (Maven, "(,2.0]"),
            (Maven, "1.+"),
            (Maven, "+"),
            (Maven, "latest.release"),
            (Maven, "latest.integration"),
            (Maven, "RELEASE"),
            (Maven, "LATEST"),
            (Nuget, "[1.0,2.0)"),
            (Nuget, "1.*"),
            (Pub, "^1.2.0"),
            (Pub, ">=2.0.0 <3.0.0"),
            (Pub, "any"),
            (Pub, "unspecified"),
            (Pub, ""),
            (Helm, "^1.2.0"),
            (Helm, "1.2"),
            (Helm, "1.2.x"),
            (Helm, "1.2.3 - 1.4.5"),
        ];
        for (grammar, raw) in cases {
            assert_eq!(exact(grammar, raw), None, "{grammar:?} {raw:?}");
        }
    }

    /// Spec 1992 (research R1): npm's exact versions, and the version each names.
    #[test]
    fn s1992_npm_exact_versions() {
        let cases = [
            ("1.4.0", "1.4.0"),
            ("=1.4.0", "1.4.0"),
            ("v1.4.0", "1.4.0"),
            (" 1.4.0 ", "1.4.0"),
            ("1.4.0-beta.1", "1.4.0-beta.1"),
            ("1.4.0+build.5", "1.4.0+build.5"),
            ("1.4.0-rc-1+sha.0a1", "1.4.0-rc-1+sha.0a1"),
            ("10.20.30", "10.20.30"),
        ];
        for (raw, want) in cases {
            assert_eq!(exact(Npm, raw).as_deref(), Some(want), "{raw:?}");
        }
    }

    /// Spec 1992 (research R1): npm requirements that name no single version.
    /// A partial version is a range to npm.
    #[test]
    fn s1992_npm_requirements_that_are_no_version() {
        let cases = [
            "1.4", "1", "^1.4.0", "~1.4.0", ">=1.4.0", "1.4.x", "1.x", "*", "x", "latest", "next",
            "1.0.0 - 2.0.0", "1.0.0 || 2.0.0", "file:../x", "git+https://example.invalid/x.git",
            "user/repo", "npm:y@1.0.0", "workspace:*", "link:../x", "", "==1.4.0", "vv1.4.0", "=v1.4.0",
            "1.4.0-", "1.4.0+", "1.4.0-beta_1", "01.4.0a",
        ];
        for raw in cases {
            assert_eq!(exact(Npm, raw), None, "{raw:?}");
        }
    }
}
