#!/usr/bin/env bash
# Where can an absent parent or BOM POM come from online? Usage: parent-probe.sh OUT_DIR
set -uo pipefail
O=$1; mkdir -p "$O"; UA='waybill-measurement-probe'
for gav in org.springframework.boot:spring-boot-starter-parent:3.2.2 org.springframework.boot:spring-boot-dependencies:3.2.2; do
  IFS=: read -r g a v <<<"$gav"
  n="$a-$v"
  # deps.dev v3 requirements (declared manifest data)
  curl -sS -A "$UA" -o "$O/$n.requirements.json" -w "deps.dev requirements $gav: HTTP %{http_code} %{size_download}B %{time_total}s\n" \
    "https://api.deps.dev/v3/systems/maven/packages/${g}%3A${a}/versions/${v}:requirements"
  # Maven Central POM
  curl -sS -A "$UA" -o "$O/$n.pom" -w "Maven Central pom $gav: HTTP %{http_code} %{size_download}B %{time_total}s\n" \
    "https://repo.maven.apache.org/maven2/${g//.//}/${a}/${v}/${a}-${v}.pom"
done
# A parent deps.dev does not know (a private or synthetic one), three times
for i in 1 2 3; do
  curl -sS -A "$UA" -o "$O/unknown-$i.json" -w "deps.dev requirements unknown parent (run $i): HTTP %{http_code} %{time_total}s\n" \
    "https://api.deps.dev/v3/systems/maven/packages/org.waybill.fixture%3Awaybill-fixture-corp-parent/versions/3.0.0:requirements"
done
# The known parent, three more times (latency is min/median/max over N>=3)
for i in 1 2 3; do
  curl -sS -A "$UA" -o /dev/null -w "deps.dev requirements starter-parent (run $i): HTTP %{http_code} %{time_total}s\n" \
    "https://api.deps.dev/v3/systems/maven/packages/org.springframework.boot%3Aspring-boot-starter-parent/versions/3.2.2:requirements"
done
# Plan time: the parent of spring-guides/gs-rest-service `complete/` (331517b), Spring Boot 4.0.10
curl -sS -A "$UA" -o "$O/starter-parent-4.0.10.json" -w "deps.dev requirements starter-parent 4.0.10: HTTP %{http_code} %{size_download}B %{time_total}s\n" \
  "https://api.deps.dev/v3/systems/maven/packages/org.springframework.boot%3Aspring-boot-starter-parent/versions/4.0.10:requirements"
