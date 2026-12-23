//! Single source of truth untuk seluruh token visual Moss Client Launcher.
//! Seluruh warna, radius, spacing, dan ukuran tipografi diambil dari modul ini
//! agar tampilan konsisten antar screen tanpa nilai hardcoded.

use iced::widget::{button, container, text_input};
use iced::{Border, Color, Shadow, Theme};

// --- Palet Resmi (Spesifikasi & Aturan Desain UI — Moss Client) ---
pub const CANVAS_BLACK: Color = Color::from_rgb8(0x0A, 0x0C, 0x0B);
pub const SURFACE_PILL: Color = Color::from_rgba8(0x18, 0x1B, 0x19, 0.85);
pub const SURFACE_CARD_SOLID: Color = Color::from_rgb8(0x14, 0x17, 0x15);
pub const SURFACE_CARD_HOVER: Color = Color::from_rgba8(0x21, 0x26, 0x23, 0.92);
pub const PRIMARY_MOSS: Color = Color::from_rgb8(0x2E, 0xD5, 0x4C);
pub const PRIMARY_MOSS_HOVER: Color = Color::from_rgb8(0x45, 0xE2, 0x62);
pub const PRIMARY_MOSS_DIM: Color = Color::from_rgba8(0x2E, 0xD5, 0x4C, 0.22);
pub const SECONDARY_BORDER: Color = Color::from_rgb8(0x2E, 0x59, 0x36);
pub const SUBTLE_BORDER: Color = Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.10);
pub const TEXT_PRIMARY: Color = Color::WHITE;
pub const TEXT_MUTED: Color = Color::from_rgb8(0xA3, 0xB0, 0xA7);
pub const TEXT_ON_PRIMARY: Color = Color::from_rgb8(0x08, 0x14, 0x0B);
pub const WARNING_BG: Color = Color::from_rgba8(0x3B, 0x2A, 0x0B, 0.90);
pub const WARNING_BORDER: Color = Color::from_rgb8(0xD9, 0x9B, 0x26);
pub const WARNING_TEXT: Color = Color::from_rgb8(0xFD, 0xE6, 0x8A);
pub const ERROR_BG: Color = Color::from_rgba8(0x3A, 0x11, 0x11, 0.92);
pub const ERROR_BORDER: Color = Color::from_rgb8(0xEF, 0x44, 0x44);
pub const ERROR_TEXT: Color = Color::from_rgb8(0xFE, 0xCA, 0xCA);

// --- Radius & Ukuran Komponen ---
pub const RADIUS_PILL: f32 = 999.0;
pub const RADIUS_CARD: f32 = 14.0;
pub const RADIUS_THUMB: f32 = 8.0;
pub const RADIUS_RAIL: f32 = 18.0;
pub const RADIUS_BANNER: f32 = 10.0;

pub const SPACE_XS: f32 = 6.0;
pub const SPACE_SM: f32 = 10.0;
pub const SPACE_MD: f32 = 16.0;
pub const SPACE_LG: f32 = 24.0;

pub const WINDOW_WIDTH: f32 = 1120.0;
pub const WINDOW_HEIGHT: f32 = 650.0;
pub const WINDOW_MIN_WIDTH: f32 = 940.0;
pub const WINDOW_MIN_HEIGHT: f32 = 560.0;

// --- Skala Tipografi ---
pub const FONT_HERO: f32 = 62.0;
pub const FONT_TITLE: f32 = 26.0;
pub const FONT_SUBTITLE: f32 = 15.0;
pub const FONT_VERSION: f32 = 18.0;
pub const FONT_BUTTON: f32 = 14.0;
pub const FONT_BODY: f32 = 13.0;
pub const FONT_SMALL: f32 = 11.5;

pub const BORDER_THIN: f32 = 1.0;
pub const BORDER_ACTIVE: f32 = 2.0;

/// Membangun theme global Iced berbasis palet dark obsidian + moss green.
pub fn moss_theme() -> Theme {
    Theme::custom(
        "MossClient".to_string(),
        iced::theme::Palette {
            background: CANVAS_BLACK,
            text: TEXT_PRIMARY,
            primary: PRIMARY_MOSS,
            success: PRIMARY_MOSS,
            warning: WARNING_BORDER,
            danger: ERROR_BORDER,
        },
    )
}

pub fn surface_rail_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE_PILL.into()),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: SUBTLE_BORDER,
            width: BORDER_THIN,
            radius: RADIUS_RAIL.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn surface_panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE_PILL.into()),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: SUBTLE_BORDER,
            width: BORDER_THIN,
            radius: RADIUS_CARD.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn surface_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE_CARD_SOLID.into()),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: SUBTLE_BORDER,
            width: BORDER_THIN,
            radius: RADIUS_CARD.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn primary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => PRIMARY_MOSS_HOVER,
        button::Status::Disabled => PRIMARY_MOSS_DIM,
        _ => PRIMARY_MOSS,
    };
    let txt = match status {
        button::Status::Disabled => TEXT_PRIMARY,
        _ => TEXT_ON_PRIMARY,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: txt,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: RADIUS_PILL.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered => (SURFACE_CARD_HOVER, PRIMARY_MOSS),
        _ => (SURFACE_PILL, SECONDARY_BORDER),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: BORDER_THIN,
            radius: RADIUS_PILL.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn nav_item_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(SURFACE_CARD_HOVER.into()),
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: TEXT_PRIMARY,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn version_card_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = match status {
            button::Status::Hovered => SURFACE_CARD_HOVER,
            _ => SURFACE_PILL,
        };
        let (border_color, border_width) = if active {
            (PRIMARY_MOSS, BORDER_ACTIVE)
        } else if matches!(status, button::Status::Hovered) {
            (SECONDARY_BORDER, BORDER_THIN)
        } else {
            (SUBTLE_BORDER, BORDER_THIN)
        };
        button::Style {
            background: Some(bg.into()),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border_color,
                width: border_width,
                radius: RADIUS_CARD.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn account_pill_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered => (SURFACE_CARD_HOVER, SECONDARY_BORDER),
        _ => (SURFACE_PILL, SUBTLE_BORDER),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: BORDER_THIN,
            radius: RADIUS_PILL.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn danger_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba8(0x55, 0x18, 0x18, 0.95),
        _ => ERROR_BG,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: ERROR_TEXT,
        border: Border {
            color: ERROR_BORDER,
            width: BORDER_THIN,
            radius: RADIUS_PILL.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn warning_banner_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(WARNING_BG.into()),
        text_color: Some(WARNING_TEXT),
        border: Border {
            color: WARNING_BORDER,
            width: BORDER_THIN,
            radius: RADIUS_BANNER.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn error_banner_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(ERROR_BG.into()),
        text_color: Some(ERROR_TEXT),
        border: Border {
            color: ERROR_BORDER,
            width: BORDER_THIN,
            radius: RADIUS_BANNER.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => PRIMARY_MOSS,
        text_input::Status::Hovered => SECONDARY_BORDER,
        _ => SUBTLE_BORDER,
    };
    text_input::Style {
        background: SURFACE_CARD_SOLID.into(),
        border: Border {
            color: border_color,
            width: BORDER_THIN,
            radius: RADIUS_BANNER.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: PRIMARY_MOSS_DIM,
    }
}

pub fn dot_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(color.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: RADIUS_PILL.into(),
        },
        ..Default::default()
    }
}

/// Warna aksen atmosferik deterministik untuk fallback splash per versi Minecraft.
pub fn fallback_splash_palette(mc_version: &str) -> (Color, Color, Color) {
    match mc_version {
        "1.21.11" => (
            Color::from_rgb8(0x16, 0x35, 0x22), // Lush moss jungle
            Color::from_rgb8(0x2F, 0x6D, 0x39),
            Color::from_rgb8(0x74, 0xC6, 0x68),
        ),
        "26.3" => (
            Color::from_rgb8(0x1A, 0x28, 0x38), // Vibrant dusk sky
            Color::from_rgb8(0x3D, 0x5B, 0x4E),
            Color::from_rgb8(0xB8, 0x86, 0x52),
        ),
        "26.2" => (
            Color::from_rgb8(0x1B, 0x2D, 0x29),
            Color::from_rgb8(0x2D, 0x63, 0x52),
            Color::from_rgb8(0x6D, 0xB8, 0x9C),
        ),
        _ => (
            Color::from_rgb8(0x1D, 0x2A, 0x34), // Alpine daylight
            Color::from_rgb8(0x37, 0x58, 0x66),
            Color::from_rgb8(0x88, 0xB8, 0xA8),
        ),
    }
}
