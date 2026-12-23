use std::collections::HashMap;
use std::sync::Mutex;

use tracing::{debug, info, warn};

use waybill_common::resolution::{DepsDevMatch, Relationship, ResolvedComponent};
use waybill_common::types::license::SpdxExpression;

use super::deps_dev_client::{DepsDevClient, VersionInfo};
use waybill_common::resolution::{normalize_external_references, ExternalReference};

/// Milestone 776 (FR-014b) — enrichment links that produced no
/// reference, split by reason.
///
/// Kept separate rather than summed: the two numbers call for
/// opposite responses. `unmapped_label` rising means the upstream
/// vocabulary moved and waybill should consider mapping a new label.
/// `malformed_url` rising means upstream data quality degraded and
/// waybill should not.
#[derive(Debug, Default, Clone, Copy)]
pub struct LinkMappingSkips {
    pub unmapped_label: usize,
    pub malformed_url: usize,
}
use super::degradation::{DegradationMode, DegradationRecord};
use super::deps_dev_graph::CONCURRENT_REQUESTS;
use super::progress::ProgressReporter;
use super::request_key::EnrichmentKey;
use super::deps_dev_outcome::{self, Outcome};
use std::time::Instant;
use std::sync::atomic::{AtomicUsize, Ordering};
use super::source::EnrichmentSource;

/// Spec 1979 (FR-003a): C343, the licence a source gave that was not
/// declared because it differs in meaning from the declared one.
pub(crate) const LICENCE_DISAGREEMENT_KEY: &str = "waybill:licence-disagreement";
/// C294, where a component's licences were read; spec 1979 (FR-003b) adds
/// `deps-dev` for a declared licence the lookup gave.
pub(crate) const LICENSE_SOURCE_KEY: &str = "waybill:license-source";
const DEPS_DEV_LICENCE_SOURCE: &str = "deps-dev";

/// One batch chunk's outcome: the per-key results in request order, and
/// the response's cache max-age. `None` when the chunk failed.
///
/// Milestone 1067 (FR-010): a slot is `None` when the response never
/// answered it, and `Some(None)` only when deps.dev echoed it without a
/// `version`. The two used to share one value, so an unanswered slot was
/// recorded and cached as an absence.
type ChunkResult = Option<(Vec<Option<Option<VersionInfo>>>, Option<u64>)>;

/// Milestone 1067 (#1058) — what one lookup learnt.
///
/// The fetch path used to return `Option<VersionInfo>`, which made
/// "deps.dev has no record" and "the request failed" the same value. The
/// outcome annotation needs them apart, and so does the cache: only an
/// answer may be persisted.
#[derive(Debug, Clone)]
pub(crate) enum LookupResult {
    Found(VersionInfo),
    /// deps.dev answered and holds no record: a 404, or a batch item
    /// echoed without `version`.
    Absent,
    /// Nothing was learnt: a transport error, or an unanswered batch slot
    /// whose per-key retry also failed.
    Failed,
    /// `--offline`, and neither cache held it.
    Unqueried,
}

impl LookupResult {
    fn from_answer(info: Option<VersionInfo>) -> Self {
        info.map_or(Self::Absent, Self::Found)
    }

    /// The disk-cache form, for an answer only.
    fn answer(&self) -> Option<Option<VersionInfo>> {
        match self {
            Self::Found(v) => Some(Some(v.clone())),
            Self::Absent => Some(None),
            Self::Failed | Self::Unqueried => None,
        }
    }
}

/// An enrichment source backed by the deps.dev v3 API.
///
/// Covers ecosystems deps.dev actually indexes (cargo, npm, pypi, go,
/// maven, nuget). Components with ecosystems outside that set (deb,
/// apk, generic, …) are skipped silently — no API call, no error.
///
/// Behaves as a strict enhancement layer: failures (404s, timeouts,
/// unparseable SPDX strings) are logged at `debug` / `warn` and the
/// component is left exactly as it was. Never fails the enclosing
/// scan.
pub struct DepsDevSource {
    client: DepsDevClient,
    offline: bool,
    /// In-memory cache keyed by (system, name, version), so a miss is not
    /// re-fetched for every duplicate component in a single scan. A
    /// failure is kept as `Failed`, never replayed as `Absent` (m1067).
    cache: Mutex<HashMap<(String, String, String), LookupResult>>,
    /// Spec 1991 (research R2): when each answer an offline scan took from
    /// the disk cache was fetched (Unix seconds), by the same key. Kept on
    /// the source, so the second pass, which the in-memory cache serves,
    /// records it too. Empty online.
    disk_fetched: Mutex<HashMap<(String, String, String), u64>>,
    /// Milestone 839 (FR-017a): transport failures, counted apart from
    /// genuine 404s. The fetch path collapses both into `None` so
    /// callers can treat them uniformly — which is exactly why a
    /// degraded scan is invisible today. This counter keeps the
    /// distinction the return type discards.
    transport_errors: AtomicUsize,
    /// Subset of `transport_errors` that were HTTP 429 (#845).
    throttle_errors: AtomicUsize,
    /// Milestone 839 (FR-002) — opt in to the bulk path. Off by
    /// default: `GetVersionBatch` is on deps.dev's `v3alpha` surface,
    /// documented as liable to change incompatibly.
    batch: bool,
    /// Milestone 839 (FR-017a) — batch chunks that failed and fell
    /// back to the per-component path. Speed degraded, coverage did
    /// not; recorded so a slower scan is explicable rather than
    /// mysterious.
    batch_fallbacks: AtomicUsize,
    /// Milestone 839 (FR-011) — survives across scans, unlike the
    /// in-memory cache above which dies with the process.
    disk: std::sync::Arc<super::deps_dev_disk_cache::DepsDevDiskCache>,
    /// Milestone 839 — coordinates that actually required a network
    /// lookup, i.e. neither cache could serve them. This is the
    /// quantity SC-005 is about; wall time alone cannot distinguish a
    /// cache that worked from a fast network.
    ///
    /// #877: incremented only when a request is issued, so `--offline`
    /// cannot report one. Cumulative across passes, like every counter
    /// here; [`enrich_components`] reports the per-pass delta.
    network_lookups: AtomicUsize,
    /// #877: coordinates served by the in-memory or disk cache.
    cache_hits: AtomicUsize,
    /// #877: coordinates neither cache could serve that `--offline`
    /// left unqueried.
    unqueried_offline: AtomicUsize,
}

/// #877 — which of the scan's two licence passes is running. The
/// post-graph pass (m842) re-visits every component; without a label
/// its summary line reads as an unexplained duplicate of the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnrichmentPass {
    Initial,
    PostGraph,
}

impl EnrichmentPass {
    fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::PostGraph => "post-graph",
        }
    }
}

/// #877 — one pass's lookups, as distinct from the source's cumulative
/// counters. `attempted = cache_hits + network_lookups +
/// unqueried_offline`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PassStats {
    pub attempted: usize,
    pub cache_hits: usize,
    pub network_lookups: usize,
    pub unqueried_offline: usize,
    /// Lookups deps.dev returned a record for, whether or not it added
    /// anything. Separate from `enriched`: a component whose lockfile
    /// already declared a licence matches without being enriched.
    pub matched: usize,
    /// Components that gained at least one licence.
    pub enriched: usize,
}

/// Issue #927 (m923) — FR-007b. The operator-facing message emitted once
/// when the batch circuit trips.
///
/// Named rather than inlined so the test asserts on the same string the
/// operator reads. An inlined literal and a test copy drift independently,
/// and the drift is invisible until someone is reading a scan log wondering
/// why it got slow.
pub(crate) const BATCH_TRIP_WARNING: &str = "deps.dev batch endpoint failed — \
     abandoning the batched path for the rest of this scan and falling back to \
     per-component requests. Enrichment content is unaffected; the scan will be \
     slower.";

/// Test-only sink for [`BATCH_TRIP_WARNING`] emissions.
///
/// A `tracing` subscriber cannot be used here: other tests in this binary
/// install global subscribers that preempt a thread-local `set_default`, so
/// the capture comes back empty depending on what else is running. Same
/// finding and same remedy as m774's summary-log test in
/// `scan_fs/package_db/golang/legacy.rs`.
#[cfg(test)]
#[allow(clippy::type_complexity)]
pub(crate) static BATCH_TRIP_SINK: std::sync::Mutex<Option<(String, Vec<String>)>> =
    std::sync::Mutex::new(None);

impl DepsDevSource {
    /// Create a new deps.dev enrichment source. When `offline` is true
    /// the source skips every API call (serves as a cheap no-op) —
    /// useful when the global `--offline` flag is set or tests want to
    /// exercise the enrichment path without hitting the network.
    pub fn new(client: DepsDevClient, offline: bool) -> Self {
        Self {
            client,
            offline,
            cache: Mutex::new(HashMap::new()),
            disk_fetched: Mutex::new(HashMap::new()),
            transport_errors: AtomicUsize::new(0),
            throttle_errors: AtomicUsize::new(0),
            batch: false,
            batch_fallbacks: AtomicUsize::new(0),
            // Default OFF. A constructor that reaches $HOME makes
            // every test that builds a source touch the developer's
            // real cache — shared mutable state across the whole
            // suite (Constitution VII). The caller that wants
            // persistence opts in via `with_disk_cache`, which is
            // exactly one site: the scan command.
            disk: super::deps_dev_disk_cache::DepsDevDiskCache::open(false, None),
            network_lookups: AtomicUsize::new(0),
            cache_hits: AtomicUsize::new(0),
            unqueried_offline: AtomicUsize::new(0),
        }
    }

    /// Milestone 839 (FR-002) — enable the bulk path for this source.
    /// Test-only: which enrichment path this source will take.
    ///
    /// Exists because the #927 default flip is otherwise unobservable — both
    /// paths emit the same document, so nothing in the output distinguishes
    /// them and a test that inspects bytes passes either way.
    #[cfg(test)]
    pub(crate) fn is_batched(&self) -> bool {
        self.batch
    }

    pub fn with_batch(mut self, batch: bool) -> Self {
        self.batch = batch;
        self
    }

    /// Milestone 839 (FR-011/FR-012b/FR-014) — configure the on-disk
    /// cache. `enabled = false` is `--enrich-no-cache`: every read
    /// misses and every write is dropped, with no call site needing to
    /// know.
    /// Milestone 1366 (#1365) — confirm that published packages exist at
    /// these coordinates.
    ///
    /// The nix closure tier names a component `urllib3 2.6.3` but cannot say
    /// which ecosystem that is, so it emits `pkg:generic` and no vulnerability
    /// feed can match it. Before claiming `pkg:pypi`, the closure asks here
    /// whether such a package is actually published — because a
    /// wrong-but-well-formed coordinate is worse than the generic one it would
    /// replace: generic is merely unmatchable, wrong matches the wrong thing.
    ///
    /// This is deliberately the **existing** resolution path and not a second
    /// client. Entering through [`Self::fetch_results`] inherits the in-memory
    /// cache, the disk cache at `~/.cache/waybill/deps-dev/`, the batch
    /// endpoint, the offline rule and the circuit breaker — so a confirmation
    /// and a later enrichment of the same coordinate share one cache entry,
    /// and nothing here can be configured to disagree with enrichment about
    /// how to reach the registry.
    ///
    /// The four [`LookupResult`] states are returned verbatim rather than
    /// collapsed to a boolean. `Absent` is an **answer** — the registry holds
    /// no such package — while `Failed` and `Unqueried` mean nothing was
    /// learnt, and the caller must treat those differently: the first declines
    /// a candidate, the second leaves it exactly as it was.
    pub(crate) async fn confirm(&self, keys: &[EnrichmentKey]) -> Vec<LookupResult> {
        if keys.is_empty() {
            return Vec::new();
        }
        let mut progress = super::progress::ProgressReporter::new(keys.len());
        self.fetch_results(keys, &mut progress).await
    }

    pub fn with_disk_cache(mut self, enabled: bool, override_max_age: Option<u64>) -> Self {
        self.disk = super::deps_dev_disk_cache::DepsDevDiskCache::open(enabled, override_max_age);
        self
    }

    /// Milestone 839 (FR-001) — resolve one chunk through the bulk
    /// endpoint, following pagination.
    ///
    /// Returns `None` on any failure, which the caller turns into a
    /// per-component fallback for that chunk (C-4.1). A chunk is 100
    /// keys, so a failure costs 100 lookups' worth of speed, not the
    /// scan (C-4.0 / FR-005c).
    async fn fetch_chunk_batched(
        client: &DepsDevClient,
        chunk: &[EnrichmentKey],
    ) -> ChunkResult {
        // Match by the echoed request, never by position (C-3.1).
        // The echo is uncanonicalized, and deps.dev normalises names
        // per ecosystem, so the index is built from what we SENT.
        //
        // Milestone 1067 (FR-010): one entry per distinct coordinate,
        // holding every position that asked for it, and each coordinate
        // sent once. A position-per-key map kept only the last duplicate,
        // and the earlier one was cached as absent.
        let mut index: HashMap<(String, String, String), Vec<usize>> = HashMap::new();
        let mut distinct: Vec<EnrichmentKey> = Vec::new();
        for (i, k) in chunk.iter().enumerate() {
            let slots = index
                .entry((k.system.to_uppercase(), k.name.clone(), k.version.clone()))
                .or_default();
            if slots.is_empty() {
                distinct.push(k.clone());
            }
            slots.push(i);
        }
        let mut out: Vec<Option<Option<VersionInfo>>> = vec![None; chunk.len()];
        let mut token: Option<String> = None;
        let mut max_age: Option<u64> = None;
        loop {
            let (page, page_max_age) = match client.get_version_batch(&distinct, token.clone()).await {
                Ok(p) => p,
                Err(e) => {
                    warn!(error = %e, "deps.dev batch request failed — falling back");
                    return None;
                }
            };
            // Pages of one logical request share a policy; keep the
            // first seen so a later page cannot silently extend the
            // bound this chunk is stored under.
            max_age = max_age.or(page_max_age);
            for entry in &page.responses {
                let vk = &entry.request.version_key;
                let probe = (
                    vk.system.to_uppercase(),
                    vk.name.clone(),
                    vk.version.clone(),
                );
                match index.get(&probe) {
                    Some(slots) => {
                        for &i in slots {
                            out[i] = Some(entry.version.clone());
                        }
                    }
                    // An entry we did not ask for. Dropping it is
                    // right; treating it as positional would corrupt
                    // a neighbour.
                    None => debug!(
                        system = %vk.system, name = %vk.name, version = %vk.version,
                        "deps.dev batch returned an entry that was not requested",
                    ),
                }
            }
            // C-2.1/C-2.2: continue while the token is NON-EMPTY. The
            // service sends "" rather than omitting it, so a presence
            // check would never terminate.
            if !page.has_more() {
                break;
            }
            token = Some(page.next_page_token.clone());
        }
        Some((out, max_age))
    }

    /// Milestone 839 (FR-003a) — resolve many keys, concurrently.
    ///
    /// Cache is consulted on this task before anything is spawned, so
    /// the workers only ever fetch genuine misses and never contend on
    /// the cache mutex. Results come back in the order the keys were
    /// given, because the caller pairs them positionally with the
    /// components they apply to.
    ///
    /// Concurrency is bounded at `CONCURRENT_REQUESTS`, the same
    /// ceiling the dep-graph path uses. deps.dev publishes no rate
    /// limit and no documented throttling semantics, so the bound is
    /// chosen conservatively rather than tuned up against an
    /// advertised allowance (FR-003b).
    async fn fetch_results(
        &self,
        keys: &[EnrichmentKey],
        progress: &mut ProgressReporter,
    ) -> Vec<LookupResult> {
        // `Failed` until something is learnt, so a panicked worker reads
        // as the failed lookup it is.
        let mut out: Vec<LookupResult> = vec![LookupResult::Failed; keys.len()];
        let mut misses: Vec<usize> = Vec::new();
        {
            let cache = self.cache.lock().expect("deps.dev cache mutex poisoned");
            for (i, k) in keys.iter().enumerate() {
                let ck = (k.system.to_string(), k.name.clone(), k.version.clone());
                match cache.get(&ck) {
                    Some(hit) => out[i] = hit.clone(),
                    None => misses.push(i),
                }
            }
        }

        // FR-012: disk before network. A hit here is still a hit even
        // under `--offline` (C-5.2) — reading a local file is not a
        // request.
        if self.disk.is_enabled() && !misses.is_empty() {
            let mut still: Vec<usize> = Vec::with_capacity(misses.len());
            let mut cache = self.cache.lock().expect("deps.dev cache mutex poisoned");
            for i in misses {
                match self.disk.get_with_fetched(&keys[i]) {
                    Some((record, fetched_at)) => {
                        if self.offline {
                            self.disk_fetched
                                .lock()
                                .expect("deps.dev fetched-time mutex poisoned")
                                .insert((keys[i].system.to_string(), keys[i].name.clone(), keys[i].version.clone()), fetched_at);
                        }
                        let result = LookupResult::from_answer(record);
                        cache.insert(
                            (
                                keys[i].system.to_string(),
                                keys[i].name.clone(),
                                keys[i].version.clone(),
                            ),
                            result.clone(),
                        );
                        out[i] = result;
                    }
                    None => still.push(i),
                }
            }
            misses = still;
        }
        self.cache_hits.fetch_add(keys.len() - misses.len(), Ordering::Relaxed);

        // FR-015 / C-5.1: under `--offline` nothing is issued — not
        // batch, not per-component, not a revalidation. Whatever the
        // caches could serve has already been served above; the rest
        // stays unenriched rather than triggering a fetch (C-5.2).
        if self.offline {
            self.unqueried_offline.fetch_add(misses.len(), Ordering::Relaxed);
            for i in misses {
                out[i] = LookupResult::Unqueried;
            }
            return out;
        }
        self.network_lookups.fetch_add(misses.len(), Ordering::Relaxed);

        // FR-001: bulk path first when enabled. Chunks run
        // concurrently under the same ceiling; a chunk that fails
        // falls through to the per-component path below (C-4.2),
        // which is concurrent, so a degraded run is slower rather
        // than a return to the original defect.
        let mut done = keys.len() - misses.len();
        if self.batch && !misses.is_empty() {
            let mut still_missing: Vec<usize> = Vec::new();
            let chunks: Vec<Vec<usize>> = misses
                .chunks(super::deps_dev_batch::BATCH_SIZE)
                .map(|c| c.to_vec())
                .collect();
            let mut batched_ok = 0usize;
            // #927 (m923) FR-007a / C-6 — the circuit breaker.
            //
            // Once the batched endpoint has failed, stop asking. Without
            // this, a persistent upstream failure pays the batch penalty
            // once per chunk before arriving at the per-component path
            // anyway — ~23 wasted round-trips on a 2,300-package
            // repository.
            //
            // #929: chunks now run concurrently, CONCURRENT_REQUESTS at a
            // time — they used to be grouped by it and then awaited one by
            // one, so effective concurrency was 1. To keep FR-007a's
            // "exactly one attempt" for an endpoint that is down, the FIRST
            // chunk goes alone as a probe: if it fails, the circuit opens
            // before anything else is sent. Only a failure that starts
            // mid-scan, after the probe succeeded, can cost more than one
            // attempt — at most the one concurrency group in flight.
            let client = std::sync::Arc::new(self.client.clone());
            let mut batch_circuit_open = true;
            let (probe, rest) = chunks.split_at(chunks.len().min(1));
            let groups = std::iter::once(probe).chain(rest.chunks(CONCURRENT_REQUESTS));
            for group in groups {
                if group.is_empty() {
                    continue;
                }
                if !batch_circuit_open {
                    // Circuit tripped: everything remaining goes straight to
                    // the per-component path without another batch attempt.
                    for idxs in group {
                        still_missing.extend(idxs.iter().copied());
                    }
                    continue;
                }
                let mut set = tokio::task::JoinSet::new();
                for (gi, idxs) in group.iter().enumerate() {
                    let ks: Vec<EnrichmentKey> = idxs.iter().map(|&i| keys[i].clone()).collect();
                    let c = client.clone();
                    set.spawn(async move { (gi, Self::fetch_chunk_batched(&c, &ks).await) });
                }
                let mut results: Vec<ChunkResult> = vec![None; group.len()];
                while let Some(joined) = set.join_next().await {
                    match joined {
                        Ok((gi, got)) => results[gi] = got,
                        // A panicked chunk falls back like a failed one.
                        Err(e) => warn!(error = %e, "deps.dev batch worker task panicked"),
                    }
                }
                // Applied in chunk order, not completion order, so the cache
                // and the fallback list do not depend on network timing.
                for (idxs, got) in group.iter().zip(results) {
                    match got {
                        Some((vals, max_age)) => {
                            let bound = self.disk.effective_max_age(max_age);
                            let mut cache =
                                self.cache.lock().expect("deps.dev cache mutex poisoned");
                            for (&i, v) in idxs.iter().zip(vals) {
                                // FR-010: a slot the response never answered
                                // learnt nothing. It is retried per key below,
                                // not recorded as absent. Measured rare (0 of
                                // 925 corpus keys): deps.dev leaves one unanswered
                                // only when it merges two spellings sent together.
                                let Some(v) = v else {
                                    still_missing.push(i);
                                    continue;
                                };
                                let result = LookupResult::from_answer(v.clone());
                                cache.insert(
                                    (
                                        keys[i].system.to_string(),
                                        keys[i].name.clone(),
                                        keys[i].version.clone(),
                                    ),
                                    result.clone(),
                                );
                                self.disk.put(&keys[i], &v, bound);
                                out[i] = result;
                                batched_ok += 1;
                                done += 1;
                            }
                        }
                        None => {
                            self.batch_fallbacks.fetch_add(1, Ordering::Relaxed);
                            still_missing.extend(idxs.iter().copied());
                            // #927 FR-007b — say so once, where an operator
                            // watching a scan get slow will see it. Several
                            // chunks of one concurrent group can fail
                            // together, so this needs its own guard (#929);
                            // sequentially, the skip above made a second
                            // failure unreachable.
                            if batch_circuit_open {
                                warn!("{BATCH_TRIP_WARNING}");
                                #[cfg(test)]
                                if let Some((for_base, sink)) = BATCH_TRIP_SINK
                                    .lock()
                                    .expect("batch trip sink mutex poisoned")
                                    .as_mut()
                                {
                                    // Scoped: sibling tests in this binary trip
                                    // the circuit too, against their own mock
                                    // servers.
                                    if for_base == self.client.base_url() {
                                        sink.push(BATCH_TRIP_WARNING.to_string());
                                    }
                                }
                            }
                            batch_circuit_open = false;
                        }
                    }
                }
                progress.tick(done, Instant::now());
            }
            info!(
                batched = batched_ok,
                fell_back = still_missing.len(),
                "deps.dev bulk enrichment complete",
            );
            misses = still_missing;
            if misses.is_empty() {
                return out;
            }
        }

        let client = std::sync::Arc::new(self.client.clone());

        // A sliding window, not `chunks(N)`.
        //
        // Chunking imposes a barrier: each group of N waits for its
        // slowest member before the next group starts, so the cost is
        // max-of-N per group rather than mean-of-N. Measured, that
        // gave 3.2x on an 8-way ceiling where the request layer alone
        // sustains far more. Keeping N continuously in flight — spawn
        // a replacement the moment one finishes — removes the
        // head-of-line blocking a chunk barrier reintroduces.
        let mut pending = misses.iter().copied();
        let mut set = tokio::task::JoinSet::new();
        let spawn_one = |set: &mut tokio::task::JoinSet<_>, i: usize| {
            let c = client.clone();
            let k = keys[i].clone();
            set.spawn(async move {
                let r = c.get_version(k.system, &k.name, &k.version).await;
                (i, k, r)
            });
        };
        for _ in 0..CONCURRENT_REQUESTS {
            match pending.next() {
                Some(i) => spawn_one(&mut set, i),
                None => break,
            }
        }
        while let Some(joined) = set.join_next().await {
            match joined {
                Ok((i, k, result)) => {
                    let (result, max_age) = match result {
                        Ok((info, max_age)) => (LookupResult::from_answer(info), max_age),
                        Err(e) => {
                            self.transport_errors.fetch_add(1, Ordering::Relaxed);
                            if super::deps_dev_client::is_throttled(&e) {
                                self.throttle_errors.fetch_add(1, Ordering::Relaxed);
                            }
                            debug!(
                                system = %k.system,
                                name = %k.name,
                                version = %k.version,
                                error = %e,
                                "deps.dev get_version failed — not cached across scans"
                            );
                            (LookupResult::Failed, None)
                        }
                    };
                    // #1094: only an answer reaches the disk cache. A timeout
                    // or 5xx said nothing about the package; persisting it
                    // would report the package as unknown to deps.dev for
                    // every scan within the default max-age.
                    if let Some(answer) = result.answer() {
                        self.disk
                            .put(&k, &answer, self.disk.effective_max_age(max_age));
                    }
                    self.cache
                        .lock()
                        .expect("deps.dev cache mutex poisoned")
                        .insert(
                            (k.system.to_string(), k.name.clone(), k.version.clone()),
                            result.clone(),
                        );
                    out[i] = result;
                }
                // A panicked worker costs one lookup, not the scan.
                Err(e) => warn!(error = %e, "deps.dev licence worker task panicked"),
            }
            done += 1;
            progress.tick(done, Instant::now());
            if let Some(i) = pending.next() {
                spawn_one(&mut set, i);
            }
        }
        out
    }

    /// The pre-m1067 shape, kept for tests that only distinguish found
    /// from not found.
    #[cfg(test)]
    async fn fetch_many(
        &self,
        keys: &[EnrichmentKey],
        progress: &mut ProgressReporter,
    ) -> Vec<Option<VersionInfo>> {
        self.fetch_results(keys, progress)
            .await
            .into_iter()
            .map(|r| match r {
                LookupResult::Found(v) => Some(v),
                _ => None,
            })
            .collect()
    }

    /// Milestone 776 (FR-004) — accept a URL only if it is a
    /// well-formed absolute URL.
    ///
    /// Rejects empty strings, relative paths, and scheme-less forms.
    /// Enrichment metadata is best-effort upstream data; emitting an
    /// unusable reference is worse than emitting none (Principle IX).
    fn is_valid_absolute_url(url: &str) -> bool {
        if url.is_empty() {
            return false;
        }
        match url::Url::parse(url) {
            Ok(parsed) => parsed.has_host() && !parsed.scheme().is_empty(),
            Err(_) => false,
        }
    }

    /// Milestone 776 (FR-001, FR-002, FR-002a) — map a deps.dev link
    /// label onto a CycloneDX-native `externalReference.type`.
    ///
    /// The kind is chosen from the LABEL ONLY. The URL's shape must
    /// never influence it: a `HOMEPAGE` pointing at a repository host
    /// is still `website`, not `vcs`. Inferring kind from URL shape is
    /// exactly the guess FR-003 exists to prevent, and real packages
    /// exercise this constantly — many set their homepage to their
    /// repository page.
    ///
    /// `ORIGIN` is deliberately absent. It appears on essentially
    /// every component, but its semantics are not determinable from
    /// the label, and assigning a kind would be a guess. It is
    /// treated as any other unmapped label — skipped AND counted —
    /// so the FR-014a summary reflects reality rather than hiding it.
    /// See `specs/776-component-source-refs/` Clarifications Q1.
    fn ref_type_for_link_label(label: &str) -> Option<&'static str> {
        match label {
            "SOURCE_REPO" => Some("vcs"),
            "ISSUE_TRACKER" => Some("issue-tracker"),
            "DOCUMENTATION" => Some("documentation"),
            "HOMEPAGE" => Some("website"),
            "ATTESTATION" => Some("attestation"),
            _ => None,
        }
    }

    /// Apply one deps.dev `VersionInfo` payload to a component. Adds any
    /// SPDX-canonical licenses to `component.licenses` (de-duped against
    /// what's already there) and stamps the `deps_dev_match` evidence
    /// field so downstream consumers see where the enrichment came from.
    /// Milestone 776: also maps `info.links` onto
    /// `component.external_references`. Returns
    /// `(unmapped_label_skips, malformed_url_skips)` so the caller can
    /// aggregate them for the FR-014a summary — the two are counted
    /// SEPARATELY because they call for opposite responses (FR-014b):
    /// a rising unmapped count means the upstream vocabulary moved and
    /// a label should be mapped; a rising malformed count means
    /// upstream data quality degraded and it should not.
    /// Milestone 1067 (FR-004): deps.dev returned at least one licence
    /// string and [`Self::apply_version_info`] would accept none of them.
    /// A record with no strings at all is a match with nothing to add.
    fn licences_declined(info: &VersionInfo) -> bool {
        let mut offered = info.licenses.iter().map(|l| l.trim()).filter(|l| !l.is_empty());
        let mut any = false;
        let all_rejected = offered.all(|l| {
            any = true;
            SpdxExpression::try_canonical(l).is_err()
        });
        any && all_rejected
    }

    /// Spec 1979 (FR-001, FR-003, FR-003a, FR-003b, #2044): the lookup's
    /// licences against the package's own. Its own data is what it
    /// declares; the lookup fills a gap, and otherwise never joins it:
    /// - **none of its own:** the lookup's licences are declared (one per
    ///   meaning), with C294 `deps-dev`;
    /// - **the same meaning as one of its own:** dropped, keeping the
    ///   package's spelling;
    /// - **its own parses, the lookup's means something else:** its own
    ///   stays, and the lookup's goes in C343 (`deps-dev`);
    /// - **its own does not parse:** the lookup's is declared, with C294
    ///   `deps-dev`, and the package's own text goes in C343 (`package`).
    ///
    /// Applying the same answer again changes nothing more.
    fn apply_lookup_licences(component: &mut ResolvedComponent, lookup: Vec<SpdxExpression>) {
        use waybill_common::types::license::{parses_as_spdx, same_meaning};
        let one_per_meaning = |items: Vec<SpdxExpression>| {
            let mut kept: Vec<SpdxExpression> = Vec::new();
            for l in items {
                if !kept.iter().any(|k| same_meaning(k.as_str(), l.as_str())) {
                    kept.push(l);
                }
            }
            kept
        };
        if lookup.is_empty() {
            return;
        }
        if component.licenses.is_empty() {
            component.licenses = one_per_meaning(lookup);
            component.extra_annotations.insert(LICENSE_SOURCE_KEY.to_string(), serde_json::json!(DEPS_DEV_LICENCE_SOURCE));
            return;
        }
        let mut record: std::collections::BTreeSet<(String, String)> = component
            .extra_annotations
            .get(LICENCE_DISAGREEMENT_KEY)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|e| Some((e["source"].as_str()?.to_string(), e["value"].as_str()?.to_string())))
            .collect();
        if component.licenses.iter().any(|own| parses_as_spdx(own.as_str())) {
            for l in &lookup {
                if !component.licenses.iter().any(|own| same_meaning(own.as_str(), l.as_str())) {
                    record.insert((DEPS_DEV_LICENCE_SOURCE.to_string(), l.as_str().to_string()));
                }
            }
        } else {
            for own in &component.licenses {
                record.insert(("package".to_string(), own.as_str().to_string()));
            }
            component.licenses = one_per_meaning(lookup);
            component.extra_annotations.insert(LICENSE_SOURCE_KEY.to_string(), serde_json::json!(DEPS_DEV_LICENCE_SOURCE));
        }
        if !record.is_empty() {
            let value: Vec<serde_json::Value> =
                record.into_iter().map(|(source, value)| serde_json::json!({"source": source, "value": value})).collect();
            component.extra_annotations.insert(LICENCE_DISAGREEMENT_KEY.to_string(), serde_json::Value::Array(value));
        }
    }

    fn apply_version_info(
        component: &mut ResolvedComponent,
        system: &str,
        info: &VersionInfo,
    ) -> (usize, usize) {
        let mut lookup: Vec<SpdxExpression> = Vec::new();
        for raw in &info.licenses {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            match SpdxExpression::try_canonical(trimmed) {
                Ok(e) => lookup.push(e),
                Err(e) => {
                    debug!(
                        raw = %trimmed,
                        error = %e,
                        "deps.dev returned a non-canonical SPDX expression"
                    );
                }
            }
        }
        Self::apply_lookup_licences(component, lookup);
        // Milestone 776 (FR-001..FR-004, FR-007): map the `links[]`
        // array that arrives in this SAME already-fetched payload.
        // Pre-m776 it was deserialized and discarded. No additional
        // network request is made here — that is the whole point.
        let mut unmapped_skips = 0usize;
        let mut malformed_skips = 0usize;
        for link in &info.links {
            let Some(ref_type) = Self::ref_type_for_link_label(&link.label) else {
                // Unrecognized label (including ORIGIN). Skip without
                // failing and without per-occurrence output (FR-003);
                // the count surfaces in the scan summary instead.
                unmapped_skips += 1;
                continue;
            };
            if !Self::is_valid_absolute_url(&link.url) {
                malformed_skips += 1;
                continue;
            }
            component.external_references.push(ExternalReference {
                ref_type: ref_type.to_string(),
                url: link.url.clone(),
            });
        }
        // FR-006 + FR-013 over the combined set — derived references
        // only; operator-supplied references live in a separate
        // annotation and are structurally out of reach (research R9).
        normalize_external_references(&mut component.external_references);

        component.evidence.deps_dev_match = Some(DepsDevMatch {
            system: system.to_string(),
            name: component.name.clone(),
            version: component.version.clone(),
        });
        (unmapped_skips, malformed_skips)
    }
}

impl DepsDevSource {
    /// Spec 1991: when the disk-cache answer for `key` an offline scan used
    /// was fetched; `None` online, and for answers not from the disk.
    fn disk_fetched_at(&self, key: &EnrichmentKey) -> Option<u64> {
        self.disk_fetched
            .lock()
            .expect("deps.dev fetched-time mutex poisoned")
            .get(&(key.system.to_string(), key.name.clone(), key.version.clone()))
            .copied()
    }
}

/// Unix seconds as RFC 3339 UTC, to the second.
fn rfc3339(secs: u64) -> Option<String> {
    let secs = i64::try_from(secs).ok()?;
    chrono::DateTime::<chrono::Utc>::from_timestamp(secs, 0).map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}

impl EnrichmentSource for DepsDevSource {
    fn name(&self) -> &str {
        "deps.dev"
    }

    fn enrich_relationships(
        &self,
        components: &[ResolvedComponent],
    ) -> anyhow::Result<Vec<Relationship>> {
        info!(
            component_count = components.len(),
            "deps.dev relationship enrichment (not implemented — licenses + CPE only)"
        );
        // Relationship enrichment via deps.dev's GetDependencies endpoint
        // is tracked as its own follow-up. The current round only
        // populates metadata.
        Ok(vec![])
    }

    fn enrich_metadata(
        &self,
        _component: &mut ResolvedComponent,
    ) -> anyhow::Result<()> {
        // The sync trait contract doesn't match deps.dev's async client.
        // Callers that want the real enrichment use
        // [`enrich_components`] (defined below) instead — it takes the
        // full set in one async pass so we can batch + cache.
        Ok(())
    }
}

/// Enrich a whole vector of components against deps.dev. Offline-aware
/// and lossy-friendly: components in unsupported ecosystems are left
/// untouched, API errors cache as misses without failing the scan.
///
/// Returns the number of components that received at least one new
/// license or CPE candidate from deps.dev. Useful for a post-scan log
/// line.
/// Returns `LinkMappingSkips` alongside the enriched-component count
/// so the caller can report the milestone-776 FR-014a summary. Skips
/// never reach the emitted document, so they cannot be recovered by
/// counting components later — unlike the per-kind reference counts,
/// which are derived from the final component set precisely so they
/// cannot drift from the document (research R9).
pub async fn enrich_components(
    source: &DepsDevSource,
    components: &mut [ResolvedComponent],
    pass: EnrichmentPass,
) -> (usize, LinkMappingSkips, DegradationRecord, PassStats) {
    // Milestone 839 (C-5.2): offline no longer short-circuits the
    // whole phase. Reading a local cache file is not a network
    // request, and the `--offline` flag's own documentation names
    // air-gapped scanners as the use case — which is precisely where a
    // pre-warmed cache is worth having. `fetch_many` still issues
    // nothing; it serves what is on disk and leaves the rest
    // unenriched.
    if source.offline && !source.disk.is_enabled() {
        debug!("deps.dev enrichment skipped — offline with no cache to serve from");
        return (
            0,
            LinkMappingSkips::default(),
            DegradationRecord::new(),
            PassStats::default(),
        );
    }
    let phase_start = Instant::now();
    let mut enriched_count = 0usize;
    // Milestone 776 (FR-014b): counted separately on purpose. A rising
    // unmapped count means the upstream label vocabulary moved and a
    // label should be mapped; a rising malformed count means upstream
    // data quality degraded and it should not. Conflating them would
    // obscure both.
    let mut unmapped_label_skips = 0usize;
    let mut malformed_url_skips = 0usize;

    // Milestone 839: resolve every key before fetching anything.
    //
    // Two reasons, and the second is why it is worth a separate pass.
    // Progress must report completed against a total (US2), and a
    // total discovered as the loop runs is not a total — it would show
    // a denominator that grows, which reads as the work getting longer
    // the longer you wait. And the batch path needs exactly this
    // shape: the set of lookups, known up front, independent of the
    // components they will be applied to.
    //
    // The key is built by the one helper the batch path and the cache
    // also use. Three call sites deriving identity independently will
    // eventually derive it differently, and the symptom is a cache
    // that silently splits — one path writing entries another never
    // finds. `from_purl_parts` also absorbs the ecosystem-unsupported
    // and incomplete-coordinate skips that used to sit inline.
    let mut planned: Vec<(usize, EnrichmentKey)> = Vec::new();
    for (idx, c) in components.iter_mut().enumerate() {
        // Spec 1971 (#2013): a cargo crate whose recorded source is not
        // crates.io is never looked up by name, in either pass: the answer
        // would be about whatever crates.io publishes under that name.
        // Spec 1978 (R5): the same for npm, pypi and pub artifacts a reader
        // records as coming from git, a path, a workspace or a URL.
        if !crate::scan_fs::registry::may_claim_registry(&c.purl, c.source_type.as_deref()) {
            if !source.offline {
                deps_dev_outcome::record(c, Some(Outcome::SourceNotIndexed));
            }
            continue;
        }
        match EnrichmentKey::from_purl_parts(
            c.purl.ecosystem(),
            c.purl.namespace(),
            &c.name,
            &c.version,
        ) {
            Some(k) => planned.push((idx, k)),
            // Milestone 1067 (US2): an ecosystem deps.dev indexes, but no
            // usable coordinate. Nothing is sent, and the component says so.
            // Unsupported ecosystems are counted at emission instead (C192).
            None if !source.offline
                && super::deps_dev_system::deps_dev_system_for(c.purl.ecosystem())
                    .is_some() =>
            {
                deps_dev_outcome::record(c, Some(Outcome::IncompleteCoordinate));
            }
            None => {}
        }
    }
    let attempted = planned.len();
    let mut progress = ProgressReporter::new(attempted);

    // Fetch concurrently, then apply serially. The split matters:
    // applying needs `&mut` on each component, which cannot be held
    // across an await, and mixing the two would serialise the fetches
    // back into the shape this is replacing.
    let keys: Vec<EnrichmentKey> = planned.iter().map(|(_, k)| k.clone()).collect();
    let before = (
        source.cache_hits.load(Ordering::Relaxed),
        source.network_lookups.load(Ordering::Relaxed),
        source.unqueried_offline.load(Ordering::Relaxed),
    );
    let fetched = source.fetch_results(&keys, &mut progress).await;
    let mut matched = 0usize;
    // #1118: this pass's failed lookups, for the wholly-unavailable check.
    // The source's transport-error counter is cumulative across passes,
    // and a failure the in-memory cache replays never increments it.
    let failed = fetched
        .iter()
        .filter(|r| matches!(r, LookupResult::Failed))
        .count();

    for ((idx, key), result) in planned.into_iter().zip(fetched) {
        let component = &mut components[idx];
        let licenses_before = component.licenses.len();
        // Milestone 1067 (#1058): why this component was not enriched.
        // Offline scans record nothing (FR-007), so they stay byte-identical.
        let outcome = match &result {
            LookupResult::Found(info) if DepsDevSource::licences_declined(info) => {
                Some(Outcome::DeclinedInvalidLicense)
            }
            LookupResult::Found(_) => None,
            LookupResult::Absent => Some(Outcome::Absent),
            LookupResult::Failed => Some(Outcome::TransportFailure),
            LookupResult::Unqueried => None,
        };
        if !source.offline {
            deps_dev_outcome::record(component, outcome);
        }
        if let LookupResult::Found(info) = result {
            matched += 1;
            let references_before = component.external_references.len();
            let (unmapped, malformed) =
                DepsDevSource::apply_version_info(component, key.system, &info);
            unmapped_label_skips += unmapped;
            malformed_url_skips += malformed;
            // Spec 1991 (#2132, research R2): an answer an offline scan took
            // from the disk cache is recorded, with when it was fetched.
            if let Some(fetched) = source.disk_fetched_at(&key) {
                let mut fields = vec!["deps-dev-match"];
                if component.licenses.len() > licenses_before {
                    fields.push("licenses");
                }
                if component.external_references.len() > references_before {
                    fields.push("external-references");
                }
                crate::scan_fs::package_db::host_cache_facts::add(
                    &mut component.extra_annotations,
                    "deps-dev",
                    &fields,
                    rfc3339(fetched),
                );
            }
            if component.licenses.len() > licenses_before {
                enriched_count += 1;
            }
        }
    }
    if enriched_count > 0 {
        info!(
            count = enriched_count,
            "deps.dev enriched components with new licenses"
        );
    }
    // Milestone 839: time the phase explicitly rather than leaving it
    // to be inferred by differencing whole-scan runs. A scan's other
    // network work is not stable enough to subtract — on this repo the
    // non-deps.dev floor moved between 5s and 23s across runs — so a
    // subtraction-based measurement of this phase is unreliable by
    // construction. It is also what an operator wants to know when a
    // scan feels slow.
    //
    // #877: the counters live on the source and accumulate across both
    // passes, so report this pass's delta. Deriving `cache_hits` as
    // `attempted - network_lookups` read the cumulative lookup count
    // and went wrong on every second pass.
    let stats = PassStats {
        attempted,
        cache_hits: source.cache_hits.load(Ordering::Relaxed) - before.0,
        network_lookups: source.network_lookups.load(Ordering::Relaxed) - before.1,
        unqueried_offline: source.unqueried_offline.load(Ordering::Relaxed) - before.2,
        matched,
        enriched: enriched_count,
    };
    info!(
        pass = pass.as_str(),
        elapsed_ms = phase_start.elapsed().as_millis() as u64,
        attempted = stats.attempted,
        cache_hits = stats.cache_hits,
        network_lookups = stats.network_lookups,
        unqueried_offline = stats.unqueried_offline,
        matched = stats.matched,
        enriched = stats.enriched,
        "deps.dev licence enrichment complete",
    );

    // Milestone 839 (FR-017a): Principles XI and XII.3 require a
    // transparency signal when an enrichment source degrades. Only the
    // total-failure case is classifiable here — a *partial* transport
    // failure has no mode in the spec's closed vocabulary, so it is
    // deliberately not invented. Surfaced in the log for now; the
    // document-scope SBOM annotation lands with T008, which needs the
    // record threaded through the emission pipeline.
    let mut degradation = DegradationRecord::new();
    if source.batch_fallbacks.load(Ordering::Relaxed) > 0 {
        degradation.record(DegradationMode::BatchUnavailable);
    }
    // #845: a literal 429 anywhere in the phase. Recorded alongside the other
    // modes rather than instead of them — FR-017c requires every mode that
    // occurred, and a run that was throttled AND lost the batch endpoint is
    // not described by either alone.
    if source.throttle_errors.load(Ordering::Relaxed) > 0 {
        degradation.record(DegradationMode::Throttled);
    }
    if attempted > 0 && failed == attempted {
        degradation.record(DegradationMode::WhollyUnavailable);
        degradation.add_unenriched(attempted);
    }
    if let Some(value) = degradation.annotation_value() {
        warn!(
            degradation = %value,
            "deps.dev enrichment degraded — SBOM emitted with reduced enrichment"
        );
    } else if failed > 0 {
        debug!(
            failed,
            attempted,
            "deps.dev enrichment saw transport errors but completed",
        );
    }

    let skips = LinkMappingSkips {
        unmapped_label: unmapped_label_skips,
        malformed_url: malformed_url_skips,
    };
    (enriched_count, skips, degradation, stats)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
pub(crate) mod tests {
    use super::*;
    use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
    use waybill_common::types::purl::Purl;
    use std::time::Duration;

    pub(crate) fn make_component(purl_str: &str) -> ResolvedComponent {
        let purl = Purl::new(purl_str).expect("valid purl");
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("0.0.0").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.9,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            npm_role: None,
            raw_version: None,
            parent_purl: None,
            co_owned_by: None,
            shade_relocation: None,
            external_references: Vec::new(),
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    #[tokio::test]
    async fn offline_mode_skips_api_and_leaves_components_untouched() {
        // Pointing at a deliberately-unreachable URL would prove the
        // skip, but using offline=true is safer: the client is never
        // invoked at all so there's no network dependency in the test.
        let client = DepsDevClient::new(Duration::from_secs(1));
        let source = DepsDevSource::new(client, /*offline=*/ true);
        let mut components = vec![make_component("pkg:cargo/serde@1.0.197")];
        let (n, skips, _deg, _stats) =
            enrich_components(&source, &mut components, EnrichmentPass::Initial).await;
        assert_eq!(n, 0);
        // m776: no links were consulted, so both skip counters stay 0.
        assert_eq!((skips.unmapped_label, skips.malformed_url), (0, 0));
        assert!(components[0].licenses.is_empty());
        assert!(components[0].evidence.deps_dev_match.is_none());
    }

    #[tokio::test]
    async fn unsupported_ecosystems_are_skipped_without_cache_entry() {
        let client = DepsDevClient::new(Duration::from_secs(1));
        let source = DepsDevSource::new(client, /*offline=*/ false);
        let mut components = vec![
            make_component("pkg:deb/debian/jq@1.6-2.1"),
            make_component("pkg:apk/alpine/musl@1.2.4-r2"),
        ];
        let (n, skips, _deg, _stats) =
            enrich_components(&source, &mut components, EnrichmentPass::Initial).await;
        assert_eq!(n, 0);
        // m776: unsupported ecosystems are skipped before any link
        // handling, so neither counter moves.
        assert_eq!((skips.unmapped_label, skips.malformed_url), (0, 0));
        // Cache must stay empty — we never looked these up.
        assert!(source.cache.lock().unwrap().is_empty());
    }

    #[test]
    fn apply_version_info_deduplicates_licenses() {
        // Pre-seed with MIT; deps.dev returns MIT + Apache-2.0. Since spec
        // 1979 (FR-003) the package's own MIT stays the only declared
        // licence, and Apache-2.0 is recorded in C343, not appended.
        let mut c = make_component("pkg:cargo/foo@1.0.0");
        c.licenses.push(SpdxExpression::try_canonical("MIT").unwrap());
        let info = VersionInfo {
            licenses: vec!["MIT".into(), "Apache-2.0".into()],
            links: vec![],
        };
        DepsDevSource::apply_version_info(&mut c, "cargo", &info);
        assert_eq!(declared(&c), ["MIT"]);
        assert_eq!(disagreement(&c), Some(serde_json::json!([{"source": "deps-dev", "value": "Apache-2.0"}])));
        assert!(c.evidence.deps_dev_match.is_some());
    }

    fn declared(c: &ResolvedComponent) -> Vec<&str> {
        c.licenses.iter().map(|l| l.as_str()).collect()
    }

    fn disagreement(c: &ResolvedComponent) -> Option<serde_json::Value> {
        c.extra_annotations.get(LICENCE_DISAGREEMENT_KEY).cloned()
    }

    fn licence_source(c: &ResolvedComponent) -> Option<&str> {
        c.extra_annotations.get(LICENSE_SOURCE_KEY).and_then(|v| v.as_str())
    }

    fn info(licences: &[&str]) -> VersionInfo {
        VersionInfo { licenses: licences.iter().map(|l| l.to_string()).collect(), links: vec![] }
    }

    /// Spec 1979: `contracts/licence-rules.md` "Own data and a lookup", one
    /// row at a time, in every ecosystem deps.dev covers.
    #[test]
    fn s1979_own_data_and_a_lookup() {
        for (system, purl) in [
            ("npm", "pkg:npm/waybill-fixture-pkg@1.0.0"),
            ("pypi", "pkg:pypi/waybill-fixture-pkg@1.0.0"),
            ("cargo", "pkg:cargo/waybill-fixture-pkg@1.0.0"),
            ("maven", "pkg:maven/dev.waybill.fixture/waybill-fixture-pkg@1.0.0"),
        ] {
            // The same licence, spelled differently: the package's spelling stays.
            let mut c = make_component(purl);
            c.licenses.push(SpdxExpression::try_canonical("(MPL-2.0 OR Apache-2.0)").unwrap());
            DepsDevSource::apply_version_info(&mut c, system, &info(&["Apache-2.0 OR MPL-2.0"]));
            assert_eq!(declared(&c), ["(MPL-2.0 OR Apache-2.0)"], "{system}");
            assert_eq!(disagreement(&c), None, "{system}");
            assert_eq!(licence_source(&c), None, "{system}");

            // A different licence: the package's own stays declared, the
            // lookup's is recorded.
            let mut c = make_component(purl);
            c.licenses.push(SpdxExpression::try_canonical("MIT").unwrap());
            DepsDevSource::apply_version_info(&mut c, system, &info(&["Apache-2.0"]));
            assert_eq!(declared(&c), ["MIT"], "{system}");
            assert_eq!(disagreement(&c), Some(serde_json::json!([{"source": "deps-dev", "value": "Apache-2.0"}])), "{system}");
            assert_eq!(licence_source(&c), None, "{system}");

            // The package's own text does not parse: the lookup's is
            // declared, with its provenance, and the text is recorded. A
            // reader's own C294 (Maven's `pom-xml`) is replaced.
            let mut c = make_component(purl);
            c.licenses.push(SpdxExpression::new("The Apache Software License, Version 2.0").unwrap());
            c.extra_annotations.insert(LICENSE_SOURCE_KEY.to_string(), serde_json::json!("pom-xml"));
            DepsDevSource::apply_version_info(&mut c, system, &info(&["Apache-2.0"]));
            assert_eq!(declared(&c), ["Apache-2.0"], "{system}");
            assert_eq!(
                disagreement(&c),
                Some(serde_json::json!([{"source": "package", "value": "The Apache Software License, Version 2.0"}])),
                "{system}"
            );
            assert_eq!(licence_source(&c), Some("deps-dev"), "{system}");

            // The package states none: the lookup fills it, with provenance.
            let mut c = make_component(purl);
            DepsDevSource::apply_version_info(&mut c, system, &info(&["MIT"]));
            assert_eq!(declared(&c), ["MIT"], "{system}");
            assert_eq!(disagreement(&c), None, "{system}");
            assert_eq!(licence_source(&c), Some("deps-dev"), "{system}");

            // Neither parses and the lookup has nothing: unchanged.
            let mut c = make_component(purl);
            c.licenses.push(SpdxExpression::new("SEE LICENSE IN LICENSE.md").unwrap());
            DepsDevSource::apply_version_info(&mut c, system, &info(&[]));
            assert_eq!(declared(&c), ["SEE LICENSE IN LICENSE.md"], "{system}");
            assert_eq!(disagreement(&c), None, "{system}");
            assert_eq!(licence_source(&c), None, "{system}");
        }
    }

    /// Spec 1979: the enrichment pass can apply the same answer twice (the
    /// post-graph rerun); the second application changes nothing.
    #[test]
    fn s1979_applying_twice_changes_nothing_more() {
        for own in ["MIT", "The Apache Software License, Version 2.0"] {
            let mut c = make_component("pkg:npm/waybill-fixture-pkg@1.0.0");
            c.licenses.push(SpdxExpression::new(own).unwrap());
            DepsDevSource::apply_version_info(&mut c, "npm", &info(&["Apache-2.0"]));
            let once = (c.licenses.clone(), c.extra_annotations.clone());
            DepsDevSource::apply_version_info(&mut c, "npm", &info(&["Apache-2.0"]));
            assert_eq!((c.licenses.clone(), c.extra_annotations.clone()), once, "{own}");
        }
    }

    /// Spec 1979: a fill keeps one of the lookup's own same-meaning values,
    /// and C343 is sorted.
    #[test]
    fn s1979_fill_dedupes_and_the_record_is_sorted() {
        let mut c = make_component("pkg:npm/waybill-fixture-pkg@1.0.0");
        DepsDevSource::apply_version_info(&mut c, "npm", &info(&["MIT OR Apache-2.0", "Apache-2.0 OR MIT"]));
        assert_eq!(declared(&c), ["MIT OR Apache-2.0"]);
        let mut c = make_component("pkg:npm/waybill-fixture-pkg@1.0.0");
        c.licenses.push(SpdxExpression::try_canonical("MIT").unwrap());
        DepsDevSource::apply_version_info(&mut c, "npm", &info(&["ISC", "Apache-2.0"]));
        assert_eq!(
            disagreement(&c),
            Some(serde_json::json!([
                {"source": "deps-dev", "value": "Apache-2.0"},
                {"source": "deps-dev", "value": "ISC"},
            ]))
        );
    }

    #[test]
    fn apply_version_info_rejects_unparseable_license_strings() {
        let mut c = make_component("pkg:cargo/foo@1.0.0");
        let info = VersionInfo {
            licenses: vec!["Not a real SPDX token $%^".into()],
            links: vec![],
        };
        DepsDevSource::apply_version_info(&mut c, "cargo", &info);
        assert!(c.licenses.is_empty());
        // We still stamp the deps_dev_match (we did look it up,
        // successfully — the payload just happened to be garbage).
        assert!(c.evidence.deps_dev_match.is_some());
    }
}

/// Milestone 776 — enrichment link → externalReference mapping tests.
///
/// These exercise the mapping, validation, and normalization directly
/// on in-memory payloads: no network, no toolchain, no privilege
/// (Constitution Principle VII).
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m776_link_mapping_tests {
    use super::*;
    use waybill_common::resolution::M776_DERIVED_REF_TYPES;

    fn link(label: &str, url: &str) -> super::super::deps_dev_client::Link {
        super::super::deps_dev_client::Link {
            label: label.to_string(),
            url: url.to_string(),
        }
    }

    fn info(links: Vec<super::super::deps_dev_client::Link>) -> VersionInfo {
        VersionInfo { licenses: vec![], links }
    }

    fn component() -> ResolvedComponent {
        let mut c = super::tests::make_component("pkg:pypi/flask@3.0.0");
        c.external_references.clear();
        c
    }

    /// Contract 2 / FR-001 + FR-002: each mapped label yields its kind.
    #[test]
    fn m776_each_mapped_label_yields_its_kind() {
        for (label, expected) in [
            ("SOURCE_REPO", "vcs"),
            ("ISSUE_TRACKER", "issue-tracker"),
            ("DOCUMENTATION", "documentation"),
            ("HOMEPAGE", "website"),
            ("ATTESTATION", "attestation"),
        ] {
            let mut c = component();
            let (unmapped, malformed) = DepsDevSource::apply_version_info(
                &mut c, "pypi", &info(vec![link(label, "https://example.com/x")]),
            );
            assert_eq!(unmapped, 0, "{label} must map");
            assert_eq!(malformed, 0);
            assert_eq!(c.external_references.len(), 1, "{label}");
            assert_eq!(c.external_references[0].ref_type, expected, "{label}");
        }
    }

    /// Contract 2 / FR-002a: ORIGIN is unmapped — and COUNTED, not
    /// silently special-cased, so the summary reflects reality.
    #[test]
    fn m776_origin_is_unmapped_and_counted() {
        let mut c = component();
        let (unmapped, malformed) = DepsDevSource::apply_version_info(
            &mut c, "npm", &info(vec![link("ORIGIN", "https://registry.npmjs.org/x")]),
        );
        assert!(c.external_references.is_empty(), "ORIGIN must not produce a reference");
        assert_eq!(unmapped, 1, "ORIGIN must be COUNTED as an unmapped skip");
        assert_eq!(malformed, 0, "ORIGIN is not a malformed-URL skip");
    }

    /// FR-003: an unknown future label is skipped without failing.
    #[test]
    fn m776_unknown_label_skipped_without_failing() {
        let mut c = component();
        let (unmapped, _) = DepsDevSource::apply_version_info(
            &mut c, "pypi", &info(vec![link("SOME_FUTURE_LABEL", "https://example.com/y")]),
        );
        assert!(c.external_references.is_empty());
        assert_eq!(unmapped, 1);
    }

    /// Contract 2's binding constraint: the kind comes from the LABEL
    /// ONLY. A HOMEPAGE pointing at a repository host stays `website`.
    /// Real packages exercise this constantly.
    #[test]
    fn m776_kind_is_label_driven_not_url_driven() {
        let mut c = component();
        DepsDevSource::apply_version_info(
            &mut c, "pypi", &info(vec![link("HOMEPAGE", "https://github.com/pallets/flask")]),
        );
        assert_eq!(c.external_references.len(), 1);
        assert_eq!(
            c.external_references[0].ref_type, "website",
            "a repository-host URL under HOMEPAGE must NOT be inferred as vcs",
        );
    }

    /// Contract 4 / FR-004 + NFR-002: malformed URLs are skipped,
    /// counted as malformed (not unmapped), and the component survives
    /// with its other references intact.
    #[test]
    fn m776_malformed_urls_skipped_and_counted_separately() {
        let mut c = component();
        let (unmapped, malformed) = DepsDevSource::apply_version_info(
            &mut c, "pypi",
            &info(vec![
                link("SOURCE_REPO", ""),
                link("ISSUE_TRACKER", "not-a-url"),
                link("DOCUMENTATION", "/relative/path"),
                link("HOMEPAGE", "https://good.example/ok"),
            ]),
        );
        assert_eq!(malformed, 3, "empty, scheme-less, and relative are all malformed");
        assert_eq!(unmapped, 0, "these are mapped labels — the URL is the problem");
        assert_eq!(c.external_references.len(), 1, "the valid one survives");
        assert_eq!(c.external_references[0].ref_type, "website");
    }

    /// Contract 3 / FR-005 + SC-009: every kind the mapping can emit is
    /// CycloneDX-native. No `waybill:*` property carries source
    /// provenance.
    #[test]
    fn m776_all_emitted_kinds_are_cdx_native() {
        for label in ["SOURCE_REPO", "ISSUE_TRACKER", "DOCUMENTATION", "HOMEPAGE", "ATTESTATION"] {
            let mut c = component();
            DepsDevSource::apply_version_info(
                &mut c, "pypi", &info(vec![link(label, "https://example.com/z")]),
            );
            for r in &c.external_references {
                assert!(
                    M776_DERIVED_REF_TYPES.contains(&r.ref_type.as_str()),
                    "kind `{}` is not in the verified CDX-native set", r.ref_type,
                );
                assert!(!r.ref_type.starts_with("waybill:"));
            }
        }
    }

    /// FR-006 + FR-013 applied at the mapping site: duplicates collapse
    /// and ordering is input-order independent.
    #[test]
    fn m776_result_is_deduped_and_deterministically_ordered() {
        let mut a = component();
        DepsDevSource::apply_version_info(&mut a, "pypi", &info(vec![
            link("SOURCE_REPO", "https://github.com/a/b"),
            link("HOMEPAGE", "https://a.example"),
            link("SOURCE_REPO", "https://github.com/a/b"),
        ]));
        let mut b = component();
        DepsDevSource::apply_version_info(&mut b, "pypi", &info(vec![
            link("SOURCE_REPO", "https://github.com/a/b"),
            link("SOURCE_REPO", "https://github.com/a/b"),
            link("HOMEPAGE", "https://a.example"),
        ]));
        assert_eq!(a.external_references.len(), 2, "the duplicate pair collapses");
        assert_eq!(a.external_references, b.external_references, "order is input-independent");
    }

    /// FR-008: a payload with no links produces no references and does
    /// not fail — the same shape the offline path produces.
    #[test]
    fn m776_empty_links_produces_nothing() {
        let mut c = component();
        let (unmapped, malformed) =
            DepsDevSource::apply_version_info(&mut c, "pypi", &info(vec![]));
        assert!(c.external_references.is_empty());
        assert_eq!((unmapped, malformed), (0, 0));
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod concurrency_tests {
    use super::*;
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Milestone 839 (FR-003a / T016).
    ///
    /// Concurrency introduces exactly one new way to be wrong: results
    /// arriving out of request order and being applied to the wrong
    /// component. A serial loop cannot do that, so no existing test
    /// covers it. This makes later requests finish FIRST, then asserts
    /// every licence landed on its own package.
    #[tokio::test]
    async fn out_of_order_completion_still_pairs_results_correctly() {
        let server = MockServer::start().await;

        // 12 packages — more than the concurrency ceiling of 8, so the
        // work spans two chunks and the second chunk's results
        // interleave with nothing left of the first.
        let names: Vec<String> = (0..12).map(|i| format!("pkg{i:02}")).collect();

        for (i, n) in names.iter().enumerate() {
            // Descending delay: pkg00 waits longest, pkg07 returns
            // almost immediately. Completion order is the reverse of
            // request order within each chunk.
            let delay = std::time::Duration::from_millis(((12 - i) * 20) as u64);
            Mock::given(method("GET"))
                .and(path_regex(format!(r".*/packages/{n}/versions/.*")))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_delay(delay)
                        .set_body_json(serde_json::json!({
                            // The licence names the package, so a
                            // mispairing is visible rather than subtle.
                            "licenses": [format!("LicenseRef-{n}")],
                            "links": [],
                        })),
                )
                .mount(&server)
                .await;
        }

        let client = DepsDevClient::new(std::time::Duration::from_secs(10))
            .with_base_url(format!("{}/v3", server.uri()));
        let source = DepsDevSource::new(client, false);

        let keys: Vec<EnrichmentKey> = names
            .iter()
            .map(|n| EnrichmentKey::from_purl_parts("cargo", None, n, "1.0.0").unwrap())
            .collect();
        let mut progress = ProgressReporter::new(keys.len());
        let got = source.fetch_many(&keys, &mut progress).await;

        assert_eq!(got.len(), keys.len());
        for (k, info) in keys.iter().zip(got) {
            let info = info.unwrap_or_else(|| panic!("{} should have resolved", k.name));
            assert_eq!(
                info.licenses,
                vec![format!("LicenseRef-{}", k.name)],
                "result for {} was paired with the wrong request",
                k.name,
            );
        }
    }

    /// A cached entry and a fetched one must be indistinguishable in
    /// the output, and the cache must not shift the positions of the
    /// entries around it.
    #[tokio::test]
    async fn cache_hits_and_network_misses_interleave_without_shifting() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/fetched/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;
        // Anything not explicitly mocked 404s, standing in for a
        // package deps.dev genuinely does not carry.
        let client = DepsDevClient::new(std::time::Duration::from_secs(10))
            .with_base_url(format!("{}/v3", server.uri()));
        let source = DepsDevSource::new(client, false);

        let mk = |n: &str| EnrichmentKey::from_purl_parts("cargo", None, n, "1.0.0").unwrap();
        let keys = vec![mk("cached"), mk("fetched"), mk("absent")];

        source.cache.lock().unwrap().insert(
            ("cargo".to_string(), "cached".to_string(), "1.0.0".to_string()),
            LookupResult::Found(VersionInfo { licenses: vec!["Apache-2.0".into()], links: vec![] }),
        );

        let mut progress = ProgressReporter::new(keys.len());
        let got = source.fetch_many(&keys, &mut progress).await;

        assert_eq!(got[0].as_ref().unwrap().licenses, vec!["Apache-2.0"], "cache hit");
        assert_eq!(got[1].as_ref().unwrap().licenses, vec!["MIT"], "network hit");
        assert!(got[2].is_none(), "absent package stays absent, and does not fail the scan");
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod batch_tests {
    use super::*;
    use wiremock::matchers::{body_string_contains, method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn src(server: &MockServer, batch: bool) -> DepsDevSource {
        let client = DepsDevClient::new(std::time::Duration::from_secs(10))
            .with_base_url(format!("{}/v3", server.uri()));
        DepsDevSource::new(client, false).with_batch(batch)
    }
    fn keys(names: &[&str]) -> Vec<EnrichmentKey> {
        names
            .iter()
            .map(|n| EnrichmentKey::from_purl_parts("cargo", None, n, "1.0.0").unwrap())
            .collect()
    }
    fn entry(name: &str, licence: Option<&str>) -> serde_json::Value {
        let mut e = serde_json::json!({
            "request": {"versionKey": {"system": "CARGO", "name": name, "version": "1.0.0"}}
        });
        if let Some(l) = licence {
            e["version"] = serde_json::json!({"licenses": [l], "links": []});
        }
        e
    }

    /// T022 / C-2.4. At the shipped batch size this path never runs in
    /// production, so it must be forced by a fixture — an unexercised
    /// defensive path rots, and this one exists only because the page
    /// size is undocumented and may move.
    #[tokio::test]
    async fn pagination_is_followed_to_the_end() {
        let server = MockServer::start().await;
        // Second page first: it matches only when the request body
        // carries the continuation token, so it cannot capture the
        // initial request. Returns "" — the shape that traps a
        // presence check.
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .and(body_string_contains("PAGE2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responses": [entry("b", Some("Apache-2.0"))],
                "nextPageToken": "",
            })))
            .mount(&server)
            .await;
        // First page: matches any batch POST, but only once, so the
        // follow-up request falls through to the mock above.
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responses": [entry("a", Some("MIT"))],
                "nextPageToken": "PAGE2",
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;

        let s = src(&server, true);
        let k = keys(&["a", "b"]);
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_many(&k, &mut p).await;

        // `b` only exists on page two. If pagination stopped early —
        // which a presence check on nextPageToken would do, since the
        // final token is "" and not absent — this is None.
        assert_eq!(got[0].as_ref().unwrap().licenses, vec!["MIT"]);
        assert_eq!(
            got[1].as_ref().unwrap().licenses,
            vec!["Apache-2.0"],
            "second page was not consumed — enrichment stopped early and would have \
             produced a plausible-looking but under-enriched SBOM",
        );
    }

    /// T024 / C-3.1, C-3.3. Responses reordered relative to the
    /// request, one entry carrying no `version` at all.
    #[tokio::test]
    async fn responses_match_by_identity_not_position() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                // Deliberately reversed, with the middle one absent.
                "responses": [
                    entry("z", Some("BSD-3-Clause")),
                    entry("y", None),
                    entry("x", Some("MIT")),
                ],
                "nextPageToken": "",
            })))
            .mount(&server)
            .await;

        let s = src(&server, true);
        let k = keys(&["x", "y", "z"]);
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_many(&k, &mut p).await;

        assert_eq!(got[0].as_ref().unwrap().licenses, vec!["MIT"], "x");
        assert!(got[1].is_none(), "y has no data upstream and must stay unenriched");
        assert_eq!(got[2].as_ref().unwrap().licenses, vec!["BSD-3-Clause"], "z");
    }

    /// Issue #927 (m923) — FR-007a / SC-005a / C-6. **Count attempts, not
    /// output.**
    ///
    /// A circuit breaker that was never wired in produces byte-identical
    /// documents: every chunk tries batch, fails, falls back, and the
    /// content is correct either way. So the only thing that can tell you
    /// whether the breaker exists is how many times the endpoint was hit.
    ///
    /// Three chunks' worth of work with a persistently failing endpoint
    /// must produce exactly ONE batch attempt. Before this change it
    /// produced one per chunk.
    #[tokio::test]
    async fn batch_chunks_after_the_first_run_concurrently() {
        // #929: chunks were grouped by CONCURRENT_REQUESTS and then
        // awaited one at a time, so effective concurrency was 1. With a
        // 300 ms endpoint and nine chunks, sequential takes >= 2.7 s; the
        // probe chunk plus one concurrent group of eight takes ~0.6 s.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"responses": [], "nextPageToken": ""}))
                    .set_delay(std::time::Duration::from_millis(300)),
            )
            .mount(&server)
            .await;
        let n = super::super::deps_dev_batch::BATCH_SIZE * 9;
        let names: Vec<String> = (0..n).map(|i| format!("c{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let k = keys(&refs);

        let s = src(&server, true);
        let mut p = ProgressReporter::new(k.len());
        let started = std::time::Instant::now();
        let _ = s.fetch_many(&k, &mut p).await;
        let elapsed = started.elapsed();

        let posts = server
            .received_requests()
            .await
            .expect("recorded requests")
            .iter()
            .filter(|r| r.url.path().ends_with("/versionbatch"))
            .count();
        assert_eq!(posts, 9, "one request per chunk");
        // The bound is set below what sequential execution can achieve
        // (nine 300 ms responses cannot finish in under 2.7 s), not near the
        // ideal ~0.6 s. 1.5 s failed on loaded hosts with correct code
        // (1.81 s on a macos-latest runner, 1.91 s in a local pre-PR gate),
        // while 2.4 s still fails any sequential implementation.
        assert!(
            elapsed < std::time::Duration::from_millis(2400),
            "nine 300 ms chunks took {elapsed:?}; sequential is >= 2.7 s",
        );
    }

    #[tokio::test]
    async fn a_persistent_batch_failure_is_attempted_exactly_once() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/.*/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;

        // More keys than one batch holds, so a per-chunk retry would be
        // visible as more than one POST.
        let names: Vec<String> = (0..super::super::deps_dev_batch::BATCH_SIZE * 3 - 1)
            .map(|i| format!("p{i}"))
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let k = keys(&refs);

        let s = src(&server, true);
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_many(&k, &mut p).await;

        let posts = server
            .received_requests()
            .await
            .expect("recorded requests")
            .iter()
            .filter(|r| r.url.path().ends_with("/versionbatch"))
            .count();

        assert_eq!(
            posts, 1,
            "the batch endpoint must be attempted exactly once before the circuit \
             opens; {posts} attempts means the breaker is not wired in and each \
             chunk is retrying",
        );

        // And the fallback still did its job — speed, not coverage.
        assert!(
            got.iter().all(|r| r.is_some()),
            "every key must still be enriched via the per-component fallback",
        );
    }

    /// Issue #927 (m923) — FR-007 / C-7. The trip must still record the
    /// degradation, so a consumer reading the document later learns the
    /// fast path was unavailable.
    ///
    /// The breaker skips work; it must not skip the reporting. Counted via
    /// `batch_fallbacks`, which is what the degradation record is derived
    /// from.
    #[tokio::test]
    async fn a_trip_still_reports_the_degradation() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/.*/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;

        let names: Vec<String> = (0..super::super::deps_dev_batch::BATCH_SIZE * 2)
            .map(|i| format!("q{i}"))
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let k = keys(&refs);

        let s = src(&server, true);
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_many(&k, &mut p).await;

        assert!(
            s.batch_fallbacks.load(Ordering::Relaxed) > 0,
            "the fallback counter feeds the degradation record; a trip that \
             skipped it would leave the document claiming nothing went wrong",
        );
        assert!(
            got.iter().all(|r| r.is_some()),
            "C-5: a trip costs speed, not coverage",
        );
    }

    /// Issue #927 (m923) — FR-002 / C-2. **The property that licenses the
    /// default flip.**
    ///
    /// The existing `batch_failure_falls_back_and_content_is_unchanged`
    /// covers the FAILURE path: batch dies, work falls back, content
    /// survives. This covers the success path, which is the one a default
    /// scan takes: batch WORKS, and its content equals what the
    /// per-component path would have produced.
    ///
    /// Without this, "faster" would be an argument for changing a default
    /// without anything asserting the two paths agree — and if they ever
    /// disagree, the faster one is not a valid default regardless of its
    /// speed.
    #[tokio::test]
    async fn both_paths_produce_the_same_content_when_batch_succeeds() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responses": [
                    entry("a", Some("MIT")),
                    entry("b", None),
                    entry("c", Some("BSD-3-Clause")),
                ]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/a/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/b/versions/.*"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/c/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["BSD-3-Clause"], "links": [],
            })))
            .mount(&server)
            .await;

        let k = keys(&["a", "b", "c"]);
        let batched = {
            let s = src(&server, true);
            let mut p = ProgressReporter::new(k.len());
            s.fetch_many(&k, &mut p).await
        };
        let direct = {
            let s = src(&server, false);
            let mut p = ProgressReporter::new(k.len());
            s.fetch_many(&k, &mut p).await
        };

        assert_eq!(batched.len(), direct.len(), "both paths cover every key");
        for (i, (b, d)) in batched.iter().zip(direct.iter()).enumerate() {
            assert_eq!(
                b.as_ref().map(|v| v.licenses.clone()),
                d.as_ref().map(|v| v.licenses.clone()),
                "key {i}: batched and per-component licences differ — the paths \
                 are not equivalent, so the faster one cannot be the default",
            );
            assert_eq!(
                b.is_some(),
                d.is_some(),
                "key {i}: one path enriched it and the other did not",
            );
        }

        // And the comparison is not vacuous: something was actually enriched,
        // and something was actually left unenriched.
        assert!(
            batched.iter().any(|r| r.is_some()),
            "no key was enriched — this asserted nothing"
        );
        assert!(
            batched.iter().any(|r| r.is_none()),
            "no key was left unenriched — the agreement on absence is untested"
        );
    }

    /// T027 / C-4.1, C-4.2, C-4.4. A failing batch must not fail the
    /// scan, and must produce the same content the per-component path
    /// would have.
    #[tokio::test]
    async fn batch_failure_falls_back_and_content_is_unchanged() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/.*/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;

        let k = keys(&["a", "b", "c"]);
        let batched = {
            let s = src(&server, true);
            let mut p = ProgressReporter::new(k.len());
            s.fetch_many(&k, &mut p).await
        };
        let direct = {
            let s = src(&server, false);
            let mut p = ProgressReporter::new(k.len());
            s.fetch_many(&k, &mut p).await
        };

        for (i, r) in batched.iter().enumerate() {
            assert_eq!(
                r.as_ref().map(|v| v.licenses.clone()),
                direct[i].as_ref().map(|v| v.licenses.clone()),
                "fallback content must equal the per-component path for key {i}",
            );
        }
        assert!(batched.iter().all(|r| r.is_some()), "the scan completes with full enrichment");
    }

    /// Issue #927 (m923) — FR-007b / SC-005b / T016. **The operator-facing
    /// half of the trip.**
    ///
    /// `a_trip_still_reports_the_degradation` covers the counter, which is
    /// what the document-scope record is derived from and therefore what a
    /// consumer reads *later*. This covers the other audience: someone
    /// watching a scan that just got slower, who needs to be told why while
    /// it is happening. Different channels; a change can break one without
    /// touching the other.
    ///
    /// Captured through a `#[cfg(test)]` sink rather than a `tracing`
    /// subscriber. A thread-local `set_default` subscriber comes back empty
    /// here depending on which other tests share the binary — measured, not
    /// assumed: this test passed alone and failed three times out of three
    /// under `--bin waybill enrich::`. m774 hit the same thing and reached
    /// the same remedy.
    #[tokio::test]
    async fn a_trip_says_so_in_the_log() {
        struct SinkGuard;
        impl Drop for SinkGuard {
            fn drop(&mut self) {
                *BATCH_TRIP_SINK.lock().expect("sink mutex") = None;
            }
        }

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/.*/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;

        let _guard = SinkGuard;
        *BATCH_TRIP_SINK.lock().expect("sink mutex") = Some((format!("{}/v3", server.uri()), Vec::new()));

        // Three chunks: a message emitted per failing chunk instead of per
        // trip would show up as three entries.
        let names: Vec<String> = (0..super::super::deps_dev_batch::BATCH_SIZE * 3)
            .map(|i| format!("l{i}"))
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let k = keys(&refs);

        let s = src(&server, true);
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_many(&k, &mut p).await;

        let emitted = BATCH_TRIP_SINK
            .lock()
            .expect("sink mutex")
            .clone()
            .expect("sink was installed")
            .1;

        assert_eq!(
            emitted.len(),
            1,
            "the trip must be announced exactly once — {} emissions means the \
             operator gets one line per failing chunk, which on a large scan is \
             the log spam the circuit breaker exists to avoid",
            emitted.len(),
        );
        assert!(
            BATCH_TRIP_WARNING.contains("batch endpoint failed"),
            "the message must name the cause",
        );
        assert!(
            BATCH_TRIP_WARNING.contains("Enrichment content is unaffected"),
            "the message must say the slowdown is not a correctness problem, or \
             an operator reads it as data loss",
        );
        assert!(
            got.iter().all(|r| r.is_some()),
            "and the fallback still enriched everything",
        );
    }

    /// Issue #927 (m923) — SC-005c. **The bound must not grow with the
    /// repository.**
    ///
    /// `a_persistent_batch_failure_is_attempted_exactly_once` proves one
    /// attempt at one size. That is consistent with a breaker that resets
    /// per concurrency group, which would still be O(1) at three chunks and
    /// O(n) at thirty. Running the identical scenario at two sizes is what
    /// separates "one attempt" from "one attempt per group".
    ///
    /// Asserted rather than measured against the live endpoint, because a
    /// live measurement would depend on deps.dev actually failing.
    #[tokio::test]
    async fn the_attempt_bound_does_not_grow_with_repository_size() {
        for chunks in [3usize, 10usize] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/v3alpha/versionbatch"))
                .respond_with(ResponseTemplate::new(503))
                .mount(&server)
                .await;
            Mock::given(method("GET"))
                .and(path_regex(r".*/packages/.*/versions/.*"))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "licenses": ["MIT"], "links": [],
                })))
                .mount(&server)
                .await;

            let names: Vec<String> = (0..super::super::deps_dev_batch::BATCH_SIZE * chunks)
                .map(|i| format!("s{i}"))
                .collect();
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            let k = keys(&refs);

            let s = src(&server, true);
            let mut p = ProgressReporter::new(k.len());
            let got = s.fetch_many(&k, &mut p).await;

            let posts = server
                .received_requests()
                .await
                .expect("recorded requests")
                .iter()
                .filter(|r| r.url.path().ends_with("/versionbatch"))
                .count();

            assert_eq!(
                posts, 1,
                "{chunks} chunks produced {posts} batch attempts; the bound is one \
                 per scan regardless of size, and a count that tracks the chunk \
                 count means the breaker resets somewhere it should not",
            );
            assert!(
                got.iter().all(|r| r.is_some()),
                "{chunks} chunks: coverage must survive the trip",
            );
        }
    }

}

/// #1094 — what the per-component path persists, and what it counts as a
/// transport failure.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod persistence_tests {
    use super::*;
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn key(name: &str) -> EnrichmentKey {
        EnrichmentKey::from_purl_parts("cargo", None, name, "1.0.0").unwrap()
    }

    async fn mount(server: &MockServer, name: &str, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path_regex(format!(r"/packages/{name}/versions/")))
            .respond_with(response)
            .mount(server)
            .await;
    }

    /// Spec 1971: a cached answer for a name is not applied to a workspace
    /// crate of that name, offline or online.
    #[tokio::test]
    async fn s1971_a_cached_answer_is_not_applied_to_a_workspace_crate() {
        let server = MockServer::start().await;
        let dir = tempfile::tempdir().unwrap();
        let client = DepsDevClient::new(std::time::Duration::from_secs(5)).with_base_url(format!("{}/v3", server.uri()));
        let mut source = DepsDevSource::new(client, true);
        source.disk = super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());
        source.disk.put(&key("xtask"), &Some(VersionInfo { licenses: vec!["MIT".into()], links: vec![] }), 3600);
        let mut workspace = super::tests::make_component("pkg:cargo/xtask@1.0.0");
        workspace.source_type = Some("workspace".into());
        let mut cs = vec![workspace, super::tests::make_component("pkg:cargo/xtask@1.0.0")];
        enrich_components(&source, &mut cs, EnrichmentPass::Initial).await;
        assert!(cs[0].licenses.is_empty(), "the workspace crate takes nothing from the cache");
        assert!(!cs[1].licenses.is_empty(), "control: the crates.io crate of that name is served from it");
        // Offline with a cache the pass plans its keys, so the gate runs; it
        // records nothing offline, as for every other `not-queried:`.
        assert!(
            !cs[0].extra_annotations.contains_key(super::super::deps_dev_outcome::OUTCOME_ANNOTATION),
            "no C191 offline"
        );
    }

    /// Spec 1978 (R5): an npm or pypi artifact a reader records as coming
    /// from git or a URL takes nothing cached under its name; a registry
    /// artifact of the same name does.
    #[tokio::test]
    async fn s1978_a_cached_answer_is_not_applied_to_a_non_registry_artifact() {
        let server = MockServer::start().await;
        let dir = tempfile::tempdir().unwrap();
        let client = DepsDevClient::new(std::time::Duration::from_secs(5)).with_base_url(format!("{}/v3", server.uri()));
        let mut source = DepsDevSource::new(client, true);
        source.disk = super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());
        let answer = Some(VersionInfo { licenses: vec!["MIT".into()], links: vec![] });
        for eco in ["npm", "pypi"] {
            source.disk.put(&EnrichmentKey::from_purl_parts(eco, None, "waybill-fixture-x", "1.0.0").unwrap(), &answer, 3600);
        }
        let mut cs = vec![
            super::tests::make_component("pkg:npm/waybill-fixture-x@1.0.0?vcs_url=git%2Bhttps%3A%2F%2Fexample.invalid%2Fx.git%40abc"),
            super::tests::make_component("pkg:pypi/waybill-fixture-x@1.0.0?download_url=https%3A%2F%2Fexample.invalid%2Fx-1.0.0.tar.gz"),
            super::tests::make_component("pkg:npm/waybill-fixture-x@1.0.0"),
            super::tests::make_component("pkg:pypi/waybill-fixture-x@1.0.0"),
        ];
        let mut sourced = super::tests::make_component("pkg:pypi/waybill-fixture-x@1.0.0");
        sourced.source_type = Some("git".into());
        cs.push(sourced);
        enrich_components(&source, &mut cs, EnrichmentPass::Initial).await;
        for i in [0, 1, 4] {
            assert!(cs[i].licenses.is_empty(), "{}: a non-registry artifact takes nothing", cs[i].purl.as_str());
        }
        for i in [2, 3] {
            assert!(!cs[i].licenses.is_empty(), "control: {} is served", cs[i].purl.as_str());
        }
    }

    /// Spec 1991 (research R2): offline, a disk-cache answer is recorded in
    /// C340 with when it was fetched, by the fields it changed, in both
    /// passes; online, the same hit records nothing (FR-003).
    #[tokio::test]
    async fn s1991_an_offline_disk_answer_is_recorded() {
        let server = MockServer::start().await;
        let dir = tempfile::tempdir().unwrap();
        let answer = Some(VersionInfo {
            licenses: vec!["MIT".into()],
            links: vec![super::super::deps_dev_client::Link { label: "SOURCE_REPO".into(), url: "https://example.invalid/x".into() }],
        });
        let key = EnrichmentKey::from_purl_parts("cargo", None, "waybill-fixture-x", "1.0.0").unwrap();
        let mut seed = DepsDevSource::new(DepsDevClient::new(std::time::Duration::from_secs(5)), true);
        seed.disk = super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());
        seed.disk.put(&key, &answer, 3600);
        let (_, fetched_at) = seed.disk.get_with_fetched(&key).unwrap();
        let fetched = rfc3339(fetched_at).unwrap();
        for offline in [true, false] {
            let client = DepsDevClient::new(std::time::Duration::from_secs(5)).with_base_url(format!("{}/v3", server.uri()));
            let mut source = DepsDevSource::new(client, offline).with_batch(false);
            source.disk = super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());
            for pass in [EnrichmentPass::Initial, EnrichmentPass::PostGraph] {
                let mut cs = vec![super::tests::make_component("pkg:cargo/waybill-fixture-x@1.0.0")];
                enrich_components(&source, &mut cs, pass).await;
                assert!(!cs[0].licenses.is_empty(), "offline {offline}, {pass:?}: the answer is applied");
                let got = cs[0].extra_annotations.get(crate::scan_fs::package_db::host_cache_facts::KEY).cloned();
                if offline {
                    assert_eq!(
                        got,
                        Some(serde_json::json!([{"cache": "deps-dev", "fields": ["deps-dev-match", "external-references", "licenses"], "fetched": fetched}])),
                        "{pass:?}"
                    );
                } else {
                    assert_eq!(got, None, "online, {pass:?}: a disk hit records nothing");
                }
            }
        }
    }

    async fn source(server: &MockServer, disk_root: &std::path::Path) -> DepsDevSource {
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", server.uri()));
        let mut source = DepsDevSource::new(client, false).with_batch(false);
        source.disk = super::super::deps_dev_disk_cache::DepsDevDiskCache::at(disk_root.to_path_buf());
        source
    }

    #[tokio::test]
    async fn only_answers_reach_the_disk_cache() {
        let server = MockServer::start().await;
        mount(&server, "known", ResponseTemplate::new(200)
            .set_body_json(serde_json::json!({ "licenses": ["MIT"], "links": [] }))).await;
        mount(&server, "absent", ResponseTemplate::new(404)).await;
        mount(&server, "flaky", ResponseTemplate::new(503)).await;
        let dir = tempfile::tempdir().unwrap();
        let source = source(&server, dir.path()).await;

        let keys = vec![key("known"), key("absent"), key("flaky")];
        let mut p = ProgressReporter::new(keys.len());
        source.fetch_many(&keys, &mut p).await;

        assert!(matches!(source.disk.get(&key("known")), Some(Some(_))));
        assert!(
            matches!(source.disk.get(&key("absent")), Some(None)),
            "a 404 is deps.dev saying it has no such version: an answer, cached as an absence"
        );
        assert!(
            source.disk.get(&key("flaky")).is_none(),
            "a 503 said nothing about the package and must not be cached as an absence"
        );
    }

    #[tokio::test]
    async fn an_unknown_package_is_not_a_transport_failure() {
        // Counted as one, a scan of packages deps.dev does not carry would
        // be recorded as `wholly-unavailable`.
        let server = MockServer::start().await;
        mount(&server, "private-a", ResponseTemplate::new(404)).await;
        mount(&server, "private-b", ResponseTemplate::new(404)).await;
        let dir = tempfile::tempdir().unwrap();
        let source = source(&server, dir.path()).await;

        let keys = vec![key("private-a"), key("private-b")];
        let mut p = ProgressReporter::new(keys.len());
        let got = source.fetch_many(&keys, &mut p).await;

        assert!(got.iter().all(Option::is_none));
        assert_eq!(source.transport_errors.load(Ordering::Relaxed), 0);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod offline_tests {
    use super::*;
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// T039 / C-5.1 + C-5.2. Under `--offline` a populated cache is
    /// still served — a local file read is not a network request — but
    /// nothing is issued, and an entry the cache lacks simply stays
    /// unenriched instead of triggering a fetch.
    #[tokio::test]
    async fn offline_serves_cache_and_issues_nothing() {
        let server = MockServer::start().await;
        // Any request at all is a failure of C-5.1. Mounting a mock
        // that would succeed makes the assertion meaningful: if a
        // request were issued, `absent` would come back enriched.
        Mock::given(method("GET"))
            .and(path_regex(r".*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["SHOULD-NOT-APPEAR"], "links": [],
            })))
            .mount(&server)
            .await;

        // Rooted directly, not through `WAYBILL_DEPS_DEV_CACHE_DIR`: the
        // env var is process-wide, and a concurrent test that set it
        // could hand this one a directory it then deletes.
        let dir = tempfile::tempdir().unwrap();
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", server.uri()));
        let mut source = DepsDevSource::new(client, true);
        source.disk =
            super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());

        let cached = EnrichmentKey::from_purl_parts("cargo", None, "cached", "1.0.0").unwrap();
        let absent = EnrichmentKey::from_purl_parts("cargo", None, "absent", "1.0.0").unwrap();
        source.disk.put(
            &cached,
            &Some(VersionInfo { licenses: vec!["MIT".into()], links: vec![] }),
            3600,
        );

        let keys = vec![cached, absent];
        let mut p = ProgressReporter::new(keys.len());
        let got = source.fetch_many(&keys, &mut p).await;

        assert_eq!(
            got[0].as_ref().unwrap().licenses,
            vec!["MIT"],
            "a cached entry is served under --offline",
        );
        assert!(
            got[1].is_none(),
            "an uncached entry stays unenriched — a cache miss under --offline must not \
             become a fetch",
        );
        assert_eq!(
            server.received_requests().await.unwrap().len(),
            0,
            "C-5.1: no request of any kind may be issued under --offline",
        );
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod idempotency_tests {
    use super::*;
    use crate::enrich::deps_dev_client::Link;

    fn component() -> ResolvedComponent {
        super::tests::make_component("pkg:cargo/serde@1.0.0")
    }

    /// Milestone 842. The licence pass now runs twice — once before
    /// dep-graph expansion and once after, so components the graph
    /// contributes get licensed too. That is only safe because
    /// applying the same payload twice is a no-op.
    ///
    /// It already was: licences are deduped inline and external
    /// references by `normalize_external_references`, which
    /// `apply_version_info` calls on the way out. Nothing was added to
    /// make this true. The test exists because nothing *asserted* it
    /// either, and the second pass now depends on it — a future change
    /// to either dedup would break enrichment silently, duplicating
    /// references on every already-enriched component.
    #[test]
    fn applying_the_same_payload_twice_changes_nothing() {
        let info = VersionInfo {
            licenses: vec!["MIT".into(), "Apache-2.0".into()],
            links: vec![
                Link { label: "SOURCE_REPO".into(), url: "https://github.com/serde-rs/serde".into() },
                Link { label: "HOMEPAGE".into(), url: "https://serde.rs".into() },
            ],
        };
        let mut c = component();
        DepsDevSource::apply_version_info(&mut c, "cargo", &info);
        let after_first = (c.licenses.len(), c.external_references.len());
        assert!(after_first.0 > 0 && after_first.1 > 0, "first pass must do something");

        DepsDevSource::apply_version_info(&mut c, "cargo", &info);
        assert_eq!(
            (c.licenses.len(), c.external_references.len()),
            after_first,
            "second application duplicated data — the post-graph pass would then \
             duplicate every already-enriched component's references",
        );
    }

    /// A component that already carries a reference from another
    /// source must not get a second copy from deps.dev.
    #[test]
    fn an_existing_reference_is_not_duplicated() {
        let mut c = component();
        c.external_references.push(ExternalReference {
            ref_type: "vcs".into(),
            url: "https://github.com/serde-rs/serde".into(),
        });
        let before = c.external_references.len();
        DepsDevSource::apply_version_info(
            &mut c,
            "cargo",
            &VersionInfo {
                licenses: vec![],
                links: vec![Link {
                    label: "SOURCE_REPO".into(),
                    url: "https://github.com/serde-rs/serde".into(),
                }],
            },
        );
        assert_eq!(c.external_references.len(), before);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod throttle_tests {
    //! Issue #845 — `throttled` gets a producer.
    //!
    //! The mode has been in catalog row C158's closed vocabulary since
    //! milestone 839 with nothing able to set it, because the client turned
    //! every non-success response into one error string. These tests pin the
    //! distinction that unblocked it: a literal 429 records `throttled`, and
    //! nothing else does.

    use super::*;
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Returns the server alongside the source: the caller must hold it for
    /// the duration of the fetch, because dropping a `MockServer` closes its
    /// port and the request would fail as a connection error rather than as
    /// the status under test.
    async fn source_against(status: u16) -> (MockServer, DepsDevSource) {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r".*"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", server.uri()));
        let source = DepsDevSource::new(client, false).with_disk_cache(false, None);
        (server, source)
    }

    async fn fetch_one(source: &DepsDevSource) {
        let key = EnrichmentKey::from_purl_parts("cargo", None, "anything", "1.0.0").unwrap();
        let keys = vec![key];
        let mut p = ProgressReporter::new(keys.len());
        let _ = source.fetch_many(&keys, &mut p).await;
    }

    #[tokio::test]
    async fn http_429_is_counted_as_a_throttle() {
        let (_server, source) = source_against(429).await;
        fetch_one(&source).await;
        // Control: the request actually failed. Without this, a zero
        // throttle count could mean "no 429 seen" or "nothing was tried".
        assert_eq!(
            source.transport_errors.load(Ordering::Relaxed),
            1,
            "the fetch should have failed against a 429",
        );
        assert_eq!(
            source.throttle_errors.load(Ordering::Relaxed),
            1,
            "a literal 429 must be recognised as throttling",
        );
    }

    /// The guard that makes the mode trustworthy: a server error is a
    /// transport failure and NOT a throttle. A consumer seeing `throttled`
    /// will back off, and doing that on evidence that said "the service was
    /// down" is the failure this mode was withheld to avoid.
    #[tokio::test]
    async fn http_500_is_a_transport_error_but_not_a_throttle() {
        let (_server, source) = source_against(500).await;
        fetch_one(&source).await;
        assert_eq!(
            source.transport_errors.load(Ordering::Relaxed),
            1,
            "a 500 is still a transport error",
        );
        assert_eq!(
            source.throttle_errors.load(Ordering::Relaxed),
            0,
            "only a 429 may set the throttle counter",
        );
    }

    #[test]
    fn throttled_mode_carries_its_wire_string_and_sorts_with_the_others() {
        use crate::enrich::degradation::{DegradationMode, DegradationRecord};
        assert_eq!(DegradationMode::Throttled.as_str(), "throttled");
        // FR-017c: every mode that occurred, in deterministic order.
        let mut r = DegradationRecord::new();
        r.record(DegradationMode::WhollyUnavailable);
        r.record(DegradationMode::Throttled);
        r.record(DegradationMode::BatchUnavailable);
        assert_eq!(
            r.annotation_value().unwrap(),
            "batch-unavailable,throttled,wholly-unavailable;unenriched=0",
        );
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod pass_stats_tests {
    use super::*;
    use super::tests::make_component;
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    async fn server_with_one_package() -> MockServer {
        let server = MockServer::start().await;
        // `fetched` resolves; anything unmocked 404s, standing in for a
        // package deps.dev does not carry.
        Mock::given(method("GET"))
            .and(path_regex(r".*/packages/fetched/versions/.*"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "licenses": ["MIT"], "links": [],
            })))
            .mount(&server)
            .await;
        server
    }

    fn components() -> Vec<ResolvedComponent> {
        vec![
            make_component("pkg:cargo/fetched@1.0.0"),
            make_component("pkg:cargo/absent@1.0.0"),
        ]
    }

    /// #877 items 2 and 3. The second pass is served entirely from the
    /// in-memory cache. Before, it reported the first pass's lookups
    /// again (`network_lookups` was cumulative) and `cache_hits=0`
    /// (derived from that cumulative figure).
    #[tokio::test]
    async fn each_pass_reports_its_own_lookups_and_hits() {
        let server = server_with_one_package().await;
        let client = DepsDevClient::new(std::time::Duration::from_secs(10))
            .with_base_url(format!("{}/v3", server.uri()));
        let source = DepsDevSource::new(client, false);
        let mut comps = components();

        let (_, _, _, first) =
            enrich_components(&source, &mut comps, EnrichmentPass::Initial).await;
        assert_eq!(
            first,
            PassStats {
                attempted: 2,
                cache_hits: 0,
                network_lookups: 2,
                unqueried_offline: 0,
                matched: 1,
                enriched: 1,
            },
        );

        let (_, _, _, second) =
            enrich_components(&source, &mut comps, EnrichmentPass::PostGraph).await;
        assert_eq!(
            second,
            PassStats {
                attempted: 2,
                cache_hits: 2,
                network_lookups: 0,
                unqueried_offline: 0,
                // Still matched — the cache holds the record — but
                // nothing new to add.
                matched: 1,
                enriched: 0,
            },
        );
        assert_eq!(server.received_requests().await.unwrap().len(), 2);
    }

    /// #877 item 2. Under `--offline` with a disk cache enabled, nothing
    /// is requested, so nothing may be reported as a network lookup.
    #[tokio::test]
    async fn offline_reports_no_network_lookups() {
        let server = server_with_one_package().await;
        // An enabled disk cache is what keeps `--offline` from skipping
        // the phase outright; pointed at an empty dir, it serves nothing.
        let dir = tempfile::tempdir().unwrap();
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", server.uri()));
        let mut source = DepsDevSource::new(client, true);
        source.disk =
            super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());
        let mut comps = components();

        let (_, _, _, stats) =
            enrich_components(&source, &mut comps, EnrichmentPass::Initial).await;
        assert_eq!(
            stats,
            PassStats {
                attempted: 2,
                cache_hits: 0,
                network_lookups: 0,
                unqueried_offline: 2,
                matched: 0,
                enriched: 0,
            },
        );
        assert_eq!(server.received_requests().await.unwrap().len(), 0);
    }
}

// Milestone 1067 (#1058), FR-010: an outcome of "absent" must mean deps.dev
// said so. Batch slots the response did not answer, and repeated coordinates
// in one chunk, used to be recorded and cached as absences.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m1067_absence_tests {
    use super::*;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn key(name: &str) -> EnrichmentKey {
        EnrichmentKey::from_purl_parts("cargo", None, name, "1.0.0").unwrap()
    }
    fn entry(name: &str, licence: Option<&str>) -> serde_json::Value {
        let mut e = serde_json::json!({
            "request": {"versionKey": {"system": "CARGO", "name": name, "version": "1.0.0"}}
        });
        if let Some(l) = licence {
            e["version"] = serde_json::json!({"licenses": [l], "links": []});
        }
        e
    }
    fn batched_source(server: &MockServer, disk_root: &std::path::Path) -> DepsDevSource {
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", server.uri()));
        let mut source = DepsDevSource::new(client, false).with_batch(true);
        source.disk =
            super::super::deps_dev_disk_cache::DepsDevDiskCache::at(disk_root.to_path_buf());
        source
    }
    async fn batch_answers(server: &MockServer, entries: Vec<serde_json::Value>) {
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responses": entries,
                "nextPageToken": "",
            })))
            .mount(server)
            .await;
    }

    /// T002: a slot the batch response never answered is not an absence.
    #[tokio::test]
    async fn an_unanswered_slot_is_not_cached_as_absent() {
        let server = MockServer::start().await;
        batch_answers(&server, vec![entry("x", Some("MIT"))]).await;
        Mock::given(method("GET"))
            .and(path_regex(r"/packages/y/versions/"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let s = batched_source(&server, dir.path());
        let k = vec![key("x"), key("y")];
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_results(&k, &mut p).await;

        assert!(matches!(got[0], LookupResult::Found(_)), "{:?}", got[0]);
        assert!(matches!(got[1], LookupResult::Failed), "{:?}", got[1]);
        assert!(
            s.disk.get(&key("y")).is_none(),
            "nothing was learnt about y, so nothing may be cached"
        );
    }

    /// T003: a coordinate requested twice in one chunk is sent once and both
    /// positions get the answer.
    #[tokio::test]
    async fn a_duplicate_coordinate_is_sent_once_and_answered_twice() {
        let server = MockServer::start().await;
        batch_answers(&server, vec![entry("serde", Some("MIT"))]).await;
        let dir = tempfile::tempdir().unwrap();
        let s = batched_source(&server, dir.path());
        let k = vec![key("serde"), key("serde")];
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_results(&k, &mut p).await;

        assert!(got.iter().all(|r| matches!(r, LookupResult::Found(_))), "{got:?}");
        let sent: Vec<String> = server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path().ends_with("/versionbatch"))
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .collect();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].matches("\"serde\"").count(), 1, "sent once: {}", sent[0]);
        assert!(matches!(s.disk.get(&key("serde")), Some(Some(_))));
    }

    /// T003a: deps.dev merges two spellings of one package sent together and
    /// answers only one (measured). The other is retried per key, once.
    #[tokio::test]
    async fn a_merged_spelling_is_retried_per_key() {
        let server = MockServer::start().await;
        batch_answers(&server, vec![entry("a", Some("MIT"))]).await;
        Mock::given(method("GET"))
            .and(path_regex(r"/packages/b/versions/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({ "licenses": ["Apache-2.0"], "links": [] }),
            ))
            .expect(1)
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let s = batched_source(&server, dir.path());
        let k = vec![key("a"), key("b")];
        let mut p = ProgressReporter::new(k.len());
        let got = s.fetch_results(&k, &mut p).await;

        assert!(matches!(&got[1], LookupResult::Found(v) if v.licenses == vec!["Apache-2.0"]), "{got:?}");
        assert!(!matches!(s.disk.get(&key("b")), Some(None)), "never cached as absent");
    }
}

// Milestone 1067 (#1058) US1 — each looked-up component carries the reason
// deps.dev did not enrich it (C191), and nothing when it matched.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod outcome_tests {
    use super::tests::make_component;
    use super::*;
    use crate::enrich::deps_dev_outcome::OUTCOME_ANNOTATION;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn outcome(c: &ResolvedComponent) -> Option<&str> {
        c.extra_annotations.get(OUTCOME_ANNOTATION).and_then(|v| v.as_str())
    }
    fn item(name: &str, licences: Option<&[&str]>) -> serde_json::Value {
        let mut e = serde_json::json!({
            "request": {"versionKey": {"system": "CARGO", "name": name, "version": "1.0.0"}}
        });
        if let Some(l) = licences {
            e["version"] = serde_json::json!({"licenses": l, "links": []});
        }
        e
    }
    async fn get(server: &MockServer, name: &str, status: u16, licences: &[&str]) {
        Mock::given(method("GET"))
            .and(path_regex(format!(r"/packages/{name}/versions/")))
            .respond_with(
                ResponseTemplate::new(status)
                    .set_body_json(serde_json::json!({"licenses": licences, "links": []})),
            )
            .mount(server)
            .await;
    }
    fn source(server: &MockServer, offline: bool, batch: bool) -> DepsDevSource {
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", server.uri()));
        DepsDevSource::new(client, offline).with_batch(batch)
    }
    fn components() -> Vec<ResolvedComponent> {
        let mut declined_with_lockfile_licence = make_component("pkg:cargo/declined2@1.0.0");
        declined_with_lockfile_licence
            .licenses
            .push(SpdxExpression::try_canonical("MIT").unwrap());
        vec![
            make_component("pkg:cargo/found@1.0.0"),
            make_component("pkg:cargo/empty@1.0.0"),
            make_component("pkg:cargo/absent@1.0.0"),
            make_component("pkg:cargo/declined@1.0.0"),
            declined_with_lockfile_licence,
            make_component("pkg:cargo/broken@1.0.0"),
            make_component("pkg:deb/debian/zlib@1.0.0"),
        ]
    }
    const EXPECTED: [Option<&str>; 7] = [
        None,
        None, // matched with nothing to add (FR-003)
        Some("absent"),
        Some("declined-invalid-license"),
        Some("declined-invalid-license"), // already licensed (analysis U2)
        Some("transport-failure"),
        None, // unsupported ecosystem: C192 only (FR-002a)
    ];

    fn assert_outcomes(cs: &[ResolvedComponent]) {
        let got: Vec<Option<&str>> = cs.iter().map(outcome).collect();
        assert_eq!(got, EXPECTED);
        for c in cs {
            let all = serde_json::to_string(&c.extra_annotations).unwrap();
            assert!(!all.contains("non-standard"), "upstream text leaked: {all}");
        }
    }

    /// T006, per-key path.
    #[tokio::test]
    async fn per_key_outcomes() {
        let server = MockServer::start().await;
        get(&server, "found", 200, &["MIT"]).await;
        get(&server, "empty", 200, &[]).await;
        get(&server, "declined", 200, &["non-standard"]).await;
        get(&server, "declined2", 200, &["non-standard"]).await;
        get(&server, "broken", 500, &[]).await;
        // `absent` is unmocked: wiremock answers 404.
        let mut cs = components();
        enrich_components(&source(&server, false, false), &mut cs, EnrichmentPass::Initial).await;
        assert_outcomes(&cs);
    }

    /// T006, batch path: an item without `version` is absent, and a slot
    /// the batch never answered falls back to a GET that fails.
    #[tokio::test]
    async fn batch_outcomes() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responses": [
                    item("found", Some(&["MIT"])),
                    item("empty", Some(&[])),
                    item("absent", None),
                    item("declined", Some(&["non-standard"])),
                    item("declined2", Some(&["non-standard"])),
                ],
                "nextPageToken": "",
            })))
            .mount(&server)
            .await;
        get(&server, "broken", 500, &[]).await;
        let mut cs = components();
        enrich_components(&source(&server, false, true), &mut cs, EnrichmentPass::Initial).await;
        assert_outcomes(&cs);
    }

    /// T006, batch endpoint down: every key falls back per key.
    #[tokio::test]
    async fn batch_failure_falls_back_with_the_same_outcomes() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        get(&server, "found", 200, &["MIT"]).await;
        get(&server, "empty", 200, &[]).await;
        get(&server, "declined", 200, &["non-standard"]).await;
        get(&server, "declined2", 200, &["non-standard"]).await;
        get(&server, "broken", 500, &[]).await;
        let mut cs = components();
        enrich_components(&source(&server, false, true), &mut cs, EnrichmentPass::Initial).await;
        assert_outcomes(&cs);
    }

    /// T007: the final pass's outcome is the one kept.
    #[tokio::test]
    async fn a_later_match_clears_an_earlier_outcome() {
        let first = MockServer::start().await; // 404s everything
        let second = MockServer::start().await;
        get(&second, "x", 200, &["MIT"]).await;
        let mut cs = vec![make_component("pkg:cargo/x@1.0.0")];
        enrich_components(&source(&first, false, false), &mut cs, EnrichmentPass::Initial).await;
        assert_eq!(outcome(&cs[0]), Some("absent"));
        enrich_components(&source(&second, false, false), &mut cs, EnrichmentPass::PostGraph).await;
        assert_eq!(outcome(&cs[0]), None);
    }

    /// T015 (US2): a placeholder version is never sent, and says so. A
    /// `0.0.0` is a real version and is still queried.
    #[tokio::test]
    async fn placeholder_versions_are_not_queried() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r"/versions/(v?0\.0\.0-unknown|unknown|)$"))
            .respond_with(ResponseTemplate::new(404))
            .expect(0)
            .mount(&server)
            .await;
        let mut empty = make_component("pkg:cargo/empty@1.0.0");
        empty.version = String::new();
        let mut cs = vec![
            make_component("pkg:golang/example.com/m@v0.0.0-unknown"),
            make_component("pkg:cargo/c@0.0.0-unknown"),
            make_component("pkg:maven/g/a@unknown"),
            empty,
            make_component("pkg:npm/zero@0.0.0"),
        ];
        enrich_components(&source(&server, false, false), &mut cs, EnrichmentPass::Initial).await;
        let got: Vec<Option<&str>> = cs.iter().map(outcome).collect();
        assert_eq!(
            got,
            vec![
                Some("not-queried:incomplete-coordinate"),
                Some("not-queried:incomplete-coordinate"),
                Some("not-queried:incomplete-coordinate"),
                Some("not-queried:incomplete-coordinate"),
                Some("absent"), // queried; the mock 404s it
            ],
        );
        let paths: Vec<String> = server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .map(|r| r.url.path().to_string())
            .collect();
        assert_eq!(paths.len(), 1, "only 0.0.0 was queried: {paths:?}");
        assert!(paths[0].ends_with("/versions/0.0.0"), "{paths:?}");
    }

    /// Spec 1971 (#2013): a crate whose recorded source is not crates.io is
    /// never sent, in either pass, and says so online; a crates.io crate still
    /// is. Offline nothing is recorded, as for every other `not-queried:`.
    #[tokio::test]
    async fn s1971_non_crates_io_crates_are_not_asked() {
        let server = MockServer::start().await;
        for name in ["waybill-fixture-dep", "waybill-fixture-fork", "waybill-fixture-ws", "waybill-fixture-local"] {
            get(&server, name, 200, &["MIT"]).await;
        }
        let build = || {
            let mut workspace = make_component("pkg:cargo/waybill-fixture-ws@1.0.0");
            workspace.source_type = Some("workspace".into());
            vec![
                make_component("pkg:cargo/waybill-fixture-dep@1.0.0"),
                make_component("pkg:cargo/waybill-fixture-fork@1.0.0?vcs_url=git+https://example.invalid/fork.git%40abc"),
                workspace,
                make_component("pkg:cargo/waybill-fixture-local@1.0.0?source=local"),
            ]
        };
        let mut cs = build();
        for pass in [EnrichmentPass::Initial, EnrichmentPass::PostGraph] {
            enrich_components(&source(&server, false, false), &mut cs, pass).await;
        }
        let got: Vec<Option<&str>> = cs.iter().map(outcome).collect();
        let not = Some("not-queried:source-not-indexed");
        assert_eq!(got, vec![None, not, not, not]);
        for c in &cs[1..] {
            assert!(c.licenses.is_empty() && c.evidence.deps_dev_match.is_none(), "{}", c.purl);
        }
        assert!(!cs[0].licenses.is_empty(), "the crates.io crate is enriched");
        let paths: Vec<String> =
            server.received_requests().await.unwrap().iter().map(|r| r.url.path().to_string()).collect();
        assert!(!paths.is_empty() && paths.iter().all(|p| p.contains("/waybill-fixture-dep/")), "{paths:?}");

        let mut offline = build();
        enrich_components(&source(&server, true, false), &mut offline, EnrichmentPass::Initial).await;
        assert!(offline.iter().all(|c| outcome(c).is_none()));
    }

    /// #1118: "wholly unavailable" describes one pass. Failures in the
    /// initial pass must not make a healthy post-graph pass look down.
    #[tokio::test]
    async fn wholly_unavailable_is_judged_per_pass() {
        let wholly = |d: &DegradationRecord| {
            d.annotation_value().is_some_and(|v| v.contains("wholly-unavailable"))
        };
        let server = MockServer::start().await;
        get(&server, "a", 500, &[]).await;
        get(&server, "b", 500, &[]).await;
        get(&server, "c", 200, &["MIT"]).await;
        get(&server, "d", 500, &[]).await;
        let s = source(&server, false, false);

        let mut first = vec![make_component("pkg:cargo/a@1.0.0"), make_component("pkg:cargo/b@1.0.0")];
        let (_, _, d, _) = enrich_components(&s, &mut first, EnrichmentPass::Initial).await;
        assert!(wholly(&d), "control: every initial lookup failed");

        let mut healthy = vec![make_component("pkg:cargo/c@1.0.0")];
        let (_, _, d, _) = enrich_components(&s, &mut healthy, EnrichmentPass::PostGraph).await;
        assert!(!wholly(&d), "the post-graph pass succeeded: {:?}", d.annotation_value());

        // Controls: a pass whose own lookups all fail is still reported,
        // including failures replayed from the in-memory cache, which do
        // not touch the transport-error counter.
        let mut down = vec![make_component("pkg:cargo/d@1.0.0")];
        let (_, _, d, _) = enrich_components(&s, &mut down, EnrichmentPass::PostGraph).await;
        assert!(wholly(&d), "every lookup in this pass failed");
        let (_, _, d, _) = enrich_components(&s, &mut first, EnrichmentPass::PostGraph).await;
        assert!(wholly(&d), "replayed failures are still failures");
    }

    /// T008: offline, with or without a disk cache, records nothing (FR-007).
    #[tokio::test]
    async fn offline_records_nothing() {
        let server = MockServer::start().await;
        let dir = tempfile::tempdir().unwrap();
        let mut with_disk = source(&server, true, false);
        with_disk.disk =
            super::super::deps_dev_disk_cache::DepsDevDiskCache::at(dir.path().to_path_buf());
        for s in [source(&server, true, false), with_disk] {
            let mut cs = components();
            enrich_components(&s, &mut cs, EnrichmentPass::Initial).await;
            assert!(cs.iter().all(|c| outcome(c).is_none()));
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }
}
