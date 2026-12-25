import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.bundling.Jar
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

// Bundle the pure-Java optimization agent as an asset; the JVM game process
// needs a real jar path for -javaagent, not Android dex classes.
abstract class SyncOptimizerAgentJar : DefaultTask() {
    @get:InputFile
    abstract val inputJar: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun sync() {
        val directory = outputDir.get().asFile.resolve("optimizer")
        directory.mkdirs()
        inputJar.get().asFile.copyTo(directory.resolve("opencore-optimizer.jar"), overwrite = true)
    }
}

val syncOptimizerAsset = tasks.register<SyncOptimizerAgentJar>("syncOptimizerAgentJar") {
    inputJar.set(project(":opencore-optimizer").tasks.named<Jar>("jar").flatMap { it.archiveFile })
    outputDir.set(layout.buildDirectory.dir("generated/opencoreAssets"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(
            syncOptimizerAsset,
            SyncOptimizerAgentJar::outputDir,
        )
    }
}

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
