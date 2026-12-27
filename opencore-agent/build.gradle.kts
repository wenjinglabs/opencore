import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.library)
    `maven-publish`
}

group = "io.opencore"
version = "1.0.0"

android {
    namespace = "io.opencore.agent"
    compileSdk = 37
    defaultConfig { minSdk = 29 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    publishing { singleVariant("release") { withSourcesJar() } }
}

kotlin.compilerOptions.jvmTarget.set(JvmTarget.JVM_17)
dependencies {
    api(project(":opencore"))
    api(libs.kotlinx.coroutines.android)
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.10.0")
    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
}

afterEvaluate {
    publishing.publications.create<MavenPublication>("release") {
        from(components["release"])
    }
}
