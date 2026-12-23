use iced::widget::{button, column, container, row, svg, text};
use iced::{Alignment, Element, Length};

use crate::state::NavTab;
use crate::theme;

const ICON_HOME: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 3l9 8h-3v9h-5v-6h-2v6H6v-9H3l9-8z"/></svg>"##;
const ICON_VERSIONS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2L2 7l10 5 10-5-10-5zm0 8L2 15l10 5 10-5-10-5zm0 5l-6.4-3.2L2 13.6 12 18.6l10-5-3.6-1.8L12 15z"/></svg>"##;
const ICON_MODS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M20.5 11H19V7a2 2 0 0 0-2-2h-4V3.5a2.5 2.5 0 0 0-5 0V5H4a2 2 0 0 0-2 2v3.8h1.5a2.5 2.5 0 0 1 0 5H2V20a2 2 0 0 0 2 2h3.8v-1.5a2.5 2.5 0 0 1 5 0V22H17a2 2 0 0 0 2-2v-4h1.5a2.5 2.5 0 0 0 0-5z"/></svg>"##;
const ICON_SETTINGS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M19.14 12.94a7.43 7.43 0 0 0 .05-.94 7.43 7.43 0 0 0-.05-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.6-.22l-2.39.96a7.28 7.28 0 0 0-1.63-.94l-.36-2.54a.5.5 0 0 0-.49-.42h-3.84a.5.5 0 0 0-.49.42l-.36 2.54a7.28 7.28 0 0 0-1.63.94l-2.39-.96a.5.5 0 0 0-.6.22L2.71 8.84a.5.5 0 0 0 .12.64l2.03 1.58a7.43 7.43 0 0 0-.05.94 7.43 7.43 0 0 0 .05.94l-2.03 1.58a.5.5 0 0 0-.12.64l1.92 3.32c.13.22.39.31.6.22l2.39-.96c.5.39 1.05.71 1.63.94l.36 2.54c.05.24.25.42.49.42h3.84c.24 0 .44-.18.49-.42l.36-2.54c.58-.23 1.13-.55 1.63-.94l2.39.96c.22.09.47 0 .6-.22l1.92-3.32a.5.5 0 0 0-.12-.64l-2.03-1.58zM12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7z"/></svg>"##;

/// Floating vertical navigation rail (4 ikon minimalis tanpa teks + garis indikator aktif hijau).
pub fn floating_nav_rail<'a, M: Clone + 'a>(
    active_tab: NavTab,
    on_select: impl Fn(NavTab) -> M + 'a,
) -> Element<'a, M> {
    let items = [
        (NavTab::Home, ICON_HOME),
        (NavTab::Versions, ICON_VERSIONS),
        (NavTab::Mods, ICON_MODS),
        (NavTab::Settings, ICON_SETTINGS),
    ];

    let mut col = column![].spacing(theme::SPACE_SM).align_x(Alignment::Center);

    for (tab, icon_bytes) in items {
        let is_active = tab == active_tab;
        let icon_color = if is_active {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_MUTED
        };

        let icon_widget = svg(svg::Handle::from_memory(icon_bytes))
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .style(move |_t, _s| svg::Style {
                color: Some(icon_color),
            });

        let indicator = container(text("").size(1))
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(22.0))
            .style(theme::dot_style(if is_active {
                theme::PRIMARY_MOSS
            } else {
                iced::Color::TRANSPARENT
            }));

        let btn = button(
            container(icon_widget)
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .center(Length::Fill),
        )
        .padding(0)
        .style(theme::nav_item_button_style)
        .on_press(on_select(tab));

        col = col.push(
            row![indicator, btn]
                .spacing(4)
                .align_y(Alignment::Center),
        );
    }

    container(col)
        .padding([12, 8])
        .style(theme::surface_rail_style)
        .into()
}
