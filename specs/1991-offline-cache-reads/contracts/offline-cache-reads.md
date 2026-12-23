# Contract: offline cache reads (spec 1991)

What a second component (a reader of the document, an operator's script, the corpus harness) can observe.

## Guarantees

1. **An offline document without the opt-in does not depend on cached deps.dev answers (FR-001).** Two `--offline` scans of one tree, one with an empty deps.dev cache and one with a cache filled by an earlier online scan, give equal documents (masking serial numbers and timestamps), in all three formats.
2. **Under `--deps-dev-offline-cache`, every cached answer used is visible (FR-002).** Each component whose licences, external references or deps.dev match came from a cached answer carries a C340 element `{"cache": "deps-dev", "fields": [...], "fetched": "<RFC 3339>"}`, and no other component does.
3. **Online is unchanged (FR-003).**
4. **Pinned caches are unchanged (FR-004).** A Stack snapshot or nixpkgs package set the tree pins, held in waybill's cache and matching the pin, is used offline, and gives what an online scan gives. A pin the cache lacks records `offline`.
5. **An offline Go scan writes nothing into the user's home (FR-006).** With an empty `HOME`, an `--offline` Go scan without `--go-host-cache` leaves `HOME` empty. An online one leaves no Go build cache there; only `go mod graph` and `go mod download` see the user's `HOME`.
6. **Documents are unchanged by the Go environment** (measured for the build cache; verified for `HOME` at implement time).

## Wire changes

- **C340 `waybill:host-cache-facts`** is a JSON array of `{cache, fields[, fetched]}`, sorted by `cache` (it was one object, on nightlies only). It gains the `cache` value `deps-dev` and the `fetched` key.
- **The mapping row is updated in `docs/reference/sbom-format-mapping.md`.** Its parity extractors compare the JSON value as before.

## The flag

`--deps-dev-offline-cache` (`sbom scan`): "Use deps.dev answers cached by earlier online scans on an `--offline` scan, recording each in `waybill:host-cache-facts` with when it was fetched. Off by default: an offline document then depends only on the tree and what it pins (spec 1991)."
