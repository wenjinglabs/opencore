pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

plugins {
    id("org.gradle.toolchains.foojay-resolver-convention") version("0.8.0")
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        maven("https://maven.fabricmc.net/") {
            content { includeModule("net.fabricmc", "sponge-mixin") }
        }
    }
}

rootProject.name = "opencore"
include(":opencore")
include(":opencore-agent")
include(":opencore-plugins")
include(":opencore-compose")
include(":opencore-controls")
include(":opencore-optimizer")
include(":openbridge-api")
include(":openbridge-game")
include(":openbridge")
include(":openbridge-display")
include(":openbridge-sensors")
include(":openbridge-input")
include(":openbridge-audio")
include(":openbridge-camera")
include(":sample")
if (providers.gradleProperty("opencoreHeadless").orNull == "true") include(":headless-test")
