plugins {
    `java-library`
}

group = "io.opencore"
version = "1.0.0"

tasks.withType<JavaCompile>().configureEach {
    options.release.set(17)
    options.encoding = "UTF-8"
    // All selectors use production intermediary names for one exact game version.
    options.compilerArgs.add("-proc:none")
}

dependencies {
    compileOnly(project(":openbridge-api"))
    // Fabric Loader supplies Mixin. No game classes or third-party classes are shipped.
    compileOnly("net.fabricmc:sponge-mixin:0.15.5+mixin.0.8.7") { isTransitive = false }
    // The game owns Gson. Do not bundle a second implementation into the adapter.
    compileOnly("com.google.code.gson:gson:2.11.0") { isTransitive = false }
    testImplementation("com.google.code.gson:gson:2.11.0") { isTransitive = false }
    testImplementation(project(":openbridge-api"))
    testImplementation(libs.junit)
}
