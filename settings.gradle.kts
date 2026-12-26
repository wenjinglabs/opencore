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
    }
}

rootProject.name = "opencore"
include(":opencore")
include(":opencore-multiplayer-api")
include(":opencore-compose")
include(":opencore-controls")
include(":opencore-optimizer")
include(":openbridge-api")
include(":openbridge")
include(":openbridge-display")
include(":openbridge-sensors")
include(":openbridge-input")
include(":openbridge-audio")
include(":openbridge-camera")
include(":sample")
