# Quality corpus and local corpus diff

## Quality

Each of the 18 quality-corpus checkouts scanned `--offline` with main's binary and this branch's, and the whole documents compared, with `serialNumber` and `timestamp` removed. All 36 scans exited 0. **All 18 are the same, as predicted** (`predictions.md`).

```
cmake-nlohmann-json same
cpp-mongo same
go-cobra same
go-kubernetes same
gradle-apache-solr same
gradle-bitwarden-android same
maven-guice same
npm-express same
pants-backend-ai same
pnpm-vue-core same
python-ansible same
python-flask same
python-pytorch same
ruby-rails same
rust-ripgrep same
rust-zizmor same
uv-meilisearch-python same
yarn-guac-visualizer same
```

## Local corpus diff

`scripts/corpus-diff-local.sh origin/main` at `e7eb82a2f` against `52873707d`: **no golden differs, as predicted.** Six targets are not covered here and are left to the CI run: the three hpack Haskell targets and three nix closures.
