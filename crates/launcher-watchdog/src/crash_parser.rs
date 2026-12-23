use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Mencari crash-report terbaru di `<version_dir>/crash-reports/` yang dibuat setelah `started_at`.
pub fn find_newest_crash_report(version_dir: &Path, started_at: SystemTime) -> Option<PathBuf> {
    let crash_dir = version_dir.join("crash-reports");
    let entries = std::fs::read_dir(&crash_dir).ok()?;

    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("txt") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        // Beri toleransi 2 detik untuk resolusi timestamp filesystem
        if modified + std::time::Duration::from_secs(2) < started_at {
            continue;
        }
        if newest.as_ref().is_none_or(|(t, _)| modified > *t) {
            newest = Some((modified, path));
        }
    }

    newest.map(|(_, p)| p)
}

/// Meringkas isi crash-report Minecraft menjadi teks singkat yang mudah dibaca.
pub fn summarize_crash_report(mc_version: &str, exit_code: u32, content: &str) -> String {
    let mut description = None;
    let mut exception_line = None;
    let mut top_frames: Vec<String> = Vec::new();
    let mut saw_header = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("Description:") && description.is_none() {
            description = Some(line.to_string());
        } else if line.contains("---- Minecraft Crash Report ----") {
            saw_header = true;
        } else if exception_line.is_none()
            && (line.contains("Exception") || line.contains("Error:"))
            && !line.starts_with("at ")
            && !line.starts_with("Description:")
        {
            exception_line = Some(line.to_string());
        } else if exception_line.is_some() && line.starts_with("at ") && top_frames.len() < 4 {
            top_frames.push(format!("  {line}"));
        }
    }

    let mut out = Vec::new();
    out.push(format!(
        "Moss Client — Game berhenti tidak normal (MC {mc_version}, exit code {exit_code})"
    ));
    if saw_header {
        out.push("Sumber: Minecraft Crash Report terbaru".to_string());
    }
    if let Some(desc) = description {
        out.push(desc);
    }
    if let Some(exc) = exception_line {
        out.push(format!("Penyebab: {exc}"));
    }
    if !top_frames.is_empty() {
        out.push("Stack teratas:".to_string());
        out.extend(top_frames);
    }
    if out.len() == 1 {
        out.push("Tidak ada crash-report baru ditemukan. Periksa logs/latest.log.".to_string());
    }

    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarizes_minecraft_crash_report_concisely() {
        let sample = "\
---- Minecraft Crash Report ----
Time: 2026-12-23 15:40:00
Description: Initializing game

java.lang.RuntimeException: Mixin apply failed for sodium.mixins.json
\tat net.fabricmc.loader.impl.FabricLoaderImpl.launch(FabricLoaderImpl.java:10)
\tat net.minecraft.client.main.Main.main(Main.java:20)
\tat java.base/java.lang.Thread.run(Thread.java:99)
";
        let summary = summarize_crash_report("26.3", 1, sample);
        assert!(summary.contains("MC 26.3"));
        assert!(summary.contains("exit code 1"));
        assert!(summary.contains("Description: Initializing game"));
        assert!(summary.contains("Mixin apply failed"));
        assert!(summary.contains("FabricLoaderImpl.launch"));
    }

    #[test]
    fn detects_only_new_crash_reports() {
        let tmp = tempfile::tempdir().unwrap();
        let crash_dir = tmp.path().join("crash-reports");
        std::fs::create_dir_all(&crash_dir).unwrap();
        let file = crash_dir.join("crash-2026-12-23-client.txt");
        std::fs::write(&file, "---- Minecraft Crash Report ----\nDescription: Test\n").unwrap();

        let before = SystemTime::now() - std::time::Duration::from_secs(5);
        assert_eq!(find_newest_crash_report(tmp.path(), before), Some(file));

        let future = SystemTime::now() + std::time::Duration::from_secs(30);
        assert!(find_newest_crash_report(tmp.path(), future).is_none());
    }
}
