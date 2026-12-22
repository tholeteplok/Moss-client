use std::collections::BTreeMap;

use crate::error::{LauncherError, Result};
use crate::manifest::fabric::FabricProfileJson;
use crate::manifest::mojang::{ArgEntry, AssetIndexRef, Library, VersionMetadata, evaluate_rules};

#[derive(Debug, Clone)]
pub struct MergedLibrary {
    pub coordinate: String,
    pub rel_path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub is_native: bool,
    pub extract_excludes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MergedVersionProfile {
    pub id: String,
    pub mc_version: String,
    pub java_major: u32,
    pub main_class: String,
    pub asset_index: AssetIndexRef,
    pub client_jar_url: String,
    pub client_jar_sha1: Option<String>,
    pub client_jar_size: Option<u64>,
    pub libraries: Vec<MergedLibrary>,
    pub game_args: Vec<ArgEntry>,
    pub jvm_args: Vec<ArgEntry>,
}

/// Menggabungkan profil Mojang dan Fabric Loader (Fabric menang pada konflik artifact Maven).
pub fn merge_fabric_over_mojang(
    mojang: &VersionMetadata,
    fabric: &FabricProfileJson,
    target_os: &str,
    target_arch: &str,
) -> Result<MergedVersionProfile> {
    let java_major = mojang
        .java_version
        .as_ref()
        .map(|j| j.major_version)
        .unwrap_or(21);

    // Deduplikasi memakai key `group:artifact:classifier` agar versi Fabric menimpa Mojang (mis. ASM).
    let mut libs: BTreeMap<String, MergedLibrary> = BTreeMap::new();

    for lib in &mojang.libraries {
        for resolved in resolve_library(lib, target_os, target_arch)? {
            let key = maven_dedup_key(&resolved.coordinate, resolved.is_native)?;
            libs.insert(key, resolved);
        }
    }

    for lib in &fabric.libraries {
        for resolved in resolve_library(lib, target_os, target_arch)? {
            let key = maven_dedup_key(&resolved.coordinate, resolved.is_native)?;
            libs.insert(key, resolved);
        }
    }

    let mut game_args = mojang
        .arguments
        .as_ref()
        .map(|a| a.game.clone())
        .unwrap_or_default();
    let mut jvm_args = mojang
        .arguments
        .as_ref()
        .map(|a| a.jvm.clone())
        .unwrap_or_default();

    if let Some(fab_args) = &fabric.arguments {
        game_args.extend(fab_args.game.clone());
        jvm_args.extend(fab_args.jvm.clone());
    }

    Ok(MergedVersionProfile {
        id: fabric.id.clone(),
        mc_version: mojang.id.clone(),
        java_major,
        main_class: fabric.main_class.clone(),
        asset_index: mojang.asset_index.clone(),
        client_jar_url: mojang.downloads.client.url.clone(),
        client_jar_sha1: mojang.downloads.client.sha1.clone(),
        client_jar_size: mojang.downloads.client.size,
        libraries: libs.into_values().collect(),
        game_args,
        jvm_args,
    })
}

fn resolve_library(
    lib: &Library,
    target_os: &str,
    target_arch: &str,
) -> Result<Vec<MergedLibrary>> {
    if !evaluate_rules(&lib.rules, target_os, target_arch) {
        return Ok(Vec::new());
    }

    let excludes = lib
        .extract
        .as_ref()
        .map(|e| e.exclude.clone())
        .unwrap_or_default();

    let mut out = Vec::new();
    let is_artifact_native = lib.name.contains(":natives-");

    if let Some(downloads) = &lib.downloads {
        if let Some(artifact) = &downloads.artifact {
            let rel_path = match &artifact.path {
                Some(p) => p.clone(),
                None => maven_coordinate_to_path(&lib.name)?,
            };
            out.push(MergedLibrary {
                coordinate: lib.name.clone(),
                rel_path,
                url: artifact.url.clone(),
                sha1: artifact.sha1.clone(),
                size: artifact.size,
                is_native: is_artifact_native,
                extract_excludes: excludes.clone(),
            });
        }

        if let Some(classifier_key) = lib.natives.get(target_os) {
            let resolved_classifier = classifier_key.replace(
                "${arch}",
                match target_arch {
                    "x86_64" | "amd64" | "x64" => "64",
                    _ => "32",
                },
            );
            if let Some(native_art) = downloads.classifiers.get(&resolved_classifier) {
                let rel_path = match &native_art.path {
                    Some(p) => p.clone(),
                    None => maven_coordinate_to_path(&format!("{}:{resolved_classifier}", lib.name))?,
                };
                out.push(MergedLibrary {
                    coordinate: format!("{}:{resolved_classifier}", lib.name),
                    rel_path,
                    url: native_art.url.clone(),
                    sha1: native_art.sha1.clone(),
                    size: native_art.size,
                    is_native: true,
                    extract_excludes: excludes,
                });
            }
        }
    } else {
        // Format library Fabric Meta (`name` + optional base `url`)
        let rel_path = maven_coordinate_to_path(&lib.name)?;
        let base_url = lib
            .url
            .as_deref()
            .unwrap_or("https://libraries.minecraft.net/");
        let base = if base_url.ends_with('/') {
            base_url.to_string()
        } else {
            format!("{base_url}/")
        };
        out.push(MergedLibrary {
            coordinate: lib.name.clone(),
            url: format!("{base}{rel_path}"),
            rel_path,
            sha1: None,
            size: None,
            is_native: is_artifact_native,
            extract_excludes: excludes,
        });
    }

    Ok(out)
}

/// Mengubah `group:artifact:version[:classifier]` menjadi path Maven relatif.
pub fn maven_coordinate_to_path(coord: &str) -> Result<String> {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return Err(LauncherError::InvalidMavenCoordinate(coord.to_string()));
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let file = match parts.get(3) {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    Ok(format!("{group_path}/{artifact}/{version}/{file}"))
}

fn maven_dedup_key(coord: &str, is_native: bool) -> Result<String> {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() < 3 {
        return Err(LauncherError::InvalidMavenCoordinate(coord.to_string()));
    }
    let classifier = parts.get(3).copied().unwrap_or("");
    let tag = if is_native { "native" } else { "lib" };
    Ok(format!("{}:{}:{classifier}:{tag}", parts[0], parts[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::mojang::{
        AssetIndexRef, JavaVersionRef, LibraryDownloads, VersionDownloads,
    };
    use std::collections::HashMap;

    #[test]
    fn fabric_overrides_mojang_library_and_keeps_dynamic_java_major() {
        let mojang = VersionMetadata {
            id: "26.3".to_string(),
            main_class: "net.minecraft.client.main.Main".to_string(),
            asset_index: AssetIndexRef {
                id: "26".to_string(),
                sha1: "abc".to_string(),
                size: 100,
                url: "https://example.com/idx.json".to_string(),
                total_size: Some(100),
            },
            assets: "26".to_string(),
            downloads: VersionDownloads {
                client: crate::manifest::mojang::DownloadArtifact {
                    path: None,
                    sha1: Some("deadbeef".to_string()),
                    size: Some(1024),
                    url: "https://example.com/client.jar".to_string(),
                },
            },
            java_version: Some(JavaVersionRef {
                component: Some("java-runtime-delta".to_string()),
                major_version: 25,
            }),
            libraries: vec![Library {
                name: "org.ow2.asm:asm:9.6".to_string(),
                url: None,
                downloads: Some(LibraryDownloads {
                    artifact: Some(crate::manifest::mojang::DownloadArtifact {
                        path: Some("org/ow2/asm/asm/9.6/asm-9.6.jar".to_string()),
                        sha1: Some("old".to_string()),
                        size: Some(1),
                        url: "https://libraries.minecraft.net/org/ow2/asm/asm/9.6/asm-9.6.jar"
                            .to_string(),
                    }),
                    classifiers: HashMap::new(),
                }),
                rules: Vec::new(),
                natives: HashMap::new(),
                extract: None,
            }],
            arguments: None,
            minecraft_arguments: None,
            kind: Some("release".to_string()),
        };

        let fabric = FabricProfileJson {
            id: "fabric-loader-0.16.10-26.3".to_string(),
            inherits_from: "26.3".to_string(),
            main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
            arguments: None,
            libraries: vec![Library {
                name: "org.ow2.asm:asm:9.7.1".to_string(),
                url: Some("https://maven.fabricmc.net/".to_string()),
                downloads: None,
                rules: Vec::new(),
                natives: HashMap::new(),
                extract: None,
            }],
        };

        let merged = merge_fabric_over_mojang(&mojang, &fabric, "windows", "x86_64").unwrap();
        assert_eq!(merged.java_major, 25);
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(merged.libraries.len(), 1);
        assert_eq!(merged.libraries[0].coordinate, "org.ow2.asm:asm:9.7.1");
        assert_eq!(
            merged.libraries[0].url,
            "https://maven.fabricmc.net/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar"
        );
    }

    #[test]
    fn converts_maven_coordinates_with_and_without_classifier() {
        assert_eq!(
            maven_coordinate_to_path("net.fabricmc:fabric-loader:0.16.10").unwrap(),
            "net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
        assert_eq!(
            maven_coordinate_to_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
    }
}
