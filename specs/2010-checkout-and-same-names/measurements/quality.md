# Quality corpus and local corpus diff

## Quality

Each of the 18 quality-corpus checkouts scanned `--offline` with main's binary and this branch's, whole documents compared, `serialNumber` and `timestamp` removed. All 36 scans exited 0. Every document differs in `waybill:source-checkout`:

- **`cmake-nlohmann-json`:** `clean`, as predicted. Its subject gains `vcs` `git+https://github.com/nlohmann/json.git@55f93686c01528224f448c19128836e7df245f72`.
- **15 targets:** `modified`, `untracked: 1`, xtask's `.waybill-quality-ok` marker, as predicted.
- **`gradle-apache-solr` (`modified: 3`) and `python-pytorch` (`modified: 37`):** not predicted. `git status` shows only the marker. C339 hashes HEAD's blobs without filters (spec 1977, so a scan runs no program a repository configures), so a file git converts on checkout reads as modified. Measured: hashing each attribute-bearing file with `git hash-object --no-filters` against `HEAD:<path>` gives 37 mismatches in pytorch, all `eol=crlf`, which is C339's 37. Solr gives 4 mismatches (`eol=crlf` `.cmd` files) against C339's 3; the one-file difference was not traced.
- **`ruby-rails`:** also three components change, not predicted: `@rails/actioncable`, `@rails/actiontext` and `@rails/activestorage` are `yarn.lock` entries with their workspace member's package URL, and npm's merge now keeps the member's directory (`source-files` and `workspace-member` gain it). The census could not see npm's merge, as `predictions.md` says.

Components, compositions and dependencies are otherwise unchanged in all 18.

```
cmake-nlohmann-json DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"55f93686c01528224f448c19128836e7df245f72","state":"clean"}
cpp-mongo DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"d100bf19961251f273e1d0bd8ce66fc60634f53c","differences":{"untracked":1},"state":"modified"}
go-cobra DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"40b5bc1437a564fc795d388b23835e84f54cd1d1","differences":{"untracked":1},"state":"modified"}
go-kubernetes DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"f54c212e3a2f75d674b717a9b29052b20b60aefc","differences":{"untracked":1},"state":"modified"}
gradle-apache-solr DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"6c6c48a6f78486130682ea9c1f7a2723af5a87be","differences":{"modified":3,"untracked":1},"state":"modified"}
gradle-bitwarden-android DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"d817f6b4bf7c17172a74fabca1e09e738c7ec6c9","differences":{"untracked":1},"state":"modified"}
maven-guice DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"b0e1d0fab0167cd555ab8d262333c1a32db7d492","differences":{"untracked":1},"state":"modified"}
npm-express DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"cd7d4397c398a3f3ecadeaf9ef6ac1377bd414c4","differences":{"untracked":1},"state":"modified"}
pants-backend-ai DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"809fcd394dd8e39456986dd742e7d51c6aedd647","differences":{"untracked":1},"state":"modified"}
pnpm-vue-core DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"d63616ca17de965ed32dcb449a4c5cd9982f15d2","differences":{"untracked":1},"state":"modified"}
python-ansible DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"6e7ec0333c89b258753534ec68caff167345079c","differences":{"untracked":1},"state":"modified"}
python-flask DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"2c1b30d0503cfb064f1cb252e6614a06915a362a","differences":{"untracked":1},"state":"modified"}
python-pytorch DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"2b3ec34829036a65cd9d1398ea72a0167dc37470","differences":{"modified":37,"untracked":1},"state":"modified"}
ruby-rails DIFFERS; properties: ['waybill:source-checkout'] ; components same: False ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"fa8f0812160665bff083a089d2bb2fc1817ea03e","differences":{"untracked":1},"state":"modified"}
rust-ripgrep DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"4649aa9700619f94cf9c66876e9549d83420e16c","differences":{"untracked":1},"state":"modified"}
rust-zizmor DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"fb814d6687450fc8e0b0fba8d958b1ac40c0647f","differences":{"untracked":1},"state":"modified"}
uv-meilisearch-python DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"8147a9dcff97da126663360588229079ab8400c8","differences":{"untracked":1},"state":"modified"}
yarn-guac-visualizer DIFFERS; properties: ['waybill:source-checkout'] ; components same: True ; compositions same: True ; dependencies same: True
    waybill:source-checkout | base: None | head: {"commit":"cd322cd47518f37ff6ec8a24377143eeb911e2e7","differences":{"untracked":1},"state":"modified"}
```

## Local corpus diff

See `predictions.md`, "Observed: the local corpus diff".
