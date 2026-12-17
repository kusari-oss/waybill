#!/usr/bin/env bash
# Spec 1975 (specify): which files `go list all` and `cargo metadata --offline`
# write into the tree, and whether pointing GOWORK at a scratch copy of
# go.work moves the write without changing `go list all`'s output.
#   writers_probe.sh <work-dir> <dir holding kubernetes' hack/tools/golangci-lint files>
set -euo pipefail
W=$1; K8S=$2
rm -rf "$W"; mkdir -p "$W"
listing() { (cd "$1" && find . -type f | LC_ALL=C sort | while read -r f; do shasum -a 256 "$f"; done); }

echo "== go: as the scan runs it (in the tree)"
cp -R "$K8S" "$W/go-intree"; listing "$W/go-intree" > "$W/go-intree.before"
(cd "$W/go-intree" && go list all > "$W/go-intree.list" 2>"$W/go-intree.err") || echo "go list all exit $?"
listing "$W/go-intree" > "$W/go-intree.after"
diff "$W/go-intree.before" "$W/go-intree.after" || true

echo "== go: GOWORK pointed at a scratch copy of go.work"
cp -R "$K8S" "$W/go-redirect"; listing "$W/go-redirect" > "$W/go-redirect.before"
mkdir -p "$W/scratch-work"
# go.work's `use` paths are relative to the go.work file: rewrite them to absolute.
python3 -I -B - "$W/go-redirect" "$W/scratch-work/go.work" <<'PY'
import os, re, sys
src, dst = sys.argv[1], sys.argv[2]
text = open(os.path.join(src, "go.work")).read()
def absolute(m):
    p = m.group(2)
    return m.group(1) + os.path.normpath(os.path.join(src, p))
text = re.sub(r"(^\s*use\s+|^\s+)(\.[^\s)]*)", absolute, text, flags=re.M)
open(dst, "w").write(text)
PY
(cd "$W/go-redirect" && GOWORK="$W/scratch-work/go.work" go list all > "$W/go-redirect.list" 2>"$W/go-redirect.err") || echo "go list all (redirected) exit $?"
listing "$W/go-redirect" > "$W/go-redirect.after"
echo "tree changed:"; diff "$W/go-redirect.before" "$W/go-redirect.after" || true
echo "scratch dir:"; ls "$W/scratch-work"
echo "same go list all output:"; cmp "$W/go-intree.list" "$W/go-redirect.list" && echo yes

echo "== cargo metadata --offline, a crate with no Cargo.lock"
mkdir -p "$W/crate/src"
printf '[package]\nname = "waybill-fixture-crate"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n' > "$W/crate/Cargo.toml"
printf 'fn main() {}\n' > "$W/crate/src/main.rs"
listing "$W/crate" > "$W/crate.before"
(cd "$W/crate" && cargo metadata --format-version 1 --offline > /dev/null 2>"$W/crate.err") || echo "cargo metadata exit $?"
listing "$W/crate" > "$W/crate.after"
diff "$W/crate.before" "$W/crate.after" || true
rm -f "$W/crate/Cargo.lock"
(cd "$W/crate" && cargo metadata --format-version 1 --offline --locked > /dev/null 2>"$W/crate-locked.err") || echo "cargo metadata --locked exit $?"
head -c 300 "$W/crate-locked.err"; echo
ls "$W/crate"

echo "== cargo metadata --offline, a stale Cargo.lock (the package's version bumped after locking)"
mkdir -p "$W/stale/src"
printf '[package]\nname = "waybill-fixture-stale"\nversion = "0.1.0"\nedition = "2021"\n' > "$W/stale/Cargo.toml"
printf 'fn main() {}\n' > "$W/stale/src/main.rs"
(cd "$W/stale" && cargo generate-lockfile --offline 2>/dev/null)
sed -i '' 's/^version = "0.1.0"/version = "0.2.0"/' "$W/stale/Cargo.toml"
cp -R "$W/stale" "$W/stale-locked"
listing "$W/stale" > "$W/stale.before"
(cd "$W/stale" && cargo metadata --format-version 1 --offline > /dev/null 2>"$W/stale.err") || echo "cargo metadata exit $?"
listing "$W/stale" > "$W/stale.after"
echo "tree changed:"; diff "$W/stale.before" "$W/stale.after" || true
listing "$W/stale-locked" > "$W/stale-locked.before"
(cd "$W/stale-locked" && cargo metadata --format-version 1 --offline --locked > /dev/null 2>"$W/stale-locked.err") || echo "cargo metadata --locked exit $?"
listing "$W/stale-locked" > "$W/stale-locked.after"
echo "tree changed with --locked:"; diff "$W/stale-locked.before" "$W/stale-locked.after" || true
head -c 300 "$W/stale-locked.err"; echo

echo "== cargo metadata --offline --locked, an up-to-date Cargo.lock"
mkdir -p "$W/fresh/src"
printf '[package]\nname = "waybill-fixture-fresh"\nversion = "0.1.0"\nedition = "2021"\n' > "$W/fresh/Cargo.toml"
printf 'fn main() {}\n' > "$W/fresh/src/main.rs"
(cd "$W/fresh" && cargo generate-lockfile --offline 2>/dev/null)
listing "$W/fresh" > "$W/fresh.before"
(cd "$W/fresh" && cargo metadata --format-version 1 --offline --locked > "$W/fresh.json" 2>"$W/fresh.err") && echo "cargo metadata --locked exit 0"
listing "$W/fresh" > "$W/fresh.after"
echo "tree changed:"; diff "$W/fresh.before" "$W/fresh.after" || true
