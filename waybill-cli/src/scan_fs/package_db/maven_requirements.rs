//! Spec 1985 (R5, #1776): a parent POM or imported BOM that is absent from the
//! scanned tree, resolved online through deps.dev's `:requirements`.
//!
//! deps.dev answers with the POM's effective `dependencyManagement`, already
//! flattened through its parent chain and imported BOMs (measured:
//! `specs/1985-maven-resolution-rules/measurements/parent-probe.sh`), so one
//! request per absent POM is enough. It is asked only when the scan says so
//! (`LOOKUP_ENV`, set by `sbom scan` unless `--offline` or `--no-deps-dev`):
//! nothing else that runs the Maven reader reaches the network.
//!
//! The request is a blocking `reqwest` call on its own OS thread, as the Go
//! proxy fetch and the Hackage lookup make theirs: the scan runs on a runtime
//! worker thread, where a blocking client may not be created or dropped.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// Set by `sbom scan` when the lookup may run (online, deps.dev not turned off).
pub(crate) const LOOKUP_ENV: &str = "WAYBILL_MAVEN_PARENT_LOOKUP";
/// A test seam: the deps.dev v3 base URL, set on the spawned command.
pub(crate) const BASE_URL_ENV: &str = "WAYBILL_DEPS_DEV_URL";
const DEFAULT_BASE_URL: &str = "https://api.deps.dev/v3";
const TIMEOUT: Duration = Duration::from_secs(5);

/// The parts of a `:requirements` answer the effective POM uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RequirementsAnswer {
    /// `(group, artifact) → (version, scope)`, from `dependencyManagement`
    /// entries with a name and a version; an `import` entry is a BOM, not a
    /// managed dependency.
    pub managed: Vec<((String, String), String, Option<String>)>,
    /// The POM's own `properties`.
    pub properties: Vec<(String, String)>,
}

/// What a lookup gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    Answer(RequirementsAnswer),
    /// The lookup is off (`--offline`, `--no-deps-dev`, or not a scan).
    NotAsked,
    /// 404: deps.dev does not know the POM.
    Unknown,
    /// Any other status or error, or the lookup tripped on an earlier one.
    Failed,
}

#[derive(Debug, Default)]
struct State {
    memo: HashMap<(String, String, String), Lookup>,
    /// The first failure turns the lookup off for the rest of the scan.
    tripped: bool,
    /// Absent POMs left unresolved by a failure.
    failures: usize,
}

/// The online fallback, one per scan.
#[derive(Debug, Default)]
pub(crate) struct ParentLookup {
    enabled: bool,
    base_url: String,
    state: Mutex<State>,
}

impl ParentLookup {
    /// From the environment the scan set.
    pub(crate) fn from_env() -> Self {
        let enabled = std::env::var(LOOKUP_ENV).is_ok_and(|v| !v.is_empty());
        let base_url = std::env::var(BASE_URL_ENV)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        Self { enabled, base_url, state: Mutex::new(State::default()) }
    }

    /// The managed versions of `group:artifact:version`, once per scan.
    pub(crate) fn lookup(&self, group: &str, artifact: &str, version: &str) -> Lookup {
        if !self.enabled {
            return Lookup::NotAsked;
        }
        let key = (group.to_string(), artifact.to_string(), version.to_string());
        let Ok(mut state) = self.state.lock() else {
            return Lookup::Failed;
        };
        if let Some(known) = state.memo.get(&key) {
            return known.clone();
        }
        let result = if state.tripped {
            Lookup::Failed
        } else {
            match fetch(&requirements_url(&self.base_url, group, artifact, version)) {
                Ok(Some(body)) => Lookup::Answer(parse_requirements(&body)),
                Ok(None) => Lookup::Unknown,
                Err(e) => {
                    tracing::debug!(group, artifact, version, error = %e, "maven: deps.dev parent lookup failed; not asking again");
                    state.tripped = true;
                    Lookup::Failed
                }
            }
        };
        if result == Lookup::Failed {
            state.failures += 1;
        }
        state.memo.insert(key, result.clone());
        result
    }

    /// Absent POMs left unresolved by a failed lookup.
    pub(crate) fn failures(&self) -> usize {
        self.state.lock().map(|s| s.failures).unwrap_or(0)
    }
}

/// `{base}/systems/maven/packages/{group}%3A{artifact}/versions/{version}:requirements`.
pub(crate) fn requirements_url(base: &str, group: &str, artifact: &str, version: &str) -> String {
    let enc = |s: &str| s.replace('%', "%25").replace('/', "%2F").replace(' ', "%20").replace(':', "%3A").replace('@', "%40");
    format!(
        "{}/systems/maven/packages/{}%3A{}/versions/{}:requirements",
        base.trim_end_matches('/'),
        enc(group),
        enc(artifact),
        enc(version)
    )
}

/// The managed dependencies and properties of a `:requirements` answer.
pub(crate) fn parse_requirements(body: &serde_json::Value) -> RequirementsAnswer {
    let maven = &body["maven"];
    let mut managed = Vec::new();
    for entry in maven["dependencyManagement"].as_array().into_iter().flatten() {
        let name = entry["resolvedName"].as_str().unwrap_or_default();
        let version = entry["resolvedVersion"].as_str().unwrap_or_default();
        let scope = entry["resolvedScope"].as_str().unwrap_or_default();
        let Some((group, artifact)) = name.split_once(':') else {
            continue;
        };
        if version.is_empty() || scope == "import" {
            continue;
        }
        managed.push((
            (group.to_string(), artifact.to_string()),
            version.to_string(),
            (!scope.is_empty()).then(|| scope.to_string()),
        ));
    }
    let properties = maven["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["name"].as_str()?.to_string(), p["value"].as_str()?.to_string())))
        .collect();
    RequirementsAnswer { managed, properties }
}

/// `Ok(Some(body))` for an answer, `Ok(None)` for a 404, `Err` otherwise.
fn fetch(url: &str) -> Result<Option<serde_json::Value>, String> {
    let url = url.to_string();
    std::thread::spawn(move || -> Result<Option<serde_json::Value>, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .user_agent(concat!("waybill/", env!("CARGO_PKG_VERSION"), " (+maven-parent-lookup)"))
            .build()
            .map_err(|e| e.to_string())?;
        let response = client.get(&url).send().map_err(|e| e.to_string())?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }
        response.json::<serde_json::Value>().map(Some).map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "the lookup thread panicked".to_string())?
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn answer() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../tests/fixtures/maven_resolution_rules/deps-dev/starter-parent-4.0.10.json"
        ))
        .unwrap()
    }

    /// Spec 1985 (R5): managed versions and scopes, imports excluded.
    #[test]
    fn spec1985_requirements_give_managed_versions_and_scopes() {
        let a = parse_requirements(&answer());
        let get = |g: &str, art: &str| a.managed.iter().find(|(k, _, _)| k.0 == g && k.1 == art).map(|(_, v, s)| (v.clone(), s.clone()));
        assert_eq!(get("org.springframework.boot", "spring-boot-starter-webmvc"), Some(("4.0.10".into(), None)));
        assert_eq!(get("org.springframework.boot", "spring-boot-starter-webmvc-test"), Some(("4.0.10".into(), None)));
        assert_eq!(
            get("org.infinispan", "infinispan-component-annotations"),
            Some(("15.2.6.Final".into(), Some("provided".into())))
        );
        assert_eq!(get("org.apache.activemq", "activemq-bom"), None, "an import is a BOM, not a managed dependency");
        assert!(a.properties.contains(&("java.version".into(), "17".into())));
    }

    #[test]
    fn spec1985_the_url_encodes_group_and_artifact() {
        assert_eq!(
            requirements_url("https://api.deps.dev/v3/", "org.example", "parent", "1.0"),
            "https://api.deps.dev/v3/systems/maven/packages/org.example%3Aparent/versions/1.0:requirements"
        );
    }

    #[test]
    fn spec1985_an_unset_lookup_asks_nothing() {
        let off = ParentLookup { enabled: false, base_url: "http://127.0.0.1:1".into(), state: Mutex::new(State::default()) };
        assert_eq!(off.lookup("g", "a", "1"), Lookup::NotAsked);
        assert_eq!(off.failures(), 0);
    }

    /// A failure trips the lookup: the next absent POM is not asked (a
    /// closed port fails at once).
    #[test]
    fn spec1985_the_first_failure_trips_the_lookup() {
        let l = ParentLookup { enabled: true, base_url: "http://127.0.0.1:1".into(), state: Mutex::new(State::default()) };
        assert_eq!(l.lookup("g", "a", "1"), Lookup::Failed);
        assert_eq!(l.lookup("g", "b", "1"), Lookup::Failed);
        assert_eq!(l.failures(), 2);
        assert!(l.state.lock().unwrap().tripped);
    }
}
