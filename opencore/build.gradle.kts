import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.process.ExecOperations
import javax.inject.Inject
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

// Production targets ARM64. Local builds can add x86_64 or target the emulator alone.
val x64Only = providers.gradleProperty("opencoreDevX64Only").orNull.toBoolean()
val targetAbis = when {
    x64Only -> listOf("x86_64")
    providers.gradleProperty("opencoreDevX64").orNull.toBoolean() -> listOf("arm64-v8a", "x86_64")
    else -> listOf("arm64-v8a")
}

// Build-time experiment only, never a JVM/runtime flag or default release change.
val experimentalSurfaceReady = providers.gradleProperty("opencoreExperimentalSurfaceReady")
    .orElse("false").get()
require(experimentalSurfaceReady == "true" || experimentalSurfaceReady == "false") {
    "opencoreExperimentalSurfaceReady must be true or false"
}

// Generate JNI inputs under build/. A stale manual copy in src/main/jniLibs
// must never shadow a newer engine or enter a published AAR.
abstract class BuildRustAndroid @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:InputFiles abstract val sources: ConfigurableFileCollection
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val ndkRevision: Property<String>
    @get:Internal abstract val ndk: DirectoryProperty
    @get:Internal abstract val workspace: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val targets = abis.get()
        val output = outputDir.get().asFile
        exec.exec {
            workingDir(workspace.get().asFile)
            environment("ANDROID_NDK_HOME", ndk.get().asFile.absolutePath)
            commandLine(listOf("cargo", "ndk") + targets.flatMap { listOf("-t", it) } +
                listOf("-P", "29", "-o", output.absolutePath, "build", "--locked", "--release", "-p", "opencore-ffi"))
        }
        for (abi in targets) check(output.resolve("$abi/libopencore.so").length() > 0)
    }
}

val engineNdk = "27.0.12077973"
val rustAndroid = tasks.register<BuildRustAndroid>("buildRustAndroid") {
    val rust = rootProject.layout.projectDirectory.dir("rust")
    workspace.set(rust)
    sources.from(rust.asFileTree.matching {
        include("Cargo.lock", "**/Cargo.toml", "**/*.rs", "**/.cargo/config.toml", "**/src/**")
        exclude("target/**")
    })
    abis.set(targetAbis)
    ndkRevision.set(engineNdk)
    ndk.set(androidComponents.sdkComponents.ndkDirectory)
    outputDir.set(layout.buildDirectory.dir("generated/rustJni/" + targetAbis.joinToString("-")))
}

// Check the actual checkout before creating a release. The scanner discovers
// new and untracked source files, so this task must not reuse cached results.
val verifyCoreLicenses = tasks.register<Exec>("verifyCoreLicenses") {
    group = "verification"
    description = "Validate the workspace licenses, bundled notices and source markers."
    val python = providers.gradleProperty("opencorePython")
        .orElse(if (File.separatorChar == '\\') "python" else "python3")
    workingDir(rootProject.projectDir)
    commandLine(python.get(), "-B", "scripts/audit_licenses.py")
}

tasks.matching { it.name == "preReleaseBuild" || it.name == "check" }.configureEach {
    dependsOn(verifyCoreLicenses)
}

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
        variant.sources.jniLibs?.addGeneratedSourceDirectory(rustAndroid, BuildRustAndroid::outputDir)
        variant.sources.assets?.addGeneratedSourceDirectory(
            syncOptimizerAsset,
            SyncOptimizerAgentJar::outputDir,
        )
    }
}

android {
    namespace = "io.opencore.core"
    compileSdk = 37
    ndkVersion = engineNdk
    val androidSources: NamedDomainObjectCollection<out com.android.build.api.dsl.AndroidSourceSet> = sourceSets
    androidSources.getByName("main").jniLibs.directories.clear()

    defaultConfig {
        minSdk = 29
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("proguard-rules.pro")
        ndk {
            abiFilters += targetAbis
        }

        // Pass OFF explicitly as well; CMake caches a previous ON configure.
        externalNativeBuild {
            cmake {
                arguments += "-DOPENCORE_EXPERIMENTAL_SURFACE_READY=" +
                    (if (experimentalSurfaceReady == "true") "ON" else "OFF")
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
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.annotation)
    androidTestImplementation(libs.junit)
    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
}
