plugins {
    `java-library`
    `maven-publish`
}

group = "io.opencore"
version = "1.0.0"

java {
    sourceCompatibility = JavaVersion.VERSION_1_8
    targetCompatibility = JavaVersion.VERSION_1_8
    withSourcesJar()
}

tasks.withType<JavaCompile>().configureEach {
    options.release.set(8)
    options.encoding = "UTF-8"
}

tasks.jar {
    manifest {
        attributes(
            "Premain-Class" to "io.opencore.openbridge.OpenBridgeAgent",
            "Implementation-Title" to "openbridge-api",
            "Implementation-Version" to project.version,
        )
    }
}

publishing {
    publications {
        create<MavenPublication>("release") {
            from(components["java"])
            groupId = "io.opencore"
            artifactId = "openbridge-api"
            version = "1.0.0"
        }
    }
}

dependencies {
    testImplementation(libs.junit)
}
