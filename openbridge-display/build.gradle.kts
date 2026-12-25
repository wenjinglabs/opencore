import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.io.File
import java.util.Properties
import java.util.zip.ZipFile

plugins {
    alias(libs.plugins.android.library)
}

group = "io.opencore"
version = "1.0.0"

android {
    namespace = "io.opencore.openbridge.display"
    compileSdk = 37

    defaultConfig {
        minSdk = 29
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

val moduleJarName = "openbridge-display-${project.version}.jar"

val buildDynamicModule by tasks.registering {
    group = "openbridge"
    description = "Builds the dex jar distributed as a dynamically loaded openbridge display module"
    dependsOn("assembleRelease")
    val aarFile = layout.buildDirectory.file("outputs/aar/openbridge-display-release.aar")
    val outputJar = layout.buildDirectory.file("outputs/openbridge/$moduleJarName")
    inputs.file(aarFile)
    outputs.file(outputJar)
    doLast {
        val aar = aarFile.get().asFile
        require(aar.isFile) { "missing AAR: ${aar.absolutePath}" }
        val workDir = layout.buildDirectory.dir("tmp/openbridge-d8").get().asFile
        workDir.deleteRecursively()
        workDir.mkdirs()
        val classesJar = File(workDir, "classes.jar")
        ZipFile(aar).use { zip ->
            val entry = zip.getEntry("classes.jar")
                ?: error("AAR has no classes.jar: ${aar.absolutePath}")
            zip.getInputStream(entry).use { input ->
                classesJar.outputStream().use { output -> input.copyTo(output) }
            }
        }
        val sdkDir = findSdkDir()
        val d8Jar = File(sdkDir, "build-tools/37.0.0/lib/d8.jar")
        require(d8Jar.isFile) { "missing d8.jar: ${d8Jar.absolutePath}" }
        val androidJar = File(sdkDir, "platforms/android-37/android.jar")
        val outFile = outputJar.get().asFile
        outFile.parentFile.mkdirs()
        outFile.delete()
        val javaBinary = File(System.getProperty("java.home"), "bin/java")
        val command = mutableListOf(
            javaBinary.absolutePath,
            "-cp", d8Jar.absolutePath,
            "com.android.tools.r8.D8",
            "--release",
            "--min-api", "29",
            "--output", outFile.absolutePath,
        )
        if (androidJar.isFile) {
            command.add("--lib")
            command.add(androidJar.absolutePath)
        }
        command.add(classesJar.absolutePath)
        val process = ProcessBuilder(command)
            .redirectErrorStream(true)
            .start()
        val output = process.inputStream.bufferedReader().use { it.readText() }
        val code = process.waitFor()
        require(code == 0) { "d8 failed ($code): $output" }
        require(outFile.isFile && outFile.length() > 0L) {
            "d8 did not produce ${outFile.absolutePath}: $output"
        }
        logger.lifecycle("openbridge dynamic module: ${outFile.absolutePath} (${outFile.length()} bytes)")
    }
}

fun findSdkDir(): File {
    val localProps = Properties()
    val localFile = rootProject.file("local.properties")
    if (localFile.isFile) {
        localFile.inputStream().use { localProps.load(it) }
    }
    val raw = System.getenv("ANDROID_HOME")
        ?: System.getenv("ANDROID_SDK_ROOT")
        ?: localProps.getProperty("sdk.dir")
        ?: error("Android SDK not found (set ANDROID_HOME or local.properties sdk.dir)")
    return File(raw.replace("\\:", ":"))
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    compileOnly(project(":openbridge-api"))
}
