mod crash_parser;
mod dialog;

use std::path::PathBuf;
use std::time::SystemTime;

use launcher_platform::win_wait::wait_for_process_exit;

struct Args {
    pid: u32,
    version_dir: PathBuf,
    mc_version: String,
    no_dialog: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut pid = None;
    let mut version_dir = None;
    let mut mc_version = None;
    let mut no_dialog = false;

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--pid" => {
                let raw = iter.next().ok_or("argumen --pid membutuhkan nilai")?;
                pid = Some(raw.parse::<u32>().map_err(|_| format!("PID tidak valid: {raw}"))?);
            }
            "--version-dir" => {
                let raw = iter
                    .next()
                    .ok_or("argumen --version-dir membutuhkan nilai")?;
                version_dir = Some(PathBuf::from(raw));
            }
            "--mc-version" => {
                mc_version = Some(
                    iter.next()
                        .ok_or("argumen --mc-version membutuhkan nilai")?,
                );
            }
            "--no-dialog" => no_dialog = true,
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
    }

    Ok(Args {
        pid: pid.ok_or("wajib menyertakan --pid")?,
        version_dir: version_dir.ok_or("wajib menyertakan --version-dir")?,
        mc_version: mc_version.unwrap_or_else(|| "unknown".to_string()),
        no_dialog,
    })
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("launcher-watchdog: {e}");
            std::process::exit(2);
        }
    };

    let started_at = SystemTime::now();
    let exit_code = match wait_for_process_exit(args.pid) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("launcher-watchdog: gagal memantau PID {}: {e}", args.pid);
            std::process::exit(1);
        }
    };

    if exit_code == 0 {
        return;
    }

    let summary = if let Some(report_path) =
        crash_parser::find_newest_crash_report(&args.version_dir, started_at)
    {
        let content = std::fs::read_to_string(&report_path).unwrap_or_default();
        let mut s = crash_parser::summarize_crash_report(&args.mc_version, exit_code, &content);
        s.push_str(&format!("\n\nFile: {}", report_path.display()));
        s
    } else {
        crash_parser::summarize_crash_report(&args.mc_version, exit_code, "")
    };

    let out_path = args.version_dir.join("last-crash-summary.txt");
    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&out_path, &summary);

    if args.no_dialog {
        eprintln!("{summary}");
    } else {
        dialog::show_crash_dialog("Moss Client — Crash Detected", &summary);
    }
}
