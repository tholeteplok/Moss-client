mod components;
mod config;
mod screens;
mod splash;
mod state;
mod theme;

use iced::{Element, Size, Task, Theme, window};
use launcher_core::auth::AuthService;
use launcher_core::build_http_client;

use state::{
    AppState, Message, NavTab, build_launch_request, run_launch_stream, run_login_stream,
    spawn_watchdog_detached,
};

fn main() -> iced::Result {
    iced::application(AppState::boot, update, view)
        .title(title)
        .theme(app_theme)
        .window(window::Settings {
            size: Size::new(theme::WINDOW_WIDTH, theme::WINDOW_HEIGHT),
            min_size: Some(Size::new(theme::WINDOW_MIN_WIDTH, theme::WINDOW_MIN_HEIGHT)),
            ..Default::default()
        })
        .centered()
        .run()
}

fn title(_state: &AppState) -> String {
    "Moss Client".to_string()
}

fn app_theme(_state: &AppState) -> Theme {
    theme::moss_theme()
}

fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::SelectTab(tab) => {
            state.active_tab = tab;
            state.account_menu_open = false;
        }
        Message::SelectVersion(ver) => {
            state.settings.selected_version = ver.clone();
            let _ = state.settings.save(&state.paths);
            state.status_line = format!("Versi aktif: {ver}");
        }
        Message::ToggleAccountMenu => {
            state.account_menu_open = !state.account_menu_open;
        }
        Message::DismissGpuWarning => {
            state.gpu_warning = None;
        }
        Message::DismissError => {
            state.error_message = None;
        }
        Message::StartLogin => {
            if state.is_logging_in {
                return Task::none();
            }
            let client_id = state.settings.msa_client_id.trim().to_string();
            state.is_logging_in = true;
            state.error_message = None;
            state.device_code = None;
            state.push_log("[auth] Memulai Microsoft Device Code login...".to_string());
            return run_login_stream(state.paths.clone(), client_id);
        }
        Message::LoginDeviceCode(dc) => {
            state.push_log(format!(
                "[auth] Buka {} — kode: {}",
                dc.verification_uri, dc.user_code
            ));
            state.device_code = Some(dc);
        }
        Message::LoginFinished(res) => {
            state.is_logging_in = false;
            state.device_code = None;
            match res {
                Ok(meta) => {
                    state.push_log(format!("[auth] Login berhasil: {}", meta.username));
                    state.status_line = format!("Terverifikasi sebagai {}", meta.username);
                    state.active_account = Some(meta);
                    state.account_menu_open = false;
                }
                Err(err) => {
                    state.push_log(format!("[auth:error] {err}"));
                    state.error_message = Some(err);
                }
            }
        }
        Message::Logout => {
            if let Ok(http) = build_http_client() {
                let auth = AuthService::new(http, state.paths.clone(), String::new());
                let _ = auth.logout(None);
            }
            state.active_account = None;
            state.account_menu_open = false;
            state.status_line = "Akun telah logout".to_string();
            state.push_log("[auth] Sesi & token DPAPI dihapus.".to_string());
        }
        Message::VersionsLoaded(Ok(items)) => {
            for item in &items {
                state.splash_cache.ensure_loaded(&item.mc_version);
            }
            state.versions = items;
            if !state
                .versions
                .iter()
                .any(|v| v.mc_version == state.settings.selected_version)
                && let Some(first) = state.versions.first()
            {
                state.settings.selected_version = first.mc_version.clone();
            }
        }
        Message::VersionsLoaded(Err(err)) => {
            state.push_log(format!("[versions] Gagal refresh manifest Mojang: {err}"));
        }
        Message::PlayPressed => {
            if state.is_busy {
                return Task::none();
            }
            state.error_message = None;
            state.is_busy = true;
            state.sync_progress = Some(0.0);
            state.status_line = format!("Mempersiapkan Minecraft {}...", state.settings.selected_version);
            let _ = state.settings.save(&state.paths);
            let req = build_launch_request(state);
            let client_id = state.settings.msa_client_id.trim().to_string();
            return run_launch_stream(state.paths.clone(), client_id, req);
        }
        Message::SyncStatus(msg) => {
            state.status_line = msg.clone();
            state.push_log(format!("[sync] {msg}"));
        }
        Message::SyncProgress {
            stage,
            completed,
            total,
        } => {
            if total > 0 {
                state.sync_progress = Some(completed as f32 / total as f32);
            }
            state.status_line = format!("SYNCING {stage} {completed}/{total}");
        }
        Message::LaunchFinished(res) => {
            state.is_busy = false;
            state.sync_progress = None;
            match res {
                Ok(info) => {
                    state.push_log(format!(
                        "[launched] MC {} (Java {}, PID {})",
                        info.mc_version, info.java_major, info.pid
                    ));
                    if state.settings.enable_watchdog {
                        spawn_watchdog_detached(&info);
                    }
                    if state.settings.close_on_launch {
                        std::process::exit(0);
                    }
                }
                Err(err) => {
                    state.push_log(format!("[launch:error] {err}"));
                    state.error_message = Some(err);
                    state.status_line = "Gagal meluncurkan game".to_string();
                }
            }
        }
        Message::ClientIdChanged(v) => state.settings.msa_client_id = v,
        Message::ManifestSourceChanged(v) => state.settings.manifest_source = v,
        Message::PublicKeyChanged(v) => state.settings.manifest_public_key = v,
        Message::RamOverrideChanged(v) => state.settings.max_ram_override_mb = v,
        Message::ToggleSystemJava(v) => state.settings.allow_system_java = v,
        Message::ToggleOptInIris(v) => state.settings.opt_in_iris = v,
        Message::ToggleOptInC2me(v) => state.settings.opt_in_c2me = v,
        Message::ToggleWatchdog(v) => state.settings.enable_watchdog = v,
        Message::ToggleCloseOnLaunch(v) => state.settings.close_on_launch = v,
        Message::ToggleApplyPreset(v) => state.settings.apply_preset = v,
        Message::ToggleDisableSodiumCheck(v) => state.settings.disable_sodium_check = v,
        Message::ToggleCompactObjectHeaders(v) => state.settings.compact_object_headers = v,
        Message::SaveSettings => match state.settings.save(&state.paths) {
            Ok(()) => state.status_line = "Pengaturan tersimpan.".to_string(),
            Err(e) => state.error_message = Some(e),
        },
    }
    Task::none()
}

fn view(state: &AppState) -> Element<'_, Message> {
    match state.active_tab {
        NavTab::Home => screens::view_home(state),
        NavTab::Versions => screens::view_versions(state),
        NavTab::Mods => screens::view_mods(state),
        NavTab::Settings => screens::view_settings(state),
    }
}
