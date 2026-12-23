use iced::widget::{button, container, progress_bar, stack, text};
use iced::{Alignment, Element, Length, font};

use crate::theme;

/// Tombol utama pill `PLAY`. Ketika sync berlangsung, label berubah inline
/// menjadi `SYNCING XX%` dengan bar progres tipis di dalam tombol (tanpa popup).
pub fn play_button<'a, M: Clone + 'a>(
    is_busy: bool,
    status_label: Option<String>,
    progress: Option<f32>,
    on_press: Option<M>,
) -> Element<'a, M> {
    let label = if is_busy {
        status_label.unwrap_or_else(|| "SYNCING...".to_string())
    } else {
        "PLAY".to_string()
    };

    let bold_font = iced::Font {
        weight: font::Weight::Bold,
        ..iced::Font::DEFAULT
    };

    let label_widget = container(
        text(label)
            .size(theme::FONT_BUTTON)
            .font(bold_font)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center(Length::Fill);

    let body: Element<'a, M> = if let Some(p) = progress.filter(|_| is_busy) {
        let clamped = p.clamp(0.0, 1.0);
        let bar = container(
            progress_bar(0.0..=1.0, clamped)
                .girth(Length::Fixed(4.0))
                .style(|_t| progress_bar::Style {
                    background: theme::SECONDARY_BORDER.into(),
                    bar: theme::PRIMARY_MOSS.into(),
                    border: iced::Border {
                        radius: theme::RADIUS_PILL.into(),
                        ..Default::default()
                    },
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .padding([0, 16]);

        stack![label_widget, bar].into()
    } else {
        label_widget.into()
    };

    let mut btn = button(body)
        .width(Length::Fixed(138.0))
        .height(Length::Fixed(44.0))
        .padding(0)
        .style(theme::primary_button_style);

    if let Some(msg) = on_press
        && !is_busy
    {
        btn = btn.on_press(msg);
    }

    btn.into()
}

/// Tombol sekunder pill `SETTINGS` / aksi sekunder dengan border moss gelap.
pub fn secondary_pill_button<'a, M: Clone + 'a>(
    label: &'a str,
    width: f32,
    on_press: M,
) -> Element<'a, M> {
    let bold_font = iced::Font {
        weight: font::Weight::Bold,
        ..iced::Font::DEFAULT
    };
    button(
        container(text(label).size(theme::FONT_BUTTON).font(bold_font))
            .width(Length::Fill)
            .height(Length::Fill)
            .center(Length::Fill),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(44.0))
    .padding(0)
    .style(theme::secondary_button_style)
    .on_press(on_press)
    .into()
}

pub fn danger_pill_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(theme::FONT_SMALL))
        .padding([8, 16])
        .style(theme::danger_button_style)
        .on_press(on_press)
        .into()
}
