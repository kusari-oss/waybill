# Quickstart: the curated libraries as data (spec 1962)

## Check what data a scan uses

```sh
waybill corpus status
# identity corpus 3f9c2a1b7d4e (2026-12-20), embedded, 0 days old
```

## Take newer data, on purpose

```sh
waybill corpus update
# identity corpus: 3f9c2a1b7d4e → 8b0e5c7a9f12 (2027-01-08)
```

Later scans on this machine use `8b0e5c7a9f12`, and their documents say so.

## Repeat a past scan exactly

Read the commit from the document (CycloneDX: `metadata.tools.components[]` named `waybill-fingerprints`; any format: `waybill:identity-corpus`), then:

```sh
waybill sbom scan --path ./app --corpus-rev 3f9c2a1b7d4e…
```

## Add a private library

```sh
mkdir -p ~/acme-identity && cat > ~/acme-identity/acme-crypto.json <<'JSON'
{
  "slug": "acme-crypto",
  "names": ["acme-crypto"],
  "banner": {"prefix": "AcmeCrypto ", "grammar": "dotted-triple", "boundary": "nul-only"},
  "evidence": {"observed": [{"build": "internal release", "version": "2.4.1", "date": "2026-12-01"}],
               "samples": ["AcmeCrypto 2.4.1"], "alias_sources": {}}
}
JSON
printf '{"version": 1, "entries": [{"slug": "acme-crypto", "path": "acme-crypto.json"}]}\n' > ~/acme-identity/index.json
waybill sbom scan --path ./app --corpus-source ~/acme-identity
```

Components identified by it carry `waybill:identity-source: local:<digest>`; the document's `waybill:identity-corpus` lists the source's digest and what it added.

## Contribute a library

Add `libraries/<slug>.json` and its line in `libraries/index.json` to `kusari-sandbox/waybill-fingerprints`, with evidence and at least one sample, and open a pull request; the repository's CI validates it. A waybill release refreshes its snapshot with `scripts/refresh-identity-snapshot.sh <commit>`.
