import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val localProps = Properties().apply {
    val file = rootProject.file("local.properties")
    if (file.isFile) {
        file.inputStream().use(::load)
    }
}
val runtimeManifestUrl = (
    localProps.getProperty("opencore.runtimeManifestUrl")
        ?: System.getenv("OPENCORE_RUNTIME_MANIFEST_URL")
        ?: ""
).trim().replace("\\", "\\\\").replace("\"", "\\\"")

android {
    namespace = "io.opencore.sample"
    compileSdk = 37

    defaultConfig {
        applicationId = "io.opencore.sample"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1.0.0"
        if (providers.gradleProperty("opencoreDevX64Only").orNull.toBoolean()) {
            ndk { abiFilters += "x86_64" }
        }
        buildConfigField("String", "RUNTIME_MANIFEST_URL", "\"$runtimeManifestUrl\"")
    }
    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(project(":opencore"))
    implementation(project(":opencore-compose"))
    implementation(project(":opencore-controls"))
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.runtime)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.activity.compose)
}
