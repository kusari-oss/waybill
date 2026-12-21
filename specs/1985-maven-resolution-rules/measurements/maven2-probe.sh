#!/usr/bin/env bash
# Maven II probe: #2099, #2100, #1776, #1777, #2028 (Maven half) on synthetic
# waybill-fixture-* trees. Usage: maven2-probe.sh WAYBILL_BIN OUT_DIR
# Every scan is --offline with an empty HOME unless the case says otherwise.
set -euo pipefail
B=$1; W=$2
rm -rf "${W:?}"; mkdir -p "$W"
pom() { mkdir -p "$(dirname "$1")"; cat > "$1"; }
jar() { mkdir -p "$(dirname "$1")"; python3 -I -c 'import sys, zipfile; z = zipfile.ZipFile(sys.argv[1], "w"); z.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\n"); z.close()' "$1"; }
scan() { # scan NAME PATH HOME [extra args...]
  local n=$1 p=$2 h=$3; shift 3
  mkdir -p "$h"
  HOME="$h" "$B" --offline sbom scan --path "$p" --no-deep-hash --format cyclonedx-json --output "$W/$n.cdx.json" "$@" 2>"$W/$n.err" || echo "$n: scan exit $?"
}
show() { # show NAME REGEX: matching components with version, scope, tier, C151, incoming edges
  python3 -I - "$W/$1.cdx.json" "$2" "$1" <<'EOF'
import json, sys, re
d = json.load(open(sys.argv[1])); rx = re.compile(sys.argv[2]); name = sys.argv[3]
comps = []
def walk(cs):
    for c in cs or []:
        comps.append(c); walk(c.get("components"))
walk(d.get("components")); comps.append(d.get("metadata", {}).get("component") or {})
inc = {}
for dep in d.get("dependencies") or []:
    for t in dep.get("dependsOn") or []:
        inc.setdefault(t, []).append(dep["ref"])
def prop(c, k): return next((p["value"] for p in c.get("properties") or [] if p["name"] == k), "-")
for c in comps:
    p = c.get("purl") or ""
    if not rx.search(p): continue
    froms = [f.split("?")[0].replace("pkg:maven/", "") for f in inc.get(c.get("bom-ref"), [])]
    print(f"  {name}: {p}  scope={c.get('scope', '-')}  lifecycle={prop(c, 'waybill:lifecycle-scope')}  tier={prop(c, 'waybill:sbom-tier')}  "
          f"src={prop(c, 'waybill:source-type')}  c151={prop(c, 'waybill:unresolved-reason')[:90]}  from={froms}")
props = {p["name"]: p["value"] for p in d.get("metadata", {}).get("properties") or []}
print(f"  {name}: completeness={props.get('waybill:graph-completeness')} {props.get('waybill:graph-completeness-reason', '')}")
EOF
}

P='<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion>'

# --- #2099: a managed scope and a transitive dependency (local repository in the tree)
T=$W/t2099; R=$T/root/.m2/repository/org/waybill/fixture/ext
pom "$T/app/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version>
<dependencyManagement><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-transitive</artifactId><version>1.0.0</version><scope>test</scope></dependency></dependencies></dependencyManagement>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version></dependency></dependencies></project>
EOF
pom "$R/waybill-fixture-lib/1.0.0/waybill-fixture-lib-1.0.0.pom" <<EOF
$P<groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-transitive</artifactId><version>1.0.0</version></dependency></dependencies></project>
EOF
pom "$R/waybill-fixture-transitive/1.0.0/waybill-fixture-transitive-1.0.0.pom" <<EOF
$P<groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-transitive</artifactId><version>1.0.0</version></project>
EOF
jar "$R/waybill-fixture-lib/1.0.0/waybill-fixture-lib-1.0.0.jar"; jar "$R/waybill-fixture-transitive/1.0.0/waybill-fixture-transitive-1.0.0.jar"
echo "#2099 managed scope, transitive:"; scan t2099 "$T" "$W/h-empty"; show t2099 'fixture-(lib|transitive)'

# --- #2099 (version): a managed version and a transitive dependency
T=$W/t2099v; R=$T/root/.m2/repository/org/waybill/fixture/ext
pom "$T/app/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version>
<dependencyManagement><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-transitive</artifactId><version>2.0.0</version></dependency></dependencies></dependencyManagement>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version></dependency></dependencies></project>
EOF
pom "$R/waybill-fixture-lib/1.0.0/waybill-fixture-lib-1.0.0.pom" <<EOF
$P<groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-transitive</artifactId><version>1.0.0</version></dependency></dependencies></project>
EOF
for v in 1.0.0 2.0.0; do pom "$R/waybill-fixture-transitive/$v/waybill-fixture-transitive-$v.pom" <<EOF
$P<groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-transitive</artifactId><version>$v</version></project>
EOF
done
echo "#2099 managed version, transitive:"; scan t2099v "$T" "$W/h-empty"; show t2099v 'fixture-(lib|transitive)@'
# The same tree with each version's JAR beside its POM (the scope case has JARs)
cp -R "$T" "$W/t2099vj"; T=$W/t2099vj; R=$T/root/.m2/repository/org/waybill/fixture/ext
jar "$R/waybill-fixture-lib/1.0.0/waybill-fixture-lib-1.0.0.jar"
for v in 1.0.0 2.0.0; do jar "$R/waybill-fixture-transitive/$v/waybill-fixture-transitive-$v.jar"; done
echo "#2099 managed version, transitive, with JARs:"; scan t2099vj "$T" "$W/h-empty"; show t2099vj 'fixture-(lib|transitive)@'
# Plan-time control: the same tree without the app's dependencyManagement (one variable)
cp -R "$T" "$W/t2099vn"; python3 -I -c 'import re, sys, pathlib; p = pathlib.Path(sys.argv[1]); p.write_text(re.sub(r"<dependencyManagement>.*?</dependencyManagement>", "", p.read_text(), flags=re.S))' "$W/t2099vn/app/pom.xml"
echo "#2099 control: the same tree, management removed:"; scan t2099vn "$W/t2099vn" "$W/h-empty"; show t2099vn 'fixture-(lib|transitive)@'

# --- the walk and a dependency's non-transitive scopes (Maven: test, provided and optional do not propagate)
T=$W/twalk; R=$T/root/.m2/repository/org/waybill/fixture/ext
pom "$T/app/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version></dependency></dependencies></project>
EOF
pom "$R/waybill-fixture-lib/1.0.0/waybill-fixture-lib-1.0.0.pom" <<EOF
$P<groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version><dependencies>
<dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-compiled</artifactId><version>1.0.0</version></dependency>
<dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-tested</artifactId><version>1.0.0</version><scope>test</scope></dependency>
<dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-provided</artifactId><version>1.0.0</version><scope>provided</scope></dependency>
<dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-optional</artifactId><version>1.0.0</version><optional>true</optional></dependency>
</dependencies></project>
EOF
jar "$R/waybill-fixture-lib/1.0.0/waybill-fixture-lib-1.0.0.jar"
echo "walk: a dependency's test, provided and optional dependencies:"; scan twalk "$T" "$W/h-empty"; show twalk 'fixture-(compiled|tested|provided|optional)@'
# Plan-time control: lib declared test scope; its compile dependency's scope
cp -R "$T" "$W/twalkt"; python3 -I -c 'import sys, pathlib; p = pathlib.Path(sys.argv[1]); o = "<artifactId>waybill-fixture-lib</artifactId><version>1.0.0</version></dependency>"; t = p.read_text(); assert t.count(o) == 1; p.write_text(t.replace(o, o.replace("</version>", "</version><scope>test</scope>")))' "$W/twalkt/app/pom.xml"
echo "walk control: lib is a test dependency:"; scan twalkt "$W/twalkt" "$W/h-empty"; show twalkt 'fixture-(lib|compiled)@'

# --- edges by name: two dependencies with one artifactId in different groups, and a reactor module of another version
T=$W/tcollide
pom "$T/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version><dependencies>
<dependency><groupId>org.waybill.fixture.a</groupId><artifactId>util</artifactId><version>1.0.0</version></dependency>
<dependency><groupId>org.waybill.fixture.b</groupId><artifactId>util</artifactId><version>2.0.0</version></dependency>
</dependencies></project>
EOF
echo "edges: one artifactId, two groups:"; scan tcollide "$T" "$W/h-empty"; show tcollide '/util@'
T=$W/tversion
pom "$T/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-reactor</artifactId><version>7.0.0</version><packaging>pom</packaging><modules><module>core</module></modules></project>
EOF
pom "$T/core/pom.xml" <<EOF
$P<parent><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-reactor</artifactId><version>7.0.0</version></parent><artifactId>waybill-fixture-core</artifactId></project>
EOF
pom "$T/examples/demo/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-demo</artifactId><version>1.0.0</version>
<dependencies><dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-core</artifactId><version>5.1.0</version></dependency></dependencies></project>
EOF
echo "edges: a project outside the reactor declares another version of a module:"; scan tversion "$T" "$W/h-empty"; show tversion 'fixture-core@'

# --- #2100: a parent only in the host's local repository
T=$W/t2100; H=$W/h-m2; HR=$H/.m2/repository/org/waybill/fixture/waybill-fixture-corp-parent/3.0.0
pom "$T/pom.xml" <<EOF
$P<parent><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-corp-parent</artifactId><version>3.0.0</version><relativePath/></parent>
<artifactId>waybill-fixture-svc</artifactId>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-managed</artifactId></dependency></dependencies></project>
EOF
pom "$HR/waybill-fixture-corp-parent-3.0.0.pom" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-corp-parent</artifactId><version>3.0.0</version><packaging>pom</packaging>
<dependencyManagement><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-managed</artifactId><version>5.5.5</version><scope>test</scope></dependency></dependencies></dependencyManagement></project>
EOF
echo "#2100 host repository:"; scan t2100-empty "$T" "$W/h-empty"; show t2100-empty 'fixture-managed'
scan t2100-m2 "$T" "$H"; show t2100-m2 'fixture-managed'
M2_REPO="$H/.m2/repository" scan t2100-m2repo "$T" "$W/h-empty"; show t2100-m2repo 'fixture-managed'
# The same parent in the tree's own repository (managing 1.1.1) and in the host's (5.5.5): which decides?
cp -R "$T" "$W/t2100both"; TR=$W/t2100both/root/.m2/repository/org/waybill/fixture/waybill-fixture-corp-parent/3.0.0
pom "$TR/waybill-fixture-corp-parent-3.0.0.pom" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-corp-parent</artifactId><version>3.0.0</version><packaging>pom</packaging>
<dependencyManagement><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-managed</artifactId><version>1.1.1</version></dependency></dependencies></dependencyManagement></project>
EOF
scan t2100-tree "$W/t2100both" "$W/h-empty"; show t2100-tree 'fixture-managed@'
scan t2100-both "$W/t2100both" "$H"; show t2100-both 'fixture-managed@'

# --- #1776 (second half): a module scanned alone, its parent one directory up
T=$W/t1776
pom "$T/pom.xml" <<EOF
$P<groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-reactor</artifactId><version>1.0.0</version><packaging>pom</packaging><modules><module>app</module></modules>
<dependencyManagement><dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-x</artifactId><version>1.4.19</version></dependency></dependencies></dependencyManagement></project>
EOF
pom "$T/app/pom.xml" <<EOF
$P<parent><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-reactor</artifactId><version>1.0.0</version></parent><artifactId>waybill-fixture-app</artifactId>
<dependencies><dependency><groupId>org.waybill.fixture.ext</groupId><artifactId>waybill-fixture-x</artifactId></dependency></dependencies></project>
EOF
echo "#1776 module scanned alone (parent at ../pom.xml), and the reactor from its root:"
scan t1776-module "$T/app" "$W/h-empty"; show t1776-module 'fixture-x'
scan t1776-root "$T" "$W/h-empty"; show t1776-root 'fixture-(x|app)'

# --- #1777: --project-discovery=root-only on a reactor (same tree)
echo "#1777 root-only:"; scan t1777-rootonly "$T" "$W/h-empty" --project-discovery=root-only; show t1777-rootonly 'fixture-(x|app|reactor)'

# --- #2028 (Maven half): a Gradle and a Maven template with one coordinate
T=$W/t2028
mkdir -p "$T/gradle-tpl" "$T/maven-tpl"
printf "rootProject.name = 'HelloWorld'\n" > "$T/gradle-tpl/settings.gradle"
printf "plugins { id 'java' }\ngroup = 'helloworld'\nversion = '1.0'\ndependencies { testImplementation 'junit:junit:4.12' }\n" > "$T/gradle-tpl/build.gradle"
pom "$T/maven-tpl/pom.xml" <<EOF
$P<groupId>helloworld</groupId><artifactId>HelloWorld</artifactId><version>1.0</version>
<dependencies><dependency><groupId>junit</groupId><artifactId>junit</artifactId><version>4.13.1</version><scope>test</scope></dependency></dependencies></project>
EOF
echo "#2028 two templates, one coordinate:"; scan t2028 "$T" "$W/h-empty"; show t2028 'junit|HelloWorld'
