import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
}

check(providers.gradleProperty("opencoreDevX64Only").orNull == "true")
android {
    namespace = "io.opencore.headless"
    compileSdk = 37
    defaultConfig {
        applicationId = "io.opencore.headless"
        minSdk = 29
        targetSdk = 37
        ndk { abiFilters += "x86_64" }
    }
    packaging.jniLibs.useLegacyPackaging = true
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin.compilerOptions.jvmTarget.set(JvmTarget.JVM_17)
dependencies {
    implementation(project(":opencore"))
    implementation(project(":opencore-agent"))
    implementation(project(":openbridge"))
    implementation(libs.kotlinx.coroutines.android)
}
