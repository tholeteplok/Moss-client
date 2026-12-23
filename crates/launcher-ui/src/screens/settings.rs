use iced::widget::{Space, column, container, row, scrollable, text, text_input, toggler};
use iced::{Alignment, Element, Length, font};

use crate::components::buttons::secondary_pill_button;
use crate::components::nav_rail::floating_nav_rail;
use crate::components::surface::dynamic_splash_canvas;
use crate::state::{AppState, Message};
use crate::theme;

pub fn view_settings(state: &AppState) -> Element<'_, Message> {
    let active_ver = state.settings.selected_version.as_str();
    let splash = state.splash_cache.get(active_ver);
    let nav_rail = floating_nav_rail(state.active_tab, Message::SelectTab);

    let fields = column![
        labeled_input(
            "Microsoft Entra ID Client ID",
            "Kosongkan untuk membaca env MOSS_MSA_CLIENT_ID",
            &state.settings.msa_client_id,
            Message::ClientIdChanged,
        ),
        labeled_input(
            "Manifest Source (folder lokal atau URL dasar)",
            "Contoh: C:\\DATA\\Moss Client\\manifests atau https://cdn...",
            &state.settings.manifest_source,
            Message::ManifestSourceChanged,
        ),
        labeled_input(
            "Manifest Ed25519 Public Key (Base64 atau Hex)",
            "Wajib untuk memverifikasi integritas manifest",
            &state.settings.manifest_public_key,
            Message::PublicKeyChanged,
        ),
        labeled_input(
            "Override Max RAM (MB, kosong = auto 4096 MB pada 12 GB)",
            "Contoh: 4096 (tetap di-clamp maksimal 65% RAM bebas)",
            &state.settings.max_ram_override_mb,
            Message::RamOverrideChanged,
        ),
    ]
    .spacing(theme::SPACE_SM);

    let toggles = column![
        toggler(state.settings.allow_system_java)
            .label("Izinkan fallback ke JDK sistem (Eclipse Adoptium 21/25)")
            .on_toggle(Message::ToggleSystemJava),
        toggler(state.settings.apply_preset)
            .label("Terapkan preset awal vega6-default (write-once, aman)")
            .on_toggle(Message::ToggleApplyPreset),
        toggler(state.settings.close_on_launch)
            .label("Close-on-Launch (lepas seluruh RAM UI saat game aktif)")
            .on_toggle(Message::ToggleCloseOnLaunch),
        toggler(state.settings.enable_watchdog)
            .label("Aktifkan launcher-watchdog (~2–4 MB RAM) untuk ringkasan crash")
            .on_toggle(Message::ToggleWatchdog),
        toggler(state.settings.disable_sodium_check)
            .label("Opsional: -Dsodium.checks.issue2561=false")
            .on_toggle(Message::ToggleDisableSodiumCheck),
        toggler(state.settings.compact_object_headers)
            .label("Eksperimental Java 25+: -XX:+UseCompactObjectHeaders")
            .on_toggle(Message::ToggleCompactObjectHeaders),
    ]
    .spacing(theme::SPACE_XS);

    let mut log_col = column![].spacing(2);
    if state.logs.is_empty() {
        log_col = log_col.push(
            text("Belum ada log sesi.")
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_MUTED),
        );
    } else {
        for line in state.logs.iter().rev().take(12) {
            log_col = log_col.push(
                text(line)
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_MUTED),
            );
        }
    }

    let log_box = container(
        column![
            text("Log Ringkas")
                .size(theme::FONT_BODY)
                .font(font::Font {
                    weight: font::Weight::Bold,
                    ..Default::default()
                })
                .color(theme::TEXT_PRIMARY),
            log_col,
        ]
        .spacing(theme::SPACE_XS),
    )
    .padding(theme::SPACE_SM)
    .width(Length::Fill)
    .style(theme::surface_card_style);

    let panel = container(
        column![
            row![
                text("Settings")
                    .size(theme::FONT_TITLE)
                    .font(font::Font {
                        weight: font::Weight::Bold,
                        ..Default::default()
                    })
                    .color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                secondary_pill_button("SAVE", 110.0, Message::SaveSettings),
            ]
            .align_y(Alignment::Center),
            text(&state.status_line)
                .size(theme::FONT_SMALL)
                .color(theme::PRIMARY_MOSS),
            scrollable(
                column![fields, toggles, log_box]
                    .spacing(theme::SPACE_MD)
                    .width(Length::Fill),
            )
            .height(Length::Fill),
        ]
        .spacing(theme::SPACE_SM),
    )
    .padding(theme::SPACE_LG)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::surface_panel_style);

    let body = row![
        nav_rail,
        Space::new().width(Length::Fixed(theme::SPACE_LG)),
        panel,
    ]
    .align_y(Alignment::Center)
    .padding(theme::SPACE_LG)
    .width(Length::Fill)
    .height(Length::Fill);

    dynamic_splash_canvas(&state.settings.selected_version, splash, body.into())
}

fn labeled_input<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_MUTED),
        text_input(placeholder, value)
            .on_input(on_input)
            .padding([8, 12])
            .style(theme::text_input_style),
    ]
    .spacing(4)
    .into()
}
