# Contract: Gradle variable references (#2036)

**Readers:** `gradle/static_parser.rs` (Groovy `build.gradle`) and `kotlin_dsl/build_script.rs` (`build.gradle.kts`), through `gradle::variables`.

**Definitions** (literal right-hand side only: a quoted string or bare number):

| Form | Example |
|---|---|
| Groovy local | `def x = "1.0"` |
| extra properties | `ext.x = "1.0"`, `ext { x = '1.0' }`, `ext["x"] = "1.0"`, `project.ext.x = "1.0"` |
| buildscript extra | `buildscript { ext.x = "1.0" }` |
| Kotlin | `val x = "1.0"`, `extra["x"] = "1.0"`, `val x by extra("1.0")` |
| properties file | `x=1.0`, `x: 1.0` in `gradle.properties` |

**References:** `$x`, `${x}`, `${rootProject.x}`, `${rootProject.ext.x}`, `${project.x}`, `${property("x")}`, `${findProperty("x")}`, `${project.property("x")}`.

**Lookup order**, first hit wins:
1. the declaring build file (last assignment);
2. the project directory's `gradle.properties`;
3. the root's `gradle.properties`;
4. the root project's build file (the directory with `settings.gradle[.kts]`, at or above, within the scan root).

Measured on Gradle 8.10.2 (`measurements/gradle_order_probe.sh`): Gradle sets the root's `gradle.properties` on every project, so in a subproject it comes before the root build file's `ext`. In the root project itself, its own `ext` (step 1) wins.

The host's `~/.gradle/gradle.properties` is never read.

**Outcomes:**

| Coordinate | Output |
|---|---|
| all parts resolve | component at the resolved version, as a literal declaration would be |
| version unresolved | component with no version; C151 `Gradle variable <name> has no literal definition`; no `$` in version, purl or CPE |
| group or artifact unresolved | no component; C341 `gradle-variable-unresolved` naming the declaration |

**One-line blocks:** a declaration after `{` or `;` on the same line is read like one on its own line.
