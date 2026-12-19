# Contract: the control and the classifier

## `scripts/keyless-control.sh`

```text
scripts/keyless-control.sh FULCIO_URL REKOR_URL WORKDIR CERT_IDENTITY CERT_ISSUER
```

Runs only after a failed suite step (FR-004, FR-005), on a runner with `id-token: write`. It needs `sigstore` (the pinned 4.2.0) and `jq` on `PATH`.

| Part | What | Fails when |
|---|---|---|
| `trust-root` | `sigstore --staging plumbing update-trust-root`, with `XDG_CACHE_HOME`/`XDG_DATA_HOME` under `WORKDIR` | non-zero exit |
| `config` | `jq` builds a client trust config from that cache: staging's trusted root; signing config with `caUrls` = one entry with `FULCIO_URL`, `rekorTlogUrls` = the `majorApiVersion == 1` entry with `REKOR_URL`, `tsaUrls` = `[]` | non-zero exit |
| `sign` | `sigstore --trust-config <config> sign --bundle <b> <file>`, with the runner's ambient credential and no token argument | non-zero exit |
| `verify` | `sigstore --staging verify identity --offline --bundle <b> --cert-identity CERT_IDENTITY --cert-oidc-issuer CERT_ISSUER <file>`, on the `trust-root` part's cache | non-zero exit |

- **Exit status:** 0 when all four parts exit 0. Otherwise 1, after the first failing part.
- **stdout:** one line, `part=<name>`, naming the part that failed, so the workflow can put it in the step summary. Nothing on success.
- Parts are not attempted after the first failure.

The signed file is `waybill-fixture keyless control <run id>`.

## `scripts/keyless-attribution.sh`

```text
scripts/keyless-attribution.sh \
  --setup OUTCOME --build OUTCOME --suite OUTCOME --control OUTCOME \
  --verdicts DIR [--control-part PART] [--summary FILE]
```

- `OUTCOME` is a GitHub step outcome: `success`, `failure`, `cancelled` or `skipped`.
- `--control` is `skipped` when no control ran.
- `DIR` may be missing or empty: that means no record.
- `--summary FILE`: a Markdown summary is appended to `FILE` (the workflow passes `$GITHUB_STEP_SUMMARY`).
- `--control-part PART`: the control's `part=` output (`trust-root`, `config`, `sign` or `verify`). It may be empty, and it appears in `evidence` as `control: failure (part: sign)`.

### stdout

`key=value` lines for `$GITHUB_OUTPUT`, and nothing else:

| Key | Values |
|---|---|
| `class` | `none`, `could-not-run`, `waybill-defect` |
| `stage` | for `could-not-run`: `setup`, `build`, `gate`, `suite`, `control`, `trust-root`. Empty otherwise. |
| `evidence` | one line: the tests by verdict, then the control's outcome, for example `failed: m809_t016; could-not-run: m809_t017 (trust-root); passed: m779_us1, m809_t015, m809_t024, us2b_fr016; control: success` |

### Rules

The first rule that applies decides (spec FR-007; `data-model.md`):

| # | Condition | `class` | `stage` |
|---|---|---|---|
| 1 | `--setup` or `--build` not `success` | `could-not-run` | `setup` or `build` (the first that failed) |
| 2 | `--suite success`, at least one record, every record `passed` | `none` | — |
| 3 | `--suite success` otherwise | `could-not-run` | `gate` if a record is `skipped`, else `suite` |
| 4 | `--suite cancelled`, or not `success` with no record | `could-not-run` | `suite` |
| 5 | `--control failure` | `could-not-run` | `control` |
| 6 | a record is `failed` or `started`, or has an unknown verdict | `waybill-defect` | — |
| 7 | otherwise | `could-not-run` | `trust-root` if a record is `could-not-run`, else `suite` (the step failed while every test passed) |

### Exit status

- **0** whenever it printed a class.
- **2** on a usage error (a missing or unknown argument), printing nothing to stdout.

The workflow then has no `class` output, which the issue job reports as could-not-run with stage `classification` (`records.md`).

### What it never does

It never reads the suite's log or any error text (FR-008). Its only inputs are the four outcomes and the verdict files.
