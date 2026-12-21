# What the binary tier emits from inside a JAR today (T020, main `2bf8432`)

Claiming a path keeps binary discovery from listing it and from opening it (research R8). So before the Maven reader claims the JARs it identifies, this records what main's binary tier emits for JARs, offline with an empty `HOME`:

| Tree | JAR contents | Components |
|---|---|---|
| `maven/executable_jar` (fixtures `891f634`) | classes, `pom.properties`, `pom.xml` | `pkg:maven/com.example/sbom-fixture@1.0.0` and `pkg:generic/sbom-fixture-1.0.0.jar`, both citing the JAR |
| `maven/fat-jar-three-vendored.jar` (fixtures `891f634`) | three vendored `pom.properties` (guava, commons-lang3, jackson-databind) | the three `pkg:maven` components and `pkg:generic/fat-jar-three-vendored.jar` |
| a synthetic JAR with `pom.properties` and an embedded Mach-O dylib (`native/libwaybillfixture.dylib`, 773,272 bytes) | the library | `pkg:maven/org.waybill.fixture/waybill-fixture-native@1.0.0` and `pkg:generic/waybill-fixture-native-1.0.0.jar`; nothing for the library |
| `realjar-probe.sh` (junit 4.13.2 in a repository inside the tree) | classes | `pkg:maven/junit/junit@4.13.2` and `pkg:generic/junit-4.13.2.jar` (`unowned-archive`) |

**Result:** for these JARs the binary tier emits only the archive itself, and nothing from its contents. The Maven reader identifies the JAR, and a vendored JAR's coordinates, on its own. Claiming the JAR therefore loses nothing but the duplicate `pkg:generic` component, so T022 claims it (R8's first option) rather than narrowing to a listing-only predicate.
