pluginManagement {
    repositories {
        maven("https://maven.fabricmc.net/") { name = "Fabric" }
        maven("https://maven.kikugie.dev/releases") { name = "KikuGie Releases" }
        gradlePluginPortal()
        mavenCentral()
    }
}

plugins {
    id("dev.kikugie.stonecutter") version "0.10.1"
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}

rootProject.name = "moss-client-mod"

stonecutter {
    create(rootProject) {
        // Anchor 1: legacy obfuscated era (Java 21, Mojmap, fabric-loom-remap)
        version("1.21.11", "1.21.11").buildscript("build.legacy.gradle.kts")
        // Anchor 2: modern unobfuscated era (Java 25, net.fabricmc.fabric-loom)
        version("26.3", "26.3").buildscript("build.modern.gradle.kts")

        vcsVersion = "26.3"
    }
}
