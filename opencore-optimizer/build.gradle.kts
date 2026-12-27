plugins {
    `java-library`
}

group = "io.opencore"
version = "1.0.0"

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

tasks.withType<JavaCompile>().configureEach {
    options.release.set(17)
    options.encoding = "UTF-8"
}

tasks.jar {
    archiveBaseName.set("opencore-optimizer")
    manifest {
        attributes(
            "Premain-Class" to "io.opencore.optimizer.OptimizerAgent",
            "Can-Redefine-Classes" to "false",
            "Can-Retransform-Classes" to "false",
            "Implementation-Title" to "opencore-optimizer",
            "Implementation-Version" to project.version,
            "License" to "Apache-2.0",
        )
    }
}

dependencies {
    // Fabric supplies ASM at runtime. Diagnostics degrade to sampling without it.
    compileOnly("org.ow2.asm:asm:9.8")
    compileOnly("org.ow2.asm:asm-tree:9.8")
    testImplementation("org.ow2.asm:asm:9.8")
    testImplementation("org.ow2.asm:asm-tree:9.8")
    testImplementation(libs.junit)
}
