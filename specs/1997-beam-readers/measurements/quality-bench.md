# Corpus, quality and bench (T013)

macOS arm64, 2026-12-23. Prediction: none changes (no Erlang or Elixir input).

- **Corpus** (`scripts/corpus-diff-local.sh`, HEAD's working tree against `9eac1c5`): `no golden differs`, exit 0. NOT COVERED here: the three `hpack-hs-*` and three `nix-closure-*` targets; CI's final run checks them.
- **Quality** (18 targets, compared whole against spec 1995's head scans, whose output main `9eac1c5` reproduces: spec 1996 changed none of the 18): 0 of 18 differ.
- **Bench:** the fixtures cache holds no `mix.lock`, `rebar.lock` or `.app.src` (T003); nothing to compare.
