use iced::widget::{button, image, row, text};
use iced::{Alignment, Element, Length, font};

use crate::components::surface::splash_thumbnail;
use crate::theme;

/// Kartu pemilih versi ringkas di sisi kanan (mini thumbnail kiri + nomor versi bold kanan).
pub fn version_card<'a, M: Clone + 'a>(
    mc_version: &'a str,
    splash: Option<image::Handle>,
    active: bool,
    on_press: M,
) -> Element<'a, M> {
    let thumb = splash_thumbnail(mc_version, splash, 76.0, 44.0);
    let label = text(mc_version)
        .size(theme::FONT_VERSION)
        .font(font::Font {
            weight: font::Weight::Bold,
            ..Default::default()
        })
        .color(theme::TEXT_PRIMARY);

    let content = row![thumb, label]
        .spacing(theme::SPACE_MD)
        .align_y(Alignment::Center);

    button(content)
        .width(Length::Fixed(226.0))
        .padding([9, 12])
        .style(theme::version_card_button_style(active))
        .on_press(on_press)
        .into()
}
