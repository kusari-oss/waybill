# How Bundler splits a platform from a version (plan time)

Bundler `1.17.2` on Ruby `2.6.10` (the system Ruby, macOS arm64), 2026-12-23. `ruby bundler_split.rb <lockfile>…` over `trees/gem-platform/Gemfile.lock` and `bundler-extra.lock`; `BUNDLED WITH` was set to `1.17.2` for this run, since Bundler 1 refuses a lockfile written by 2.

Bundler's spec-line pattern (`bundler/lockfile_parser.rb`, `NAME_VERSION`): the version is `([^-]*)`, everything before the first `-`, and the platform `(?:-(.*))?`, the rest.

| Lockfile line | version | platform (Gem::Platform) |
|---|---|---|
| `waybill-fixture-native (1.17.2)` | 1.17.2 | ruby |
| `waybill-fixture-native (1.17.2-arm64-darwin)` | 1.17.2 | arm64-darwin |
| `waybill-fixture-native (1.17.2-x86_64-linux)` | 1.17.2 | x86_64-linux |
| `waybill-fixture-musl (2.0.0-x86_64-linux-musl)` | 2.0.0 | **x86_64-linux** |
| `waybill-fixture-universal (3.1.4-universal-darwin-23)` | 3.1.4 | universal-darwin-23 |
| `waybill-fixture-java (1.2.3-java)` | 1.2.3 | java |
| `waybill-fixture-pre (1.0.0.pre.1)` | 1.0.0.pre.1 | ruby |
| `waybill-fixture-prep (1.0.0.rc2-x64-mingw-ucrt)` | 1.0.0.rc2 | **x64-unknown** |

- The version is always the text before the first `-`; a RubyGems prerelease uses `.`, not `-`.
- `Gem::Platform.new` rewrites platforms this RubyGems does not know (`-musl`, `-mingw-ucrt`), so the lockfile's own text is the faithful record of the platform, not the parsed object.
- `PLATFORMS` for `gem-platform`: `arm64-darwin`, `ruby`, `x86_64-linux`.
