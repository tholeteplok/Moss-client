use iced::widget::{button, container, row, text};
use iced::{Alignment, Element, Length};

use crate::theme;

/// Banner peringatan lembut non-blocking (mis. driver AMD 2020 lawas).
pub fn warning_banner<'a, M: Clone + 'a>(
    message: &'a str,
    on_dismiss: Option<M>,
) -> Element<'a, M> {
    let mut content = row![
        text(message)
            .size(theme::FONT_SMALL)
            .color(theme::WARNING_TEXT)
            .width(Length::Fill),
    ]
    .spacing(theme::SPACE_SM)
    .align_y(Alignment::Center);

    if let Some(msg) = on_dismiss {
        content = content.push(
            button(text("Tutup").size(theme::FONT_SMALL).color(theme::WARNING_TEXT))
                .padding([3, 10])
                .style(theme::nav_item_button_style)
                .on_press(msg),
        );
    }

    container(content)
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::warning_banner_style)
        .into()
}

/// Banner error tegas (mis. HTTP 403 app not approved / akun tanpa lisensi / signature gagal).
pub fn error_banner<'a, M: Clone + 'a>(
    message: &'a str,
    on_dismiss: Option<M>,
) -> Element<'a, M> {
    let mut content = row![
        text(message)
            .size(theme::FONT_SMALL)
            .color(theme::ERROR_TEXT)
            .width(Length::Fill),
    ]
    .spacing(theme::SPACE_SM)
    .align_y(Alignment::Center);

    if let Some(msg) = on_dismiss {
        content = content.push(
            button(text("Tutup").size(theme::FONT_SMALL).color(theme::ERROR_TEXT))
                .padding([3, 10])
                .style(theme::nav_item_button_style)
                .on_press(msg),
        );
    }

    container(content)
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::error_banner_style)
        .into()
}
