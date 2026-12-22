# Local public corpus, head against base (T032)

`scripts/corpus-diff-local.sh 09ebaea86`: the working tree (US1 to US3, baselines regenerated) against main `09ebaea86`, on this Mac with warm corpus caches. Exit 1 (differences found).

- **Not covered here** (CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
- **Failing tests:** both runs fail the same 10 tests (Linux goldens on macOS); the `FAILED` sets are identical.
- **Goldens that differ:** 12, in 4 targets. `check.py --pair` on each: **12 of 12 equal outside the predicted kinds**; every note is an authorship note.

| Target | Notes per format | What |
|---|---|---|
| `python-flask` | 4 | `flask`, `flaskr`, `js-example`, `flask-example-celery` lose `PyPI`; no author (their `pyproject.toml`s declare `maintainers`, not read) |
| `pants-example-javascript` | 1 | `demo@0.0.1` loses `npmjs.com`; no author |
| `npm-express` | 314 | `express@5.1.0` loses `npmjs.com` and gains `TJ Holowaychuk <tj@vision-media.ca>`; the other 313 are **this machine only**: the cached clone's untracked `node_modules/` (`plan-time.md`). Each installed package's supplier returns to `npmjs.com` or its `@scope`, and its `author` becomes its author without the URL. A package whose `package.json` declares only `maintainers` (`acorn`, `acorn-jsx`) gains none (A2) |
| `rust-ripgrep` | 10 | **Not predicted.** The 10 workspace crates (`ripgrep`, `grep`, `grep-cli`, `grep-matcher`, `grep-pcre2`, `grep-printer`, `grep-regex`, `grep-searcher`, `globset`, `ignore`), own packages with no supplier before or after, gain their `Cargo.toml`'s `authors` (`Andrew Gallant <…>`) |

## The misprediction

`plan-time.md` and research R8 counted the own packages that carry a **registry supplier** (6, in 3 targets) and predicted that only those goldens change. FR-006 also gives every own package its manifest's authors, and a cargo own package never had a supplier (spec 1971), so it was not in that count. The prediction should have counted own packages whose manifest declares authors, in every in-scope ecosystem. The change is correct per FR-006 and comes from the committed tree, not the host, so CI's `regen_goldens` will change `rust-ripgrep` too.

**Corrected prediction for CI's `regen_goldens` (T036):** `npm-express` (`express`: supplier removed, author added), `pants-example-javascript` and `python-flask` (own packages' supplier removed), and `rust-ripgrep` (10 workspace crates' authors added), in all three formats; nothing else. The quality corpus's `rust-ripgrep` and `rust-zizmor` may move `sbom_bytes` the same way (T033).
