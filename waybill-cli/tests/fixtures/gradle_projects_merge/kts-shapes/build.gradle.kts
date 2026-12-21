plugins { java }
val v = "1.0.0"
dependencies {
    implementation("org.waybill.fixture:waybill-fixture-literal:2.0.0")
    implementation(kotlin("stdlib"))
    implementation(project(":core"))
    implementation(platform("org.waybill.fixture:waybill-fixture-bom:1.0.0"))
    implementation("org.waybill.fixture:waybill-fixture-x:" + v)
    implementation(libs.waybill.alias)
    compileOnly("org.waybill.fixture:waybill-fixture-co:1.0.0")
}
