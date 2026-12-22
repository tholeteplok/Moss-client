use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use tracing::info;

use crate::{PlatformError, Result};

/// Spesifikasi proses Minecraft yang siap dijalankan tanpa konkatenasi shell.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub java_executable: PathBuf,
    pub working_dir: PathBuf,
    pub args: Vec<String>,
}

/// Men-spawn proses `javaw.exe` dengan argumen terpisah (aman untuk path berspasi).
pub fn spawn_minecraft(spec: &LaunchSpec) -> Result<Child> {
    info!(
        java = %spec.java_executable.display(),
        cwd = %spec.working_dir.display(),
        args = ?redact_args_for_log(&spec.args),
        "meluncurkan proses Minecraft"
    );

    Command::new(&spec.java_executable)
        .current_dir(&spec.working_dir)
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|source| PlatformError::Io {
            path: spec.java_executable.display().to_string(),
            source,
        })
}

/// Menyembunyikan nilai argumen sensitif (`--accessToken`, `--xuid`) sebelum masuk log.
pub fn redact_args_for_log(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut redact_next = false;

    for arg in args {
        if redact_next {
            out.push("***REDACTED***".to_string());
            redact_next = false;
            continue;
        }
        if matches!(arg.as_str(), "--accessToken" | "--xuid") {
            redact_next = true;
        }
        out.push(arg.clone());
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_sensitive_launch_arguments() {
        let args = vec![
            "--username".to_string(),
            "Alex".to_string(),
            "--accessToken".to_string(),
            "eyJhbGciOiJIUzI1NiJ9.secret".to_string(),
            "--xuid".to_string(),
            "2533274790395904".to_string(),
            "--version".to_string(),
            "26.3".to_string(),
        ];

        let redacted = redact_args_for_log(&args);
        assert_eq!(redacted[1], "Alex");
        assert_eq!(redacted[3], "***REDACTED***");
        assert_eq!(redacted[5], "***REDACTED***");
        assert_eq!(redacted[7], "26.3");
    }
}
