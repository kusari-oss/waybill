# Specify-time measurements (main `32bbb97`, 2026-12-21)

## `cargo-host-probe.sh`

`bash cargo-host-probe.sh <main's waybill> <out>`, run twice with the same output. `--offline`, `CARGO_HOME` and `XDG_CACHE_HOME` unset unless the row sets them. The tree's `Cargo.lock` has `waybill-fixture-dep 1.0.0` from crates.io and `waybill-fixture-git 1.0.0` from `git+https://github.com/waybill-fixture/waybill-fixture-git#0123456789abcdef0123456789abcdef01234567`. The warm cargo home holds:

- `registry/src/index.crates.io-0000000000000000/waybill-fixture-dep-1.0.0/Cargo.toml`, with `authors = ["Waybill Fixture Author"]`;
- `git/checkouts/waybill-fixture-git-0000000000000000/0123456/`, with `.cargo-ok`, `.git/HEAD` at the commit, and a `Cargo.toml` with `license = "MIT"`.

```text
empty	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
warm-home	waybill-fixture-dep: supplier=Waybill Fixture Author authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=MIT C340={"cache":"cargo-git-checkout","fields":["licenses"]}
warm-cargo-home	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=MIT C340={"cache":"cargo-git-checkout","fields":["licenses"]}
image-warm-home	waybill-fixture-dep: supplier=Waybill Fixture Author authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
```

- **The registry read** (`cargo.rs::registry_cache_authors`): changes `dep`'s supplier with a warm `HOME`, in a directory scan and in an image scan alike. It ignores `CARGO_HOME`. No row records it.
- **The checkout read** (`cargo/git_checkout.rs`): gives `git` its licence from a warm `HOME` or `CARGO_HOME`, with C340, and not in the image scan.
- **The controls:** the empty row shows neither value. The image row shows the checkout read's directory-only gate working.

## The committed corpus golden

`waybill-cli/tests/fixtures/public_corpus/rust-ripgrep/cdx.json`: 61 `pkg:cargo` components (counted recursively). Their suppliers are `crates.io` for 50, absent for 10, and for one, `pkg:cargo/shlex@1.3.0`, six authors' names (`comex <…>, Fenhl <…>, …`). The SPDX 2.3 golden gives the same string as `Supplier: Organization: …`.

waybill's own `Cargo.lock` pins `shlex 1.3.0`. On this machine `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/shlex-1.3.0/Cargo.toml` exists and declares `authors`. That the CI runner which wrote the golden held the same file is **inference**: its cache was not inspected.

## Committed fixtures naming C340

`git grep -l host-cache-facts -- waybill-cli/tests/fixtures | wc -l` gives 0.

## The SPDX convention already in the code

`generate/spdx/packages.rs::supplier_string`'s comment: "the one place where "Person" would win (cargo `authors`) isn't the `supplier` field — it populates `originator` when we wire authors in." Today cargo `authors` reach the `supplier` field.
