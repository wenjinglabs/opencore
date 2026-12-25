import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.library)
    `maven-publish`
    // 注意：本模块是极薄 Kotlin 壳，禁止 UI 与重型 JVM 依赖，见 scripts/gate_core_purity.sh
}

group = "io.opencore"
version = "1.0.0"

// Local dev builds may include x86_64 (for native x86_64 emulators) with
// -PopencoreDevX64=true. Release publication stays arm64-v8a only by default.
val includeDevX64 = providers.gradleProperty("opencoreDevX64").orNull?.toBoolean() ?: false

android {
    namespace = "io.opencore.core"
    compileSdk = 37
    ndkVersion = "27.0.12077973"

    defaultConfig {
        minSdk = 29
        consumerProguardFiles("proguard-rules.pro")
        ndk {
            // Release baseline: arm64-v8a only (ADR-2/ADR-8); dev opt-in adds x86_64.
            abiFilters += if (includeDevX64) {
                listOf("arm64-v8a", "x86_64")
            } else {
                listOf("arm64-v8a")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    externalNativeBuild {
        cmake {
            path = file("../native/CMakeLists.txt")
            version = "3.22.1"
        }
    }
    publishing {
        singleVariant("release") {
            withSourcesJar()
        }
    }
    packaging {
        jniLibs {
            if (!includeDevX64) {
                excludes += "**/x86_64/**"
            }
        }
    }
}

afterEvaluate {
    publishing {
        publications {
            create<MavenPublication>("release") {
                from(components["release"])
                groupId = "io.opencore"
                artifactId = "opencore"
                version = "1.0.0"
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(libs.kotlinx.coroutines.android)
    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
}
