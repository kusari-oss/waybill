#!/usr/bin/env bash
# Spec 1977 (research R1): positive controls for clean_check.py. Each case
# makes one change to a fresh synthetic repository with a submodule and
# prints the index-free verdict beside `git status`'s.
#
# Usage: bash clean_check_controls.sh <scratch-dir>
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
T="${1:?scratch dir}"
G=(-c user.email=a@example.com -c user.name=a -c protocol.file.allow=always)
fresh() {
  rm -rf "${T:?}/case"; mkdir -p "$T/case"
  git init -q "$T/case/sub"
  printf 'sub\n' > "$T/case/sub/s.txt"; git -C "$T/case/sub" add s.txt; git -C "$T/case/sub" "${G[@]}" commit -qm s
  git init -q "$T/case/top"
  printf 'one\n' > "$T/case/top/a.txt"; printf 'x\n' > "$T/case/top/run.sh"; chmod +x "$T/case/top/run.sh"
  ln -s a.txt "$T/case/top/link"; printf 'target/\n*.log\n' > "$T/case/top/.gitignore"
  git -C "$T/case/top" add -A
  git -C "$T/case/top" "${G[@]}" submodule add -q "$T/case/sub" vendor/sub
  git -C "$T/case/top" "${G[@]}" commit -qm top
}
run() {
  echo "== $1"
  python3 -I -B "$HERE/clean_check.py" --oracle "$T/case/top" | sed 's/ in [0-9.]*s//'
}
fresh; run "fresh clone (control: clean)"
fresh; mkdir -p "$T/case/top/target/debug"; : > "$T/case/top/target/debug/x"; : > "$T/case/top/a.log"; run "ignored files only (clean)"
fresh; printf 'two\n' > "$T/case/top/a.txt"; run "modified tracked file"
fresh; : > "$T/case/top/new.txt"; run "untracked file"
fresh; mkdir -p "$T/case/top/newdir/deep"; : > "$T/case/top/newdir/deep/f"; run "untracked file in a new directory"
fresh; rm "$T/case/top/a.txt"; run "deleted tracked file"
fresh; chmod -x "$T/case/top/run.sh"; run "executable bit removed"
fresh; rm "$T/case/top/link"; ln -s run.sh "$T/case/top/link"; run "symlink retargeted"
fresh; printf 'changed\n' > "$T/case/top/vendor/sub/s.txt"; run "modified file inside the submodule"
fresh; : > "$T/case/top/vendor/sub/u.txt"; run "untracked file inside the submodule"
fresh; git -C "$T/case/top/vendor/sub" "${G[@]}" commit -qm empty --allow-empty; run "submodule at another commit"
