#!/bin/bash
# Spec 2025 phase 4c: baseline.sh's one-line-edit rebuild alone, for any file,
# so an arm can be measured on several edits without its clean builds. Run
# from the tree to measure; three runs, the default target/ and profile.
#   specs/2025-crate-split/measurements/edit-rebuild.sh FILE OUT_DIR
EDIT=${1:?usage: edit-rebuild.sh FILE OUT_DIR}
OUT=${2:?usage: edit-rebuild.sh FILE OUT_DIR}
mkdir -p "$OUT"
res=$OUT/edit.tsv; : > "$res"
cargo test --workspace --no-run -q > /dev/null 2>&1 || { echo "warm build failed"; exit 1; }
cp "$EDIT" "$OUT/edit.bak"
for i in 1 2 3; do
  printf '\n// spec 2025 edit %s\n' "$i" >> "$EDIT"
  t0=$(date +%s)
  cargo test --workspace --no-run > "$OUT/edit-$i.log" 2>&1; rc=$?
  t=$(( $(date +%s) - t0 ))
  cp "$OUT/edit.bak" "$EDIT"
  [ "$rc" -eq 0 ] || { echo "edit rebuild $i failed"; exit 1; }
  units=$(grep -cE '^ +Compiling ' "$OUT/edit-$i.log")
  printf 'edit-rebuild\t%s\t%ss\t%s units: %s\n' "$i" "$t" "$units" "$(grep -E '^ +Compiling ' "$OUT/edit-$i.log" | sed -E 's/^ +Compiling //; s/ v[0-9].*//' | tr '\n' ' ')" | tee -a "$res"
done
cmp -s "$OUT/edit.bak" "$EDIT" || { echo "the edited file was not restored"; exit 1; }
cargo test --workspace --no-run -q > /dev/null 2>&1
