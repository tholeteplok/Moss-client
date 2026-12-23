use iced::widget::canvas::{self, Cache, Frame, Geometry, Path};
use iced::widget::{canvas as canvas_widget, container, image, stack};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::theme::{self, CANVAS_BLACK};

/// Latar belakang dinamis dengan gambar splash (bila ada) atau fallback gradient obsidian,
/// dilapisi *left-to-right vignette* gelap tanpa shader Gaussian blur agar beban Vega 6 ≈ 0.
pub fn dynamic_splash_canvas<'a, M: 'a>(
    mc_version: &'a str,
    splash: Option<image::Handle>,
    content: Element<'a, M>,
) -> Element<'a, M> {
    let base: Element<'a, M> = match splash {
        Some(handle) => image(handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced::ContentFit::Cover)
            .into(),
        None => canvas_widget(FallbackBackdrop {
            mc_version: mc_version.to_string(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
    };

    let vignette: Element<'a, M> = canvas_widget(VignetteOverlay)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

    container(stack![base, vignette, content])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(CANVAS_BLACK.into()),
            ..Default::default()
        })
        .into()
}

/// Thumbnail mini splash art untuk kartu pemilih versi di sisi kanan.
pub fn splash_thumbnail<'a, M: 'a>(
    mc_version: &str,
    splash: Option<image::Handle>,
    width: f32,
    height: f32,
) -> Element<'a, M> {
    let inner: Element<'a, M> = match splash {
        Some(handle) => image(handle)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .content_fit(iced::ContentFit::Cover)
            .into(),
        None => canvas_widget(FallbackBackdrop {
            mc_version: mc_version.to_string(),
        })
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .into(),
    };

    container(inner)
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .clip(true)
        .style(|_t: &Theme| container::Style {
            border: iced::Border {
                color: theme::SUBTLE_BORDER,
                width: theme::BORDER_THIN,
                radius: theme::RADIUS_THUMB.into(),
            },
            ..Default::default()
        })
        .into()
}

struct FallbackBackdrop {
    mc_version: String,
}

impl<M> canvas::Program<M> for FallbackBackdrop {
    type State = Cache;

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let (deep, mid, accent) = theme::fallback_splash_palette(&self.mc_version);

        // Band gradient horizontal & atmosfer blok minimalis (sangat ringan di tiny-skia)
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), deep);

        let steps = 16usize;
        let strip_h = bounds.height / steps as f32;
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            let mix = if t < 0.55 {
                lerp_color(accent, mid, t / 0.55)
            } else {
                lerp_color(mid, deep, (t - 0.55) / 0.45)
            };
            frame.fill_rectangle(
                Point::new(0.0, i as f32 * strip_h),
                Size::new(bounds.width, strip_h + 1.0),
                Color { a: 0.72, ..mix },
            );
        }

        // Siluet geometris blok-blok bergaya lanskap voxel di sisi kanan
        let w = bounds.width;
        let h = bounds.height;
        let blocks = [
            (0.56, 0.62, 0.14, 0.38, 0.25),
            (0.68, 0.50, 0.18, 0.50, 0.32),
            (0.82, 0.58, 0.20, 0.42, 0.28),
            (0.46, 0.74, 0.16, 0.26, 0.20),
            (0.60, 0.42, 0.08, 0.16, 0.14),
            (0.75, 0.36, 0.09, 0.18, 0.18),
        ];
        for (bx, by, bw, bh, alpha) in blocks {
            let rect = Path::rectangle(
                Point::new(w * bx, h * by),
                Size::new(w * bw, h * bh),
            );
            frame.fill(&rect, Color { a: alpha, ..CANVAS_BLACK });
        }

        vec![frame.into_geometry()]
    }
}

struct VignetteOverlay;

impl<M> canvas::Program<M> for VignetteOverlay {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let strips = 24usize;
        let strip_w = bounds.width / strips as f32;

        // Vignette kiri-ke-kanan: sisi kiri pekat agar judul MOSS CLIENT selalu tajam
        for i in 0..strips {
            let x_ratio = i as f32 / (strips - 1) as f32;
            let alpha = if x_ratio < 0.24 {
                0.96
            } else if x_ratio < 0.68 {
                let p = (x_ratio - 0.24) / 0.44;
                0.96 * (1.0 - p) + 0.12 * p
            } else {
                0.12
            };
            frame.fill_rectangle(
                Point::new(i as f32 * strip_w, 0.0),
                Size::new(strip_w + 1.0, bounds.height),
                Color {
                    a: alpha,
                    ..CANVAS_BLACK
                },
            );
        }

        // Vignette tipis atas-bawah agar Account Pill & tepi jendela tetap kontras
        frame.fill_rectangle(
            Point::ORIGIN,
            Size::new(bounds.width, bounds.height * 0.14),
            Color {
                a: 0.28,
                ..CANVAS_BLACK
            },
        );
        frame.fill_rectangle(
            Point::new(0.0, bounds.height * 0.86),
            Size::new(bounds.width, bounds.height * 0.14),
            Color {
                a: 0.35,
                ..CANVAS_BLACK
            },
        );

        vec![frame.into_geometry()]
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}
