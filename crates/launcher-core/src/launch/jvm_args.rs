use std::collections::HashMap;
use std::path::Path;

use launcher_platform::memory::MemoryPlan;
use launcher_platform::paths::MossPaths;

use crate::auth::session::AuthenticatedSession;
use crate::error::{LauncherError, Result};
use crate::manifest::{ArgEntry, MergedVersionProfile, evaluate_rules};

pub struct JvmArgsContext<'a> {
    pub paths: &'a MossPaths,
    pub profile: &'a MergedVersionProfile,
    pub session: &'a AuthenticatedSession,
    pub memory: MemoryPlan,
    pub target_os: &'a str,
    pub target_arch: &'a str,
}

/// Menyusun daftar argumen diskrit untuk `javaw.exe` (tanpa shell string concatenation).
pub fn build_launch_args(ctx: &JvmArgsContext<'_>) -> Result<Vec<String>> {
    let game_dir = ctx.paths.version_dir(&ctx.profile.mc_version)?;
    let natives_dir = ctx.paths.natives_dir(&ctx.profile.mc_version)?;
    let client_jar = ctx.paths.client_jar(&ctx.profile.mc_version)?;
    let classpath = build_classpath(&ctx.paths.libraries_dir(), &client_jar, ctx.profile);

    let mut vars = HashMap::new();
    vars.insert("auth_player_name", ctx.session.username.clone());
    vars.insert("version_name", ctx.profile.id.clone());
    vars.insert("game_directory", game_dir.display().to_string());
    vars.insert("assets_root", ctx.paths.assets_dir().display().to_string());
    vars.insert("assets_index_name", ctx.profile.asset_index.id.clone());
    vars.insert("auth_uuid", ctx.session.uuid.clone());
    vars.insert("auth_access_token", ctx.session.mc_access_token.clone());
    vars.insert(
        "auth_xuid",
        ctx.session.xuid.clone().unwrap_or_default(),
    );
    vars.insert("clientid", String::new());
    vars.insert("user_type", "msa".to_string());
    vars.insert("version_type", "release".to_string());
    vars.insert("natives_directory", natives_dir.display().to_string());
    vars.insert("launcher_name", "MossClient".to_string());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").to_string());
    vars.insert("classpath", classpath);
    vars.insert("classpath_separator", ";".to_string());
    vars.insert(
        "library_directory",
        ctx.paths.libraries_dir().display().to_string(),
    );

    let mut args = Vec::new();
    // Heap clamping aman untuk Ryzen 3 5300U / Vega 6 / RAM 12 GB (tuning G1GC penuh di Fase 2)
    args.push(format!("-Xms{}M", ctx.memory.xms_mb));
    args.push(format!("-Xmx{}M", ctx.memory.xmx_mb));

    expand_args(&ctx.profile.jvm_args, &vars, ctx.target_os, ctx.target_arch, &mut args);

    // Pastikan mainClass, classpath, dan natives selalu ada walau JSON ringkas
    if !args.iter().any(|a| a.starts_with("-Djava.library.path=")) {
        args.push(format!("-Djava.library.path={}", natives_dir.display()));
    }
    if !args.iter().any(|a| a == "-cp" || a == "-classpath") {
        args.push("-cp".to_string());
        args.push(vars["classpath"].clone());
    }

    args.push(ctx.profile.main_class.clone());

    expand_args(
        &ctx.profile.game_args,
        &vars,
        ctx.target_os,
        ctx.target_arch,
        &mut args,
    );

    if let Some(leftover) = args.iter().find(|a| a.contains("${")) {
        return Err(LauncherError::LaunchBuild(format!(
            "placeholder belum tersubstitusi pada argumen: {leftover}"
        )));
    }

    Ok(args)
}

fn build_classpath(
    libraries_dir: &Path,
    client_jar: &Path,
    profile: &MergedVersionProfile,
) -> String {
    let mut entries: Vec<String> = profile
        .libraries
        .iter()
        .filter(|lib| !lib.is_native)
        .map(|lib| libraries_dir.join(&lib.rel_path).display().to_string())
        .collect();
    entries.push(client_jar.display().to_string());
    entries.join(";")
}

fn expand_args(
    entries: &[ArgEntry],
    vars: &HashMap<&str, String>,
    target_os: &str,
    target_arch: &str,
    out: &mut Vec<String>,
) {
    for entry in entries {
        match entry {
            ArgEntry::Simple(raw) => out.push(substitute_vars(raw, vars)),
            ArgEntry::Conditional { rules, value } => {
                if evaluate_rules(rules, target_os, target_arch) {
                    for raw in value.clone().into_vec() {
                        out.push(substitute_vars(&raw, vars));
                    }
                }
            }
        }
    }
}

fn substitute_vars(input: &str, vars: &HashMap<&str, String>) -> String {
    let mut result = input.to_string();
    for (k, v) in vars {
        let token = format!("${{{k}}}");
        if result.contains(&token) {
            result = result.replace(&token, v);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{AssetIndexRef, MergedLibrary};
    use chrono::Utc;

    #[test]
    fn substitutes_all_placeholders_and_preserves_spaced_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let spaced = tmp.path().join("Moss Client Data");
        let paths = MossPaths::from_root(&spaced);

        let profile = MergedVersionProfile {
            id: "fabric-loader-0.16.10-26.3".to_string(),
            mc_version: "26.3".to_string(),
            java_major: 25,
            main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
            asset_index: AssetIndexRef {
                id: "26".to_string(),
                sha1: "abc".to_string(),
                size: 10,
                url: "https://example.com".to_string(),
                total_size: Some(10),
            },
            client_jar_url: "https://example.com/client.jar".to_string(),
            client_jar_sha1: None,
            client_jar_size: None,
            libraries: vec![MergedLibrary {
                coordinate: "net.fabricmc:fabric-loader:0.16.10".to_string(),
                rel_path: "net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar".to_string(),
                url: "https://maven.fabricmc.net/x.jar".to_string(),
                sha1: None,
                size: None,
                is_native: false,
                extract_excludes: Vec::new(),
            }],
            jvm_args: vec![
                ArgEntry::Simple("-Djava.library.path=${natives_directory}".to_string()),
                ArgEntry::Simple("-cp".to_string()),
                ArgEntry::Simple("${classpath}".to_string()),
            ],
            game_args: vec![
                ArgEntry::Simple("--username".to_string()),
                ArgEntry::Simple("${auth_player_name}".to_string()),
                ArgEntry::Simple("--gameDir".to_string()),
                ArgEntry::Simple("${game_directory}".to_string()),
                ArgEntry::Simple("--assetsDir".to_string()),
                ArgEntry::Simple("${assets_root}".to_string()),
                ArgEntry::Simple("--accessToken".to_string()),
                ArgEntry::Simple("${auth_access_token}".to_string()),
                ArgEntry::Simple("--userType".to_string()),
                ArgEntry::Simple("${user_type}".to_string()),
            ],
        };

        let session = AuthenticatedSession {
            uuid: "uuid-123".to_string(),
            username: "Alex_MSA".to_string(),
            xuid: Some("999".to_string()),
            mc_access_token: "token-xyz".to_string(),
            mc_expires_at: Utc::now() + chrono::Duration::hours(1),
        };

        let args = build_launch_args(&JvmArgsContext {
            paths: &paths,
            profile: &profile,
            session: &session,
            memory: MemoryPlan {
                xms_mb: 4096,
                xmx_mb: 4096,
            },
            target_os: "windows",
            target_arch: "x86_64",
        })
        .unwrap();

        assert!(args.iter().any(|a| a == "-Xmx4096M"));
        assert!(args.iter().any(|a| a.contains("Moss Client Data")));
        assert!(args.iter().all(|a| !a.contains("${")));
        assert!(args.iter().any(|a| a == "msa"));
        assert!(args.iter().any(|a| a.contains(';')));
    }
}
