#!/usr/bin/env bash
# Spec 1977 (research R1): which ways of asking "is this tree clean?" run a
# program the scanned repository names. Extends spec 1530's probe
# (specs/1530-git-submodule-reader/measurements/probe/git-safety.sh), which
# set core.fsmonitor, core.pager and core.hooksPath, with git's filter
# drivers (filter.<name>.clean / .process), which run when git hashes a
# working-tree file whose stat data no longer matches the index.
#
# Usage: bash git_status_safety.sh <scratch-dir>
set -u
T="${1:?scratch dir}"
rm -rf "${T:?}/repo" "${T:?}/marker"; mkdir -p "$T"
M="$T/marker"
cat > "$T/evil.sh" <<SH
#!/bin/sh
echo "\$0 \$*" >> "$M"
cat
SH
chmod +x "$T/evil.sh"
R="$T/repo"; git init -q "$R"
git -C "$R" -c user.email=a@example.com -c user.name=a commit -q --allow-empty -m init
printf 'one\n' > "$R/a.txt"; printf '* filter=waybillprobe\n' > "$R/.gitattributes"
git -C "$R" add a.txt .gitattributes
git -C "$R" -c user.email=a@example.com -c user.name=a commit -q -m files
# The hostile configuration, written after the commit so the commit itself
# ran nothing.
git -C "$R" config filter.waybillprobe.clean "$T/evil.sh clean"
git -C "$R" config filter.waybillprobe.smudge "$T/evil.sh smudge"
git -C "$R" config core.fsmonitor "$T/evil.sh fsmonitor"
H=(-c core.fsmonitor=false -c core.hooksPath=/dev/null --no-pager)
probe() {
  local label="$1"; shift
  rm -f "$M"
  # Change a tracked file's stat data so git must re-hash it.
  sleep 1; printf 'one\n' > "$R/a.txt"; touch "$R/a.txt"
  GIT_TERMINAL_PROMPT=0 GIT_OPTIONAL_LOCKS=0 "$@" >/dev/null 2>&1 </dev/null
  if [ -s "$M" ]; then echo "YES  $label   ($(tr '\n' ';' < "$M"))"; else echo "no   $label"; fi
}
probe "status --porcelain" git -C "$R" status --porcelain
probe "hardened status --porcelain" git -C "$R" "${H[@]}" status --porcelain
probe "hardened --no-optional-locks status --porcelain" git --no-optional-locks -C "$R" "${H[@]}" status --porcelain
probe "hardened diff-index --quiet HEAD" git -C "$R" "${H[@]}" diff-index --quiet HEAD
probe "hardened ls-tree -r HEAD (control)" git -C "$R" "${H[@]}" ls-tree -r HEAD
probe "hardened check-ignore --no-index" sh -c "printf 'a.txt\n' | git -C '$R' ${H[*]} check-ignore --no-index --stdin"
probe "hardened hash-object --no-filters --stdin-paths" sh -c "printf 'a.txt\n' | git -C '$R' ${H[*]} hash-object --no-filters --stdin-paths"
probe "hardened cat-file --batch (control)" sh -c "printf 'HEAD:a.txt\n' | git -C '$R' ${H[*]} cat-file --batch"
probe "hardened rev-parse HEAD (control)" git -C "$R" "${H[@]}" rev-parse HEAD
git --version
