#!/usr/bin/env bash
# Spec 1975 (T003): what the scan's Gradle commands write into the project
# tree, run by hand in a pinned Gradle image (no Java on the dev host), with
# and without --project-cache-dir pointing outside the tree.
#   gradle_probe.sh <work-dir>
set -uo pipefail
W=$1; IMAGE=gradle:8.10.2-jdk17
rm -rf "$W"; mkdir -p "$W"
cat > "$W/probe.sh" <<'SH'
set -u
mk() {
  mkdir -p "$1/src/main/java"
  printf 'rootProject.name = "waybill-fixture-gradle"\n' > "$1/settings.gradle"
  printf 'plugins { id "java" }\n' > "$1/build.gradle"
  printf 'class A {}\n' > "$1/src/main/java/A.java"
}
mk_kts() {
  mkdir -p "$1/src/main/java"
  printf 'rootProject.name = "waybill-fixture-gradle"\n' > "$1/settings.gradle.kts"
  printf 'plugins { java }\n' > "$1/build.gradle.kts"
  printf 'class A {}\n' > "$1/src/main/java/A.java"
}
mk_buildsrc() {
  mk "$1"
  mkdir -p "$1/buildSrc/src/main/java"
  printf 'plugins { id "java" }\n' > "$1/buildSrc/build.gradle"
  printf 'class B {}\n' > "$1/buildSrc/src/main/java/B.java"
}
listing() { (cd "$1" && find . | LC_ALL=C sort); }
run() { # <label> <maker> <extra args...>
  label=$1; maker=$2; shift 2
  d=/work/$label; $maker "$d"; listing "$d" > /work/$label.before
  (cd "$d" && gradle projects --no-daemon --quiet "$@" > /dev/null 2>&1; echo "$label projects exit $?")
  (cd "$d" && gradle dependencies --configuration runtimeClasspath --no-daemon --quiet "$@" > /dev/null 2>&1; echo "$label dependencies exit $?")
  listing "$d" > /work/$label.after
  echo "$label created under the tree:"; LC_ALL=C comm -13 /work/$label.before /work/$label.after | sed 's/^/  /'
}
run plain mk
run cachedir mk --project-cache-dir /tmp/waybill-scratch-gradle
run kts mk_kts
run kts-cachedir mk_kts --project-cache-dir /tmp/waybill-scratch-gradle-kts
run buildsrc mk_buildsrc
run buildsrc-cachedir mk_buildsrc --project-cache-dir /tmp/waybill-scratch-gradle-bs
SH
docker run --rm -v "$W:/work" "$IMAGE" bash /work/probe.sh
