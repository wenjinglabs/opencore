import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.library)
    `maven-publish`
}

group = "io.opencore"
version = "1.0.0"

val x64Only = providers.gradleProperty("opencoreDevX64Only").orNull.toBoolean()
val targetAbis = when {
    x64Only -> listOf("x86_64")
    providers.gradleProperty("opencoreDevX64").orNull.toBoolean() -> listOf("arm64-v8a", "x86_64")
    else -> listOf("arm64-v8a")
}

abstract class SyncOpenBridgeAgentJar : DefaultTask() {
    @get:InputFile
    abstract val inputJar: RegularFileProperty

    @get:InputFile
    abstract val gameJar: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun sync() {
        val directory = outputDir.get().asFile.resolve("openbridge")
        directory.mkdirs()
        inputJar.get().asFile.copyTo(directory.resolve("openbridge-api.jar"), overwrite = true)
        gameJar.get().asFile.copyTo(directory.resolve("openbridge-game.jar"), overwrite = true)
    }
}

val syncOpenBridgeAgentJar = tasks.register<SyncOpenBridgeAgentJar>("syncOpenBridgeAgentJar") {
    inputJar.set(project(":openbridge-api").tasks.named<Jar>("jar").flatMap { it.archiveFile })
    gameJar.set(project(":openbridge-game").tasks.named<Jar>("jar").flatMap { it.archiveFile })
    outputDir.set(layout.buildDirectory.dir("generated/openbridgeAssets"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(
            syncOpenBridgeAgentJar,
            SyncOpenBridgeAgentJar::outputDir,
        )
    }
}

android {
    namespace = "io.opencore.openbridge"
    compileSdk = 37
    ndkVersion = "27.0.12077973"

    defaultConfig {
        minSdk = 29
        consumerProguardFiles("proguard-rules.pro")
        ndk {
            abiFilters += targetAbis
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    externalNativeBuild {
        cmake {
            path = file("src/main/cpp/CMakeLists.txt")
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
            if ("x86_64" !in targetAbis) excludes += "**/x86_64/**"
            if (x64Only) excludes += "**/arm64-v8a/**"
        }
    }
}

afterEvaluate {
    publishing {
        publications {
            create<MavenPublication>("release") {
                from(components["release"])
                groupId = "io.opencore"
                artifactId = "openbridge"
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
    api(project(":openbridge-api"))
    // GameControl.status exposes StateFlow to consumers.
    api(libs.kotlinx.coroutines.android)
    testImplementation(libs.junit)
}
