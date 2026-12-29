use iced::widget::{button, container, row, text, text_input, tooltip};
use iced::{Alignment, Element, Fill, Length, Theme, border};
use ui::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;
use crate::workspace_data;

use super::super::ShellApp;
use super::style::{
    ACCENT, ACCENT_DEEP, accent, accent_soft, is_dark, muted_icon, surface_soft, text_muted,
};

const TOOLBAR_HEIGHT: f32 = 36.0;
const SEARCH_WIDTH: f32 = 160.0;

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
        button(icons::centered(Glyph::Close, 14.0, 9.0, muted_icon()))
            .padding(2)
            .style(|theme: &Theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    snap: false,
                    background: Some(iced::Background::Color(if hovered {
                        accent_soft(theme)
                    } else {
                        iced::Color::TRANSPARENT
                    })),
                    text_color: muted_icon(),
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
        icons::centered(Glyph::Search, 14.0, 12.0, muted_icon()),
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
        .padding([0, 10])
        .align_y(iced::alignment::Vertical::Center)
        .style(|theme: &Theme| {
            container::Style::default()
                .background(surface_soft(theme))
                .border(iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(12),
                })
        })
        .into()
}

fn search_input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: iced::Background::Color(iced::Color::TRANSPARENT),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(0),
        },
        icon: muted_icon(),
        placeholder: colors::rgba(0x8E, 0x89, 0xAA, 0.85),
        value: if is_dark(theme) {
            colors::rgb(0xEF, 0xED, 0xF9)
        } else {
            colors::rgb(0x1B, 0x18, 0x33)
        },
        selection: colors::rgba(0x6C, 0x5C, 0xE7, 0.20),
    }
}

pub(super) fn export_button<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let label = localized(app.app_language, "导出结果", "Export Results");
    let tone = accent(&app.theme());
    let button: Element<'a, Message> =
        button(icons::centered(Glyph::Download, TOOLBAR_HEIGHT, 14.0, tone))
            .width(Length::Fixed(TOOLBAR_HEIGHT))
            .height(Length::Fixed(TOOLBAR_HEIGHT))
            .padding(0)
            .style(|theme: &Theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    snap: false,
                    background: Some(iced::Background::Color(if hovered {
                        accent_soft(theme)
                    } else {
                        surface_soft(theme)
                    })),
                    text_color: accent(theme),
                    border: iced::Border {
                        color: iced::Color::TRANSPARENT,
                        width: 0.0,
                        radius: border::radius(12),
                    },
                    shadow: iced::Shadow::default(),
                }
            })
            .on_press(Message::ExportResults)
            .into();

    tooltip(
        button,
        container(
            text(label)
                .size(11)
                .font(fonts::body())
                .style(|_| theme::solid_text(colors::rgb(0xF8, 0xFA, 0xFC))),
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
    let button_label = localized(app.app_language, "返回实时结果", "Back to live results");

    Some(
        container(
            row![
                icons::themed_centered(Glyph::History, 16.0, 13.0, accent),
                text(title)
                    .size(12)
                    .width(Fill)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    .style(move |theme: &Theme| theme::solid_text(accent(theme))),
                button(
                    row![
                        icons::themed_centered(Glyph::ArrowLeft, 14.0, 11.0, accent),
                        text(button_label)
                            .font(fonts::semibold())
                            .size(11)
                            .style(move |theme: &Theme| theme::solid_text(accent(theme))),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([6, 11])
                .style(|theme: &Theme, status| {
                    let hovered =
                        matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        snap: false,
                        background: Some(iced::Background::Color(if hovered {
                            colors::rgba(0x6C, 0x5C, 0xE7, 0.20)
                        } else {
                            colors::rgba(0x6C, 0x5C, 0xE7, 0.12)
                        })),
                        text_color: accent(theme),
                        border: iced::Border {
                            color: iced::Color::TRANSPARENT,
                            width: 0.0,
                            radius: border::radius(10),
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
        .padding([9, 14])
        .style(|theme: &Theme| {
            container::Style::default()
                .background(accent_soft(theme))
                .border(iced::Border {
                    color: colors::rgba(0x6C, 0x5C, 0xE7, 0.22),
                    width: 1.0,
                    radius: border::radius(14),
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

#[allow(dead_code)]
fn _keep() {
    let _ = (ACCENT, ACCENT_DEEP, text_muted as fn(&Theme) -> iced::Color);
}
