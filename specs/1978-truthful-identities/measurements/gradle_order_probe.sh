#!/usr/bin/env bash
# Spec 1978 (T042, found by mutation v1): the order in which Gradle itself
# resolves a name used in a build file, across the project's build file and
# gradle.properties and the root project's.
#
#   gradle_order_probe.sh <work-dir> [image]
#
# Needs docker and a Gradle image (default gradle:8.10.2-jdk17), run with no
# network. The tree is streamed into the container, so no bind mount is
# needed. Measured 2026-12-18 on gradle:8.10.2-jdk17:
#
#   root a=rootprops b=rootbuild c=rootbuild
#   app-before a=rootprops b=rootprops c=appprops d=appprops e=appprops
#   app-after a=rootprops b=rootprops c=appprops d=appbuild e=appprops
#
# so for a subproject: its own build file's `ext` (after the assignment),
# its gradle.properties, the root's gradle.properties (b: rootprops, not the
# root build file's rootbuild), then the root build file. In the root
# project itself its own `ext` wins over its gradle.properties.
set -euo pipefail
w=$1 image=${2:-gradle:8.10.2-jdk17}
mkdir -p "$w/app"
printf "include ':app'\n" > "$w/settings.gradle"
printf "a=rootprops\nb=rootprops\nc=rootprops\n" > "$w/gradle.properties"
printf "ext.b = 'rootbuild'\next.c = 'rootbuild'\nprintln \"root a=\$a b=\$b c=\$c\"\n" > "$w/build.gradle"
printf "c=appprops\nd=appprops\ne=appprops\n" > "$w/app/gradle.properties"
printf "println \"app-before a=\$a b=\$b c=\$c d=\$d e=\$e\"\next.d = 'appbuild'\nprintln \"app-after a=\$a b=\$b c=\$c d=\$d e=\$e\"\n" > "$w/app/build.gradle"
tar -C "$w" -cf - . | docker run -i --rm --network none "$image" \
  sh -c 'mkdir -p /tmp/p && tar -C /tmp/p -xf - && cd /tmp/p && gradle -q --offline --no-daemon help 2>&1' \
  | grep -E '^(root|app)'
