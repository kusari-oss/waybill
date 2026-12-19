#!/usr/bin/env bash
# Spec 1980 — classify a keyless conformance run from outcomes alone.
#
#   keyless-attribution.sh --setup O --build O --suite O --control O \
#     --verdicts DIR [--control-part PART] [--summary FILE]
#
# O is a GitHub step outcome (success, failure, cancelled, skipped). DIR
# holds the `<test>.verdict` files the keyless harness writes. Prints
# `class=`, `stage=` and `evidence=` lines for $GITHUB_OUTPUT, and appends
# a Markdown summary to FILE.
#
# It never reads the suite's log or any error text (spec FR-008): a word
# search labelled a verifier crash `waybill-defect` on 2026-12-19 (#2080).
#
# Rules, first match wins (spec FR-007;
# specs/1980-keyless-failure-attribution/contracts/attribution.md):
#   1 setup or build not success               -> could-not-run (setup|build)
#   2 suite success, every record passed       -> none
#   3 suite success otherwise                  -> could-not-run (gate|suite)
#   4 suite cancelled, or failed with no record -> could-not-run (suite)
#   5 control failure                          -> could-not-run (control)
#   6 a record failed, started or unknown      -> waybill-defect
#   7 otherwise                                -> could-not-run (trust-root|suite)
#
# Must run under bash 3.2 (macOS's /bin/bash): no associative arrays, no
# mapfile, no ${v,,}. Empty arrays are expanded with ${a[@]+"${a[@]}"},
# which `set -u` accepts on 3.2.

set -u

usage() {
  echo "usage: $0 --setup O --build O --suite O --control O --verdicts DIR [--control-part PART] [--summary FILE]" >&2
  exit 2
}

part=""
summary=""
while [ $# -gt 0 ]; do
  case "$1" in
    --setup|--build|--suite|--control|--verdicts|--control-part|--summary)
      [ $# -ge 2 ] || usage
      case "$1" in
        --setup) setup=$2 ;;
        --build) build=$2 ;;
        --suite) suite=$2 ;;
        --control) control=$2 ;;
        --verdicts) dir=$2 ;;
        --control-part) part=$2 ;;
        --summary) summary=$2 ;;
      esac
      shift 2
      ;;
    *)
      echo "$0: unknown argument: $1" >&2
      usage
      ;;
  esac
done
[ -n "${setup+x}" ] && [ -n "${build+x}" ] && [ -n "${suite+x}" ] \
  && [ -n "${control+x}" ] && [ -n "${dir+x}" ] || usage

failed=()
started=()
unknown=()
could_not_run=()
skipped=()
passed=()
count=0

if [ -d "$dir" ]; then
  for f in "$dir"/*.verdict; do
    [ -f "$f" ] || continue
    count=$((count + 1))
    name="" verdict="" rec_stage=""
    while IFS='=' read -r key value || [ -n "$key" ]; do
      case "$key" in
        test) name=$value ;;
        verdict) verdict=$value ;;
        stage) rec_stage=$value ;;
      esac
    done < "$f"
    [ -n "$name" ] || name=$(basename "$f" .verdict)
    case "$verdict" in
      passed) passed+=("$name") ;;
      skipped) skipped+=("$name") ;;
      could-not-run) could_not_run+=("$name (${rec_stage:-unknown stage})") ;;
      started) started+=("$name") ;;
      failed) failed+=("$name") ;;
      *) unknown+=("$name") ;;
    esac
  done
fi

n_failed=${#failed[@]}
n_started=${#started[@]}
n_unknown=${#unknown[@]}
n_cnr=${#could_not_run[@]}
n_skipped=${#skipped[@]}
n_passed=${#passed[@]}

class=""
stage=""
if [ "$setup" != success ]; then
  class=could-not-run stage=setup
elif [ "$build" != success ]; then
  class=could-not-run stage=build
elif [ "$suite" = success ]; then
  if [ "$count" -gt 0 ] && [ "$n_passed" -eq "$count" ]; then
    class=none
  elif [ "$n_skipped" -gt 0 ]; then
    class=could-not-run stage=gate
  else
    class=could-not-run stage=suite
  fi
elif [ "$suite" = cancelled ] || [ "$count" -eq 0 ]; then
  class=could-not-run stage=suite
elif [ "$control" = failure ]; then
  class=could-not-run stage=control
elif [ $((n_failed + n_started + n_unknown)) -gt 0 ]; then
  class=waybill-defect
elif [ "$n_cnr" -gt 0 ]; then
  class=could-not-run stage=trust-root
else
  class=could-not-run stage=suite
fi

join() {
  local out="" item
  for item in "$@"; do
    out="${out:+$out, }$item"
  done
  printf '%s' "$out"
}

control_text=$control
if [ "$control" = failure ] && [ -n "$part" ]; then
  control_text="failure (part: $part)"
fi

evidence=""
add() {
  # add LABEL ITEMS... : append "LABEL: a, b" to the evidence line.
  local label=$1
  shift
  [ $# -gt 0 ] || return 0
  evidence="${evidence:+$evidence; }$label: $(join "$@")"
}
add failed ${failed[@]+"${failed[@]}"}
add "started, no verdict" ${started[@]+"${started[@]}"}
add "unknown verdict" ${unknown[@]+"${unknown[@]}"}
add could-not-run ${could_not_run[@]+"${could_not_run[@]}"}
add skipped ${skipped[@]+"${skipped[@]}"}
add passed ${passed[@]+"${passed[@]}"}
[ -n "$evidence" ] || evidence="no verdicts"
evidence="$evidence; control: $control_text"

printf 'class=%s\nstage=%s\nevidence=%s\n' "$class" "$stage" "$evidence"

if [ -n "$summary" ]; then
  {
    echo "### Keyless conformance: $class"
    echo
    if [ -n "$stage" ]; then
      echo "- Class: **$class** (stage: $stage)"
    else
      echo "- Class: **$class**"
    fi
    case "$class" in
      could-not-run) echo "- The failing tests did not judge waybill in this run." ;;
      waybill-defect) echo "- A test failed after its checks ran, and the control signed and verified against the same services." ;;
    esac
    line() {
      [ $# -gt 1 ] || return 0
      local label=$1
      shift
      echo "- $label: $(join "$@")"
    }
    line "Failed" ${failed[@]+"${failed[@]}"}
    line "Started, no verdict" ${started[@]+"${started[@]}"}
    line "Unknown verdict" ${unknown[@]+"${unknown[@]}"}
    line "Could not run" ${could_not_run[@]+"${could_not_run[@]}"}
    line "Skipped" ${skipped[@]+"${skipped[@]}"}
    line "Passed" ${passed[@]+"${passed[@]}"}
    echo "- Control: $control_text"
    echo "- Steps: setup $setup, build $build, suite $suite"
    echo
  } >> "$summary"
fi
