#!/usr/bin/env bash
# probe.sh: HTTP status (and identity field) for one name in two casings per registry.
set -u
p() { printf '%s\t%s\t' "$1" "$2"; curl -sS -o /tmp/probe.$$ -w '%{http_code}\t' -A waybill-probe "$2"; head -c 200 /tmp/probe.$$ | LC_ALL=C tr -d '\357\273\277' | tr '\n\t' '  '; echo; }
p crates https://crates.io/api/v1/crates/Serde
p crates https://crates.io/api/v1/crates/serde
p nuget https://api.nuget.org/v3-flatcontainer/Newtonsoft.Json/index.json
p nuget https://api.nuget.org/v3-flatcontainer/newtonsoft.json/index.json
p npm https://registry.npmjs.org/JSONStream
p npm https://registry.npmjs.org/jsonstream
p maven https://repo1.maven.org/maven2/com/google/guava/guava/maven-metadata.xml
p maven https://repo1.maven.org/maven2/com/google/guava/Guava/maven-metadata.xml
p golang https://proxy.golang.org/github.com/!sirupsen/logrus/@v/list
p golang https://proxy.golang.org/github.com/sirupsen/logrus/@v/list
p cocoapods https://cdn.cocoapods.org/all_pods_versions_a_f_2.txt
p hackage https://hackage.haskell.org/package/QuickCheck/preferred
p hackage https://hackage.haskell.org/package/quickcheck/preferred
rm -f /tmp/probe.$$
