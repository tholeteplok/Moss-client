plugins {
    id("net.fabricmc.fabric-loom-remap") version "1.20.2"
}

val mcVersion = property("mc_version") as String
val modVersion = property("mod_version") as String
val modId = property("mod_id") as String
val modName = property("mod_name") as String
val loaderVersion = property("loader_version") as String
val fabricApiVersion = property("fabric_api_version") as String
val javaVersion = (property("java_version") as String).toInt()

version = "$modVersion+$mcVersion"
group = property("maven_group") as String

base {
    archivesName = "${property("archives_base_name")}-$mcVersion"
}

repositories {
    maven("https://maven.fabricmc.net/")
    mavenCentral()
}

dependencies {
    minecraft("com.mojang:minecraft:$mcVersion")
    mappings(loom.officialMojangMappings())
    modImplementation("net.fabricmc:fabric-loader:$loaderVersion")
    modImplementation("net.fabricmc.fabric-api:fabric-api:$fabricApiVersion")
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(javaVersion)
    }
    withSourcesJar()
}

tasks.processResources {
    inputs.property("version", modVersion)
    inputs.property("mc_version", mcVersion)
    inputs.property("loader_version", loaderVersion)
    inputs.property("java_version", javaVersion.toString())
    filesMatching("fabric.mod.json") {
        expand(
            "mod_id" to modId,
            "mod_name" to modName,
            "version" to modVersion,
            "mc_version" to mcVersion,
            "loader_version" to loaderVersion,
            "java_version" to javaVersion.toString(),
        )
    }
}

tasks.withType<JavaCompile>().configureEach {
    options.release = javaVersion
    options.encoding = "UTF-8"
}
