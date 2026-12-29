//! Shared visual language for the app pages: soft lavender canvas, white
//! surfaces and an indigo-violet accent (light + dark variants).

use iced::widget::container;
use iced::{Theme, border};
use ui::theme::colors;

pub(super) const ACCENT: iced::Color = colors::rgb(0x6C, 0x5C, 0xE7);
pub(super) const ACCENT_DEEP: iced::Color = colors::rgb(0x5A, 0x49, 0xD6);
pub(super) const ACCENT_LIGHT: iced::Color = colors::rgb(0x9B, 0x6B, 0xF2);

pub(super) const SUCCESS: iced::Color = colors::rgb(0x16, 0xA3, 0x4A);
pub(super) const DANGER: iced::Color = colors::rgb(0xE5, 0x48, 0x4D);
pub(super) const WARNING: iced::Color = colors::rgb(0xD9, 0x77, 0x06);

pub(super) fn is_dark(theme: &Theme) -> bool {
    colors::palette(theme).card == colors::DARK.card
}

pub(super) fn canvas() -> iced::Color {
    colors::rgb(0xF5, 0xF4, 0xFA)
}

pub(super) fn canvas_dark() -> iced::Color {
    colors::rgb(0x0F, 0x0E, 0x17)
}

pub(super) fn surface(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgb(0x18, 0x17, 0x25)
    } else {
        colors::rgb(0xFF, 0xFF, 0xFF)
    }
}

pub(super) fn surface_soft(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgb(0x20, 0x1E, 0x31)
    } else {
        colors::rgb(0xF3, 0xF1, 0xFA)
    }
}

pub(super) fn hairline(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgb(0x2C, 0x29, 0x42)
    } else {
        colors::rgb(0xE6, 0xE3, 0xF0)
    }
}

pub(super) fn text_strong(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgb(0xEF, 0xED, 0xF9)
    } else {
        colors::rgb(0x17, 0x15, 0x2A)
    }
}

pub(super) fn text_muted(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgb(0x9B, 0x97, 0xB8)
    } else {
        colors::rgb(0x6F, 0x6B, 0x87)
    }
}

pub(super) fn accent(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgb(0xA2, 0x96, 0xFF)
    } else {
        ACCENT_DEEP
    }
}

pub(super) fn accent_soft(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgba(0x8B, 0x7C, 0xF6, 0.18)
    } else {
        colors::rgb(0xED, 0xEA, 0xFE)
    }
}

pub(super) fn card_style(theme: &Theme) -> container::Style {
    let dark = is_dark(theme);
    container::Style::default()
        .background(surface(theme))
        .border(iced::Border {
            color: hairline(theme),
            width: 1.0,
            radius: border::radius(18),
        })
        .shadow(iced::Shadow {
            color: if dark {
                colors::rgba(0, 0, 0, 0.35)
            } else {
                colors::rgba(0x2B, 0x1F, 0x6B, 0.05)
            },
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 18.0,
        })
}

pub(super) fn field_box_style(theme: &Theme) -> container::Style {
    container::Style::default()
        .background(surface_soft(theme))
        .border(iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 1.0,
            radius: border::radius(12),
        })
}

pub(super) fn muted_icon() -> iced::Color {
    colors::rgb(0x8E, 0x89, 0xAA)
}

