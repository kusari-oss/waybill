#!/usr/bin/env bash
# Spec 1978 (T040): a one-line `dependencies { … }` block is read as the same
# block on several lines was before this spec.
#
#   oneline_block.sh <base-binary> <branch-binary> <work-dir>
#
# The tree is the one tests/catalog_facts_byte_identity.rs writes (a
# build.gradle beside its gradle.lockfile). It prints whether the branch's
# document for the one-line block equals the base's for the multi-line
# block, and the branch's for the multi-line block, with the root
# directory's name (the subject's name) the only text replaced.
set -euo pipefail
base=$1 branch=$2 w=$3
mkdir -p "$w/one/jvmapp" "$w/multi/jvmapp" "$w/out" "$w/home" "$w/emptypath"
lock='# This is a Gradle generated file for dependency locking.\ndev.waybill.fixture:waybill-fixture-lib:1.2.3=runtimeClasspath\nempty=\n'
printf "$lock" > "$w/one/jvmapp/gradle.lockfile"
printf "$lock" > "$w/multi/jvmapp/gradle.lockfile"
printf "plugins { id 'java' }\ndependencies { implementation 'dev.waybill.fixture:waybill-fixture-lib:1.2.3' }\n" > "$w/one/jvmapp/build.gradle"
printf "plugins { id 'java' }\ndependencies {\n    implementation 'dev.waybill.fixture:waybill-fixture-lib:1.2.3'\n}\n" > "$w/multi/jvmapp/build.gradle"
scan() {
  HOME="$w/home" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z NO_COLOR=1 PATH="$w/emptypath" \
    "$1" --offline sbom scan --path "$2" --no-deep-hash --format cyclonedx-json \
    --output "cyclonedx-json=$3" >/dev/null 2>&1
}
scan "$base" "$w/multi" "$w/out/base-multi.json"
scan "$base" "$w/one" "$w/out/base-one.json"
scan "$branch" "$w/one" "$w/out/branch-one.json"
scan "$branch" "$w/multi" "$w/out/branch-multi.json"
python3 -I -B - "$w/out" <<'PY'
import json, os, sys
d = sys.argv[1]
def norm(p):
    x = json.load(open(os.path.join(d, p)))
    x.pop("serialNumber", None)
    s = json.dumps(x, sort_keys=True)
    for name in ("one", "multi"):
        s = s.replace(f'{name}@0.0.0"', 'ROOT@0.0.0"').replace(f'"name": "{name}"', '"name": "ROOT"')
    return s
bm, bo, ro, rm = (norm(f) for f in ("base-multi.json", "base-one.json", "branch-one.json", "branch-multi.json"))
print("branch one-line == base multi-line:  ", ro == bm)
print("branch one-line == branch multi-line:", ro == rm)
print("control, base one-line == base multi-line (expect False):", bo == bm)
PY
