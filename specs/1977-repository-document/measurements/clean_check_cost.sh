#!/usr/bin/env bash
# Spec 1977 (research R1): the index-free clean check's cost and verdict on a
# real checkout. Lists HEAD's blobs with `ls-tree`, hashes the working-tree
# files with `hash-object --no-filters`, and compares; recurses into each
# gitlink whose directory is a checkout. Both commands were measured not to
# run a repository's programs (git_status_safety.txt).
#
# Usage: bash clean_check_cost.sh <checkout>
set -u
H=(-c core.fsmonitor=false -c core.hooksPath=/dev/null --no-pager)
check() {
  local repo="$1" tmp; tmp=$(mktemp -d)
  git -C "$repo" "${H[@]}" ls-tree -r -z --full-tree HEAD > "$tmp/tree"
  # mode SP type SP oid TAB path NUL
  python3 -I -B - "$tmp/tree" "$tmp" <<'PY'
import sys
raw = open(sys.argv[1], "rb").read().split(b"\0")
blobs, links, gitlinks = [], [], []
for rec in raw:
    if not rec: continue
    meta, path = rec.split(b"\t", 1)
    mode, kind, oid = meta.split(b" ")
    if kind == b"blob" and mode == b"120000": links.append((oid, path))
    elif kind == b"blob": blobs.append((oid, path))
    elif kind == b"commit": gitlinks.append((oid, path))
open(sys.argv[2] + "/paths", "wb").write(b"\n".join(p for _, p in blobs) + b"\n")
open(sys.argv[2] + "/oids", "wb").write(b"\n".join(o for o, _ in blobs) + b"\n")
open(sys.argv[2] + "/gitlinks", "wb").write(b"\n".join(o + b" " + p for o, p in gitlinks) + (b"\n" if gitlinks else b""))
print(f"blobs={len(blobs)} symlinks={len(links)} gitlinks={len(gitlinks)}")
PY
  local bytes; bytes=$(git -C "$repo" "${H[@]}" ls-tree -r -l --full-tree HEAD | awk '$2=="blob"{s+=$4} END{print s}')
  local t0 t1; t0=$(python3 -c 'import time;print(time.time())')
  (cd "$repo" && git "${H[@]}" hash-object --no-filters --stdin-paths < "$tmp/paths") > "$tmp/hashed" 2>/dev/null
  t1=$(python3 -c 'import time;print(time.time())')
  local diff; diff=$(paste "$tmp/oids" "$tmp/hashed" | awk -F'\t' '$1!=$2' | wc -l | tr -d ' ')
  echo "$repo: bytes=$bytes hash_seconds=$(python3 -c "print(round($t1-$t0,3))") differing=$diff"
  while read -r oid path; do
    [ -z "$oid" ] && continue
    local sub="$repo/$path"
    if [ -e "$sub/.git" ]; then
      local head; head=$(git -C "$sub" "${H[@]}" rev-parse HEAD 2>/dev/null)
      echo "  gitlink $path pinned=$oid checked-out=$head $([ "$head" = "$oid" ] && echo match || echo DIFFERS)"
      check "$sub"
    else
      echo "  gitlink $path not checked out"
    fi
  done < "$tmp/gitlinks"
  rm -rf "${tmp:?}"
}
check "${1:?checkout}"
