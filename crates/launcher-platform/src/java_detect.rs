use std::path::{Path, PathBuf};

use crate::paths::MossPaths;

/// Mencari executable `javaw.exe` (atau fallback `java.exe`) untuk `java_major`.
///
/// Prioritas:
/// 1. Runtime terkelola di `%APPDATA%\MossClient\shared\runtimes\java-<major>\`
/// 2. Jika `allow_system_fallback = true`, pindai instalasi JDK/JRE standar Windows
///    (mis. Eclipse Adoptium, Microsoft, Zulu, Oracle).
pub fn find_java_executable(
    paths: &MossPaths,
    java_major: u32,
    allow_system_fallback: bool,
) -> Option<PathBuf> {
    let managed = paths.runtime_dir(java_major);
    if let Some(exe) = find_exe_inside_runtime(&managed) {
        return Some(exe);
    }

    if !allow_system_fallback {
        return None;
    }

    let search_roots = [
        PathBuf::from(r"C:\Program Files\Eclipse Adoptium"),
        PathBuf::from(r"C:\Program Files\Microsoft"),
        PathBuf::from(r"C:\Program Files\Zulu"),
        PathBuf::from(r"C:\Program Files\Java"),
    ];

    for root in search_roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let candidate_dir = entry.path();
            if !candidate_dir.is_dir() {
                continue;
            }
            if matches_java_major(&candidate_dir, java_major)
                && let Some(exe) = find_exe_inside_runtime(&candidate_dir)
            {
                return Some(exe);
            }
        }
    }

    None
}

/// Menemukan `bin\javaw.exe` (diutamakan) atau `bin\java.exe` baik langsung di `dir`
/// maupun 1 level subdirektori (format umum hasil ekstrak arsip Temurin).
pub fn find_exe_inside_runtime(dir: &Path) -> Option<PathBuf> {
    for exe_name in ["javaw.exe", "java.exe"] {
        let direct = dir.join("bin").join(exe_name);
        if direct.is_file() {
            return Some(direct);
        }
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let sub = entry.path();
        if sub.is_dir() {
            for exe_name in ["javaw.exe", "java.exe"] {
                let nested = sub.join("bin").join(exe_name);
                if nested.is_file() {
                    return Some(nested);
                }
            }
        }
    }
    None
}

/// Membaca file `release` (`JAVA_VERSION="21.0.10"`) atau fallback nama folder.
fn matches_java_major(dir: &Path, expected_major: u32) -> bool {
    let release_file = dir.join("release");
    if let Ok(text) = std::fs::read_to_string(&release_file)
        && let Some(major) = parse_java_major_from_release(&text)
    {
        return major == expected_major;
    }

    let name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let needle_jdk = format!("jdk-{expected_major}");
    let needle_jre = format!("jre-{expected_major}");
    name.starts_with(&needle_jdk) || name.starts_with(&needle_jre)
}

pub fn parse_java_major_from_release(content: &str) -> Option<u32> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("JAVA_VERSION=") {
            let unquoted = rest.trim().trim_matches('"');
            let first = unquoted.split('.').next()?;
            return first.parse::<u32>().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_java_major_from_release_file() {
        assert_eq!(
            parse_java_major_from_release("IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.10\"\n"),
            Some(21)
        );
        assert_eq!(
            parse_java_major_from_release("JAVA_VERSION=\"25.0.3\"\n"),
            Some(25)
        );
        assert_eq!(parse_java_major_from_release("OS_ARCH=\"amd64\""), None);
    }
}
