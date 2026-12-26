use iced::widget::{button, container, row, text, text_input, tooltip};
use iced::{Alignment, Element, Fill, Length, Theme, border};
use ui::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;
use crate::workspace_data;

use super::super::ShellApp;

const TOOLBAR_HEIGHT: f32 = 34.0;
const SEARCH_WIDTH: f32 = 150.0;

/// Foreground tone for the history banner, readable on both light and dark surfaces.
fn banner_foreground(theme: &Theme) -> iced::Color {
    if colors::palette(theme).card == colors::DARK.card {
        colors::rgb(0xBF, 0xDB, 0xFE)
    } else {
        colors::rgb(0x1D, 0x4E, 0x89)
    }
}

pub(super) fn search_box<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let placeholder = localized(app.app_language, "搜索设备…", "Search devices");
    let input = text_input(placeholder, &app.search_query)
        .on_input(Message::SetSearchQuery)
        .padding([4, 0])
        .size(11)
        .font(fonts::body())
        .style(search_input_style)
        .width(Fill);

    let clear: Option<Element<'a, Message>> = (!app.search_query.is_empty()).then(|| {
        button(icons::centered(
            Glyph::Close,
            14.0,
            9.0,
            colors::rgb(0x9C, 0xA3, 0xAF),
        ))
        .padding(2)
        .style(|_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(if hovered {
                    colors::rgba(0x9C, 0xA3, 0xAF, 0.18)
                } else {
                    iced::Color::TRANSPARENT
                })),
                text_color: colors::rgb(0x9C, 0xA3, 0xAF),
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(999),
                },
                shadow: iced::Shadow::default(),
            }
        })
        .on_press(Message::ClearSearch)
        .into()
    });

    let mut content = row![
        icons::centered(Glyph::Search, 14.0, 12.0, colors::rgb(0x9C, 0xA3, 0xAF)),
        input,
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .width(Fill);
    if let Some(clear) = clear {
        content = content.push(clear);
    }

    container(content)
        .width(Length::Fixed(SEARCH_WIDTH))
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .padding([0, 9])
        .align_y(iced::alignment::Vertical::Center)
        .style(|theme: &Theme| {
            let dark = is_dark(theme);
            container::Style::default()
                .background(if dark {
                    colors::rgb(0x0D, 0x13, 0x20)
                } else {
                    colors::rgb(0xFF, 0xFF, 0xFF)
                })
                .border(iced::Border {
                    color: if dark {
                        colors::rgba(0xFF, 0xFF, 0xFF, 0.10)
                    } else {
                        colors::rgb(0xDF, 0xE4, 0xEB)
                    },
                    width: 1.0,
                    radius: border::radius(10),
                })
        })
        .into()
}

fn search_input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let palette = colors::palette(theme);
    text_input::Style {
        background: iced::Background::Color(iced::Color::TRANSPARENT),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(0),
        },
        icon: palette.muted_text,
        placeholder: colors::rgb(0x9C, 0xA3, 0xAF),
        value: palette.text,
        selection: colors::rgba(0x3B, 0x82, 0xF6, 0.16),
    }
}

pub(super) fn export_button<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let label = localized(app.app_language, "导出结果", "Export Results");
    let tone = if is_dark(&app.theme()) {
        colors::palette(&app.theme()).text
    } else {
        colors::rgb(0x4B, 0x55, 0x63)
    };
    let button: Element<'a, Message> = button(icons::centered(Glyph::Download, 16.0, 14.0, tone))
        .width(Length::Fixed(TOOLBAR_HEIGHT))
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .padding(0)
        .style(toolbar_icon_button_style)
        .on_press(Message::ExportResults)
        .into();

    tooltip(
        button,
        container(
            text(label)
                .size(11)
                .font(fonts::body())
                .style(|_| theme::solid_text(colors::rgb(0xF9, 0xFA, 0xFB))),
        )
        .padding([5, 9])
        .style(|_| {
            container::Style::default()
                .background(colors::rgb(0x1F, 0x29, 0x37))
                .border(iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(7),
                })
        }),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

fn toolbar_icon_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let dark = is_dark(theme);
    let palette = colors::palette(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = if hovered {
        if dark {
            colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
        } else {
            colors::rgba(0x3B, 0x82, 0xF6, 0.07)
        }
    } else if dark {
        palette.input
    } else {
        colors::rgb(0xFF, 0xFF, 0xFF)
    };
    button::Style {
        snap: false,
        background: Some(iced::Background::Color(background)),
        text_color: palette.text,
        border: iced::Border {
            color: if dark {
                palette.border
            } else if hovered {
                colors::rgba(0x3B, 0x82, 0xF6, 0.32)
            } else {
                colors::rgb(0xE8, 0xE8, 0xE8)
            },
            width: 1.0,
            radius: border::radius(10),
        },
        shadow: iced::Shadow::default(),
    }
}

/// Banner shown while the result panel displays a historical snapshot.
pub(super) fn history_banner<'a>(app: &'a ShellApp) -> Option<Element<'a, Message>> {
    let entry = app.viewing_history.as_ref()?;
    let time = workspace_data::format_time_full(entry.scanned_at);
    let subnet = entry.subnet.trim();
    let parts = if subnet.is_empty() {
        format!("{} · {}", entry.network_name, time)
    } else {
        format!("{} · {} · {}", entry.network_name, subnet, time)
    };
    let title = match app.app_language {
        AppLanguage::Chinese => format!(
            "正在查看历史快照 · {} · {} 台设备",
            parts,
            entry.devices.len()
        ),
        AppLanguage::English => format!(
            "Viewing historical snapshot · {} · {} devices",
            parts,
            entry.devices.len()
        ),
    };
    let button_label = localized(
        app.app_language,
        "返回实时结果",
        "Back To Live Results",
    );

    Some(
        container(
            row![
                icons::themed_centered(Glyph::History, 16.0, 13.0, banner_foreground),
                text(title)
                    .size(12)
                    .width(Fill)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    .style(|theme: &Theme| theme::solid_text(banner_foreground(theme))),
                button(
                    row![
                        icons::themed_centered(Glyph::ArrowLeft, 14.0, 11.0, banner_foreground),
                        text(button_label)
                            .font(fonts::semibold())
                            .size(11)
                            .style(|theme: &Theme| theme::solid_text(banner_foreground(theme))),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([5, 10])
                .style(|theme: &Theme, status| {
                    let is_dark = colors::palette(theme).card == colors::DARK.card;
                    let hovered = matches!(
                        status,
                        button::Status::Hovered | button::Status::Pressed
                    );
                    let background = if hovered {
                        colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.32 } else { 0.20 })
                    } else {
                        colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.22 } else { 0.12 })
                    };
                    button::Style {
                        snap: false,
                        background: Some(iced::Background::Color(background)),
                        text_color: banner_foreground(theme),
                        border: iced::Border {
                            color: colors::rgba(0x3B, 0x82, 0xF6, 0.30),
                            width: 1.0,
                            radius: border::radius(999),
                        },
                        shadow: iced::Shadow::default(),
                    }
                })
                .on_press(Message::ExitHistoryView),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([8, 12])
        .style(|theme: &Theme| {
            let is_dark = colors::palette(theme).card == colors::DARK.card;
            container::Style::default()
                .background(if is_dark {
                    colors::rgba(0x3B, 0x82, 0xF6, 0.16)
                } else {
                    colors::rgb(0xEF, 0xF6, 0xFF)
                })
                .border(iced::Border {
                    color: colors::rgba(0x3B, 0x82, 0xF6, 0.30),
                    width: 1.0,
                    radius: border::radius(12),
                })
        })
        .into(),
    )
}

pub(super) fn localized(
    language: AppLanguage,
    chinese: &'static str,
    english: &'static str,
) -> &'static str {
    match language {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}

fn is_dark(theme: &Theme) -> bool {
    colors::palette(theme).card == colors::DARK.card
}
