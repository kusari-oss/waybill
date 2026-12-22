#!/usr/bin/env bash
# Spec 1988 draft (#2130): one cargo tree, with a crates.io dependency and a
# git dependency, scanned with the host's cargo caches empty and warm.
#   - the registry source cache: `<home>/registry/src/<index>/<crate>-<ver>/Cargo.toml`
#     with `authors` (read by `cargo.rs::registry_cache_authors`);
#   - the git checkout cache: `<home>/git/checkouts/<repo>-<hash>/<7 hex>/` with
#     `.cargo-ok`, `.git/HEAD` at the pinned commit, and a `Cargo.toml` with
#     `license` (read by `cargo/git_checkout.rs`).
# Rows: an empty HOME; the caches under HOME/.cargo; the caches under
# CARGO_HOME with an empty HOME; and the same tree as a `docker save` image,
# scanned with the warm HOME. Spec 1988 (T019): the same three warm rows again
# with --cargo-host-cache (a binary without the flag fails them, as expected).
# usage: cargo-host-probe.sh WAYBILL OUT_DIR
set -euo pipefail
BIN=$1; OUT=$2
rm -rf "${OUT:?}"; mkdir -p "$OUT/t/src" "$OUT/empty" "$OUT/chome"
COMMIT=0123456789abcdef0123456789abcdef01234567
cat > "$OUT/t/Cargo.toml" <<'EOF'
[package]
name = "waybill-fixture-app"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill-fixture-dep = "1.0.0"
waybill-fixture-git = { git = "https://github.com/waybill-fixture/waybill-fixture-git" }
EOF
printf '%s\n' 'fn main() {}' > "$OUT/t/src/main.rs"
cat > "$OUT/t/Cargo.lock" <<EOF
version = 3

[[package]]
name = "waybill-fixture-app"
version = "0.1.0"
dependencies = [
 "waybill-fixture-dep",
 "waybill-fixture-git",
]

[[package]]
name = "waybill-fixture-dep"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1111111111111111111111111111111111111111111111111111111111111111"

[[package]]
name = "waybill-fixture-git"
version = "1.0.0"
source = "git+https://github.com/waybill-fixture/waybill-fixture-git#${COMMIT}"
EOF
warm() { # cargo home directory
  local h=$1
  local r="$h/registry/src/index.crates.io-0000000000000000/waybill-fixture-dep-1.0.0"
  mkdir -p "$r"
  printf '%s\n' '[package]' 'name = "waybill-fixture-dep"' 'version = "1.0.0"' 'authors = ["Waybill Fixture Author"]' > "$r/Cargo.toml"
  local g="$h/git/checkouts/waybill-fixture-git-0000000000000000/${COMMIT:0:7}"
  mkdir -p "$g/.git"
  : > "$g/.cargo-ok"
  printf '%s\n' "$COMMIT" > "$g/.git/HEAD"
  printf '%s\n' '[package]' 'name = "waybill-fixture-git"' 'version = "1.0.0"' 'license = "MIT"' > "$g/Cargo.toml"
}
warm "$OUT/warm/.cargo"
warm "$OUT/chome/cargo"
# The tree as a one-layer `docker save` tarball, rooted at /app.
python3 -I - "$OUT/t" "$OUT/image.tar" <<'PY'
import io, json, sys, tarfile, hashlib
src, dst = sys.argv[1], sys.argv[2]
layer = io.BytesIO()
with tarfile.open(fileobj=layer, mode="w") as t:
    t.add(src, arcname="app")
data = layer.getvalue()
digest = hashlib.sha256(data).hexdigest()
config = json.dumps({"architecture": "amd64", "os": "linux", "rootfs": {"type": "layers", "diff_ids": ["sha256:" + digest]}}).encode()
cdig = hashlib.sha256(config).hexdigest()
with tarfile.open(dst, "w") as t:
    for name, body in [(f"{digest}/layer.tar", data), (f"{cdig}.json", config),
                       ("manifest.json", json.dumps([{"Config": f"{cdig}.json", "RepoTags": ["waybill-fixture-app:1"], "Layers": [f"{digest}/layer.tar"]}]).encode())]:
        i = tarfile.TarInfo(name); i.size = len(body); t.addfile(i, io.BytesIO(body))
PY
row() { # label home cargo_home(or "") args...
  local l=$1 h=$2 ch=$3; shift 3
  local e=(env -u CARGO_HOME -u XDG_CACHE_HOME HOME="$h")
  if [ -n "$ch" ]; then e+=(CARGO_HOME="$ch"); fi
  "${e[@]}" "$BIN" --offline sbom scan "$@" --no-deep-hash --format cyclonedx-json --output "$OUT/$l.cdx.json" >/dev/null 2>"$OUT/$l.err" \
    || { echo "$l	scan failed (a binary without --cargo-host-cache, or see $OUT/$l.err)"; return; }
  jq -r --arg l "$l" '
    def comps: [.components[]? | recurse(.components[]?)];
    def show(n): (comps | map(select(.name == n)) | first) as $c
      | if $c == null then "\(n)=absent" else
        "\(n): supplier=\($c.supplier.name // "-") authors=\([$c.authors[]?.name] | join(",") | if . == "" then "-" else . end) licences=\([$c.licenses[]? | .license.id // .expression] | join(",") | if . == "" then "-" else . end) C340=\([$c.properties[]? | select(.name == "waybill:host-cache-facts") | .value] | join(",") | if . == "" then "-" else . end)" end;
    "\($l)\t\(show("waybill-fixture-dep"))\t\(show("waybill-fixture-git"))"' "$OUT/$l.cdx.json"
}
row empty "$OUT/empty" "" --path "$OUT/t"
row warm-home "$OUT/warm" "" --path "$OUT/t"
row warm-cargo-home "$OUT/empty" "$OUT/chome/cargo" --path "$OUT/t"
row image-warm-home "$OUT/warm" "" --image "$OUT/image.tar"
row flag-warm-home "$OUT/warm" "" --path "$OUT/t" --cargo-host-cache
row flag-warm-cargo-home "$OUT/empty" "$OUT/chome/cargo" --path "$OUT/t" --cargo-host-cache
row flag-image-warm-home "$OUT/warm" "" --image "$OUT/image.tar" --cargo-host-cache
