use iced::widget::{Space, column, container, row, scrollable, text, toggler};
use iced::{Alignment, Element, Length, font};

use crate::components::nav_rail::floating_nav_rail;
use crate::components::surface::dynamic_splash_canvas;
use crate::state::{AppState, Message};
use crate::theme;

const CORE_MODS: &[(&str, &str)] = &[
    ("sodium", "Engine rendering chunk OpenGL modern"),
    ("immediatelyfast", "Batching draw call teks, HUD & GUI"),
    ("lithium", "Optimasi fisika, AI mob & tick CPU"),
    ("ferrite-core", "Penghematan alokasi memori objek"),
    ("modernfix-mvus", "Percepatan startup & efisiensi RAM (fork Fabric aktif)"),
    ("entityculling", "Potong render entitas di belakang dinding"),
    ("moreculling", "Potong sisi blok & item tak terlihat"),
    ("dynamic-fps", "Turunkan FPS saat minimize (hemat TDP 15W)"),
    ("sodium-extra", "Kontrol partikel, animasi & kabut"),
    ("fabric-api", "Required dependency (auto-resolved)"),
    ("cloth-config", "Required dependency untuk MoreCulling (auto-resolved)"),
];

pub fn view_mods(state: &AppState) -> Element<'_, Message> {
    let active_ver = state.settings.selected_version.as_str();
    let splash = state.splash_cache.get(active_ver);
    let nav_rail = floating_nav_rail(state.active_tab, Message::SelectTab);

    let mut core_list = column![].spacing(theme::SPACE_XS);
    for (id, role) in CORE_MODS {
        core_list = core_list.push(
            container(
                row![
                    text(*id)
                        .size(theme::FONT_BODY)
                        .font(font::Font {
                            weight: font::Weight::Bold,
                            ..Default::default()
                        })
                        .color(theme::PRIMARY_MOSS)
                        .width(Length::Fixed(160.0)),
                    text(*role).size(theme::FONT_SMALL).color(theme::TEXT_MUTED),
                ]
                .spacing(theme::SPACE_MD)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::surface_card_style),
        );
    }

    let opt_in_section = column![
        text("Mod Opt-in (Nonaktif Default di Vega 6)")
            .size(theme::FONT_SUBTITLE)
            .font(font::Font {
                weight: font::Weight::Bold,
                ..Default::default()
            })
            .color(theme::TEXT_PRIMARY),
        toggler(state.settings.opt_in_iris)
            .label("Iris Shaders (shaderpack berat untuk iGPU Vega 6)")
            .on_toggle(Message::ToggleOptInIris),
        toggler(state.settings.opt_in_c2me)
            .label("C2ME (eksperimental alpha di 1.21.11–26.3, bisa berebut thread di 4C/8T)")
            .on_toggle(Message::ToggleOptInC2me),
    ]
    .spacing(theme::SPACE_SM);

    let panel = container(
        column![
            text(format!("Bundled Mods — {active_ver}"))
                .size(theme::FONT_TITLE)
                .font(font::Font {
                    weight: font::Weight::Bold,
                    ..Default::default()
                })
                .color(theme::TEXT_PRIMARY),
            text("Stack inti dioptimalkan untuk Ryzen 3 5300U / Vega 6 dan diverifikasi SHA-512.")
                .size(theme::FONT_BODY)
                .color(theme::TEXT_MUTED),
            scrollable(column![core_list, Space::new().height(Length::Fixed(14.0)), opt_in_section].spacing(theme::SPACE_SM))
                .height(Length::Fill),
        ]
        .spacing(theme::SPACE_MD),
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
