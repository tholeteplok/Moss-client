use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Element, Length, font};

use crate::components::account_pill::official_account_pill;
use crate::components::banner::{error_banner, warning_banner};
use crate::components::buttons::{danger_pill_button, play_button, secondary_pill_button};
use crate::components::nav_rail::floating_nav_rail;
use crate::components::surface::dynamic_splash_canvas;
use crate::components::version_card::version_card;
use crate::state::{AppState, Message, NavTab};
use crate::theme;

/// Layar utama 5 zona sesuai referensi desain visual Moss Client:
/// 1. Floating Nav Rail (kiri tengah)
/// 2. Hero Brand `MOSS CLIENT` + tombol pill `PLAY` & `SETTINGS`
/// 3. Dynamic Splash Canvas + left-to-right obsidian vignette
/// 4. Official Account Pill (kanan atas)
/// 5. Version Selector Stack (kanan tengah)
pub fn view_home(state: &AppState) -> Element<'_, Message> {
    let active_ver = state.settings.selected_version.as_str();
    let hero_splash = state.splash_cache.get(active_ver);

    let nav_rail = floating_nav_rail(state.active_tab, Message::SelectTab);

    let extra_bold = font::Font {
        weight: font::Weight::ExtraBold,
        ..Default::default()
    };

    let hero_title = column![
        text("MOSS")
            .size(theme::FONT_HERO)
            .font(extra_bold)
            .line_height(0.92)
            .color(theme::TEXT_PRIMARY),
        text("CLIENT")
            .size(theme::FONT_HERO)
            .font(extra_bold)
            .line_height(0.92)
            .color(theme::TEXT_PRIMARY),
    ]
    .spacing(0);

    let sync_label = state.sync_button_label();
    let cta_row = row![
        play_button(
            state.is_busy,
            Some(sync_label),
            state.sync_progress,
            Some(Message::PlayPressed),
        ),
        secondary_pill_button("SETTINGS", 148.0, Message::SelectTab(NavTab::Settings)),
    ]
    .spacing(theme::SPACE_SM)
    .align_y(Alignment::Center);

    let hero_block = column![hero_title, cta_row].spacing(theme::SPACE_LG);

    // Zona kanan: tumpukan kartu versi ringkas (mini thumbnail + nomor versi bold)
    let mut version_stack = column![].spacing(theme::SPACE_SM);
    for item in state.highlighted_versions() {
        let ver = item.mc_version.as_str();
        let thumb = state.splash_cache.get(ver);
        let is_active = ver == active_ver;
        version_stack = version_stack.push(version_card(
            ver,
            thumb,
            is_active,
            Message::SelectVersion(item.mc_version.clone()),
        ));
    }

    let middle_row = row![
        nav_rail,
        Space::new().width(Length::Fixed(34.0)),
        hero_block,
        Space::new().width(Length::Fill),
        version_stack,
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // Zona kanan atas: Official Account Pill + popover ringkas bila dibuka
    let account_name = state.active_account.as_ref().map(|a| a.username.as_str());
    let mut top_right = column![official_account_pill(account_name, Message::ToggleAccountMenu)]
        .align_x(Alignment::End)
        .spacing(theme::SPACE_XS);

    if state.account_menu_open {
        top_right = top_right.push(account_popover(state));
    }

    let top_bar = row![Space::new().width(Length::Fill), top_right].width(Length::Fill);

    // Banner non-blocking (driver AMD lawas / error) ditempatkan rapi di bagian bawah
    let mut footer_alerts = column![].spacing(theme::SPACE_XS).width(Length::Fill);
    if let Some(err) = &state.error_message {
        footer_alerts = footer_alerts.push(error_banner(err, Some(Message::DismissError)));
    } else if let Some(warn) = &state.gpu_warning {
        footer_alerts = footer_alerts.push(warning_banner(warn, Some(Message::DismissGpuWarning)));
    }

    let layout = column![
        top_bar,
        Space::new().height(Length::Fill),
        middle_row,
        Space::new().height(Length::Fill),
        footer_alerts,
    ]
    .padding(theme::SPACE_LG)
    .width(Length::Fill)
    .height(Length::Fill);

    dynamic_splash_canvas(active_ver, hero_splash, layout.into())
}

fn account_popover(state: &AppState) -> Element<'_, Message> {
    let mut col = column![].spacing(theme::SPACE_SM).width(Length::Fixed(270.0));

    if let Some(dc) = &state.device_code {
        col = col
            .push(
                text("Masukkan kode di browser:")
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_MUTED),
            )
            .push(
                text(&dc.user_code)
                    .size(theme::FONT_TITLE)
                    .font(font::Font {
                        weight: font::Weight::Bold,
                        ..Default::default()
                    })
                    .color(theme::PRIMARY_MOSS),
            )
            .push(
                text(&dc.verification_uri)
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_PRIMARY),
            );
    } else if let Some(acc) = &state.active_account {
        col = col
            .push(
                text(&acc.username)
                    .size(theme::FONT_SUBTITLE)
                    .font(font::Font {
                        weight: font::Weight::Bold,
                        ..Default::default()
                    })
                    .color(theme::TEXT_PRIMARY),
            )
            .push(
                text("Akun Microsoft resmi terverifikasi")
                    .size(theme::FONT_SMALL)
                    .color(theme::PRIMARY_MOSS),
            )
            .push(danger_pill_button("Logout", Message::Logout));
    } else {
        col = col
            .push(
                text("Login akun Microsoft resmi wajib untuk bermain.")
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_MUTED),
            )
            .push(secondary_pill_button(
                if state.is_logging_in {
                    "WAITING..."
                } else {
                    "LOGIN MSA"
                },
                238.0,
                Message::StartLogin,
            ));
    }

    container(col)
        .padding(theme::SPACE_MD)
        .style(theme::surface_panel_style)
        .into()
}
