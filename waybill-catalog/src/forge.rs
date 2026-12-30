//! Forge host to PURL type, shared by the Yocto and git-submodule readers
//! (spec 1530 research R9) so one repository has one PURL type across readers.

/// The PURL type for a forge host, or `None` for any other host.
///
/// `github` and `bitbucket` have purl-spec type definitions; `gitlab` and
/// `codeberg` do not (checked 2026-11-15, spec 1530 research R16) and are
/// kept for consistency with the readers that already emit them.
pub fn forge_type(host: &str) -> Option<&'static str> {
    match host {
        "github.com" => Some("github"),
        "gitlab.com" => Some("gitlab"),
        "bitbucket.org" => Some("bitbucket"),
        "codeberg.org" => Some("codeberg"),
        _ => None,
    }
}

/// Whether a forge PURL type's purl-spec definition requires its namespace
/// and name to be lowercased (spec 1530 FR-004, research R16). The same
/// rule as `nix/identity.rs`, which records the definitions' wording.
pub fn lowercases_owner_and_name(purl_type: &str) -> bool {
    matches!(purl_type, "github" | "bitbucket")
}

/// `(host, owner, repo)` for a URL whose path is exactly `<owner>/<repo>`,
/// in `scheme://[user@]host[:port]/owner/repo[.git]` or scp form
/// `[user@]host:owner/repo[.git]`.
pub fn host_owner_repo(url: &str) -> Option<(String, String, String)> {
    let (host, path) = if let Some((_, rest)) = url.split_once("://") {
        let rest = rest.rsplit_once('@').map(|(_, h)| h).unwrap_or(rest);
        let (hostport, path) = rest.split_once('/')?;
        (hostport.split(':').next()?.to_string(), path.to_string())
    } else {
        // scp form: no `://`, and a `:` before the first `/`.
        let colon = url.find(':')?;
        if url[..colon].contains('/') {
            return None;
        }
        let hostpart = &url[..colon];
        let host = hostpart.rsplit_once('@').map(|(_, h)| h).unwrap_or(hostpart);
        (host.to_string(), url[colon + 1..].to_string())
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut segs = path.split('/').filter(|s| !s.is_empty());
    let (owner, repo) = (segs.next()?, segs.next()?);
    if segs.next().is_some() || host.is_empty() {
        return None;
    }
    Some((host, owner.to_string(), repo.to_string()))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1530_forge_hosts() {
        assert_eq!(forge_type("github.com"), Some("github"));
        assert_eq!(forge_type("gitlab.com"), Some("gitlab"));
        assert_eq!(forge_type("bitbucket.org"), Some("bitbucket"));
        assert_eq!(forge_type("codeberg.org"), Some("codeberg"));
        assert_eq!(forge_type("example.invalid"), None);
        assert_eq!(forge_type("GitHub.com"), None, "hosts are matched as written; callers lowercase them");
    }

    #[test]
    fn s1530_casing_rule_follows_the_type_definitions() {
        assert!(lowercases_owner_and_name("github"));
        assert!(lowercases_owner_and_name("bitbucket"));
        assert!(!lowercases_owner_and_name("gitlab"));
        assert!(!lowercases_owner_and_name("codeberg"));
    }
}
