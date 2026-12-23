use iced::widget::{button, container, row, stack, text};
use iced::{Alignment, Element, Length, font};

use crate::theme;

/// Pil akun Microsoft resmi di sudut kanan atas (avatar + titik hijau + username).
pub fn official_account_pill<'a, M: Clone + 'a>(
    username: Option<&'a str>,
    on_click: M,
) -> Element<'a, M> {
    let verified = username.is_some();
    let label = username.unwrap_or("Sign in MSA");
    let dot_color = if verified {
        theme::PRIMARY_MOSS
    } else {
        theme::WARNING_BORDER
    };

    let avatar_char = label.chars().next().unwrap_or('M').to_ascii_uppercase();
    let avatar_box = container(
        text(avatar_char.to_string())
            .size(13)
            .font(font::Font {
                weight: font::Weight::Bold,
                ..Default::default()
            })
            .color(theme::TEXT_ON_PRIMARY),
    )
    .width(Length::Fixed(26.0))
    .height(Length::Fixed(26.0))
    .center(Length::Fill)
    .style(theme::dot_style(if verified {
        theme::PRIMARY_MOSS
    } else {
        theme::TEXT_MUTED
    }));

    let status_dot = container(text("").size(1))
        .width(Length::Fixed(9.0))
        .height(Length::Fixed(9.0))
        .style(theme::dot_style(dot_color));

    let badge = stack![
        avatar_box,
        container(status_dot)
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .align_x(Alignment::End)
            .align_y(Alignment::End)
    ];

    let content = row![
        badge,
        text(label)
            .size(theme::FONT_BODY)
            .font(font::Font {
                weight: font::Weight::Semibold,
                ..Default::default()
            })
            .color(theme::TEXT_PRIMARY),
    ]
    .spacing(theme::SPACE_SM)
    .align_y(Alignment::Center);

    button(content)
        .padding([7, 14])
        .style(theme::account_pill_button_style)
        .on_press(on_click)
        .into()
}
