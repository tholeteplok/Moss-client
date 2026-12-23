use iced::widget::{Space, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length, font};

use crate::components::nav_rail::floating_nav_rail;
use crate::components::surface::dynamic_splash_canvas;
use crate::components::version_card::version_card;
use crate::state::{AppState, Message};
use crate::theme;

pub fn view_versions(state: &AppState) -> Element<'_, Message> {
    let active_ver = state.settings.selected_version.as_str();
    let splash = state.splash_cache.get(active_ver);
    let nav_rail = floating_nav_rail(state.active_tab, Message::SelectTab);

    let mut list = column![].spacing(theme::SPACE_SM).width(Length::Fill);
    for item in &state.versions {
        let is_active = item.mc_version == active_ver;
        let card = version_card(
            &item.mc_version,
            state.splash_cache.get(&item.mc_version),
            is_active,
            Message::SelectVersion(item.mc_version.clone()),
        );
        let meta = column![
            text(format!("Minecraft {} — Fabric", item.mc_version))
                .size(theme::FONT_SUBTITLE)
                .font(font::Font {
                    weight: font::Weight::Bold,
                    ..Default::default()
                })
                .color(theme::TEXT_PRIMARY),
            text(format!(
                "Java {} otomatis{}",
                item.java_major_hint,
                if item.release_time.is_empty() {
                    String::new()
                } else {
                    format!(" • rilis {}", &item.release_time[..10.min(item.release_time.len())])
                }
            ))
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(2);

        list = list.push(
            container(
                row![card, meta]
                    .spacing(theme::SPACE_LG)
                    .align_y(Alignment::Center),
            )
            .padding(theme::SPACE_SM)
            .width(Length::Fill)
            .style(theme::surface_card_style),
        );
    }

    let panel = container(
        column![
            text("Versions (1.21.11 – 26.3)")
                .size(theme::FONT_TITLE)
                .font(font::Font {
                    weight: font::Weight::Bold,
                    ..Default::default()
                })
                .color(theme::TEXT_PRIMARY),
            text("Setiap versi memiliki folder mods/, config/, dan saves/ terisolasi.")
                .size(theme::FONT_BODY)
                .color(theme::TEXT_MUTED),
            scrollable(list).height(Length::Fill),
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
