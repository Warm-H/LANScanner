use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Fill, Length, Padding, Theme, border};
use ui::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;
use crate::workspace_data;

use super::super::ShellApp;
use super::style::{
    ACCENT, accent, accent_soft, card_style, hairline, is_dark, surface_soft, text_muted,
    text_strong,
};

pub(super) fn view(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;

    let subtitle = match lang {
        AppLanguage::Chinese => format!(
            "共 {} 条记录 · 自动保留最近 {} 次扫描",
            app.history.len(),
            workspace_data::HISTORY_LIMIT
        ),
        AppLanguage::English => format!(
            "{} records · keeps the latest {} scans",
            app.history.len(),
            workspace_data::HISTORY_LIMIT
        ),
    };

    let mut title_row = row![
        column![
            text(localized(lang, "扫描历史", "Scan History"))
                .size(20)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
            text(subtitle)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
        ]
        .spacing(2),
        Space::new().width(Fill),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    if app.viewing_history.is_some() {
        title_row = title_row.push(ghost_accent_button(
            Glyph::ArrowLeft,
            localized(lang, "返回实时结果", "Back to live results"),
            Message::ExitHistoryView,
        ));
    }

    let body: Element<'_, Message> = if app.history.is_empty() {
        empty_state(lang)
    } else {
        let mut rows = column![].width(Fill);
        for (index, entry) in app.history.iter().enumerate() {
            if index > 0 {
                rows = rows.push(container(Space::new().width(Fill).height(1.0)).style(
                    move |theme: &Theme| container::Style::default().background(hairline(theme)),
                ));
            }
            rows = rows.push(history_row(app, entry));
        }
        container(
            scrollable(rows)
                .width(Fill)
                .height(Fill)
                .style(theme::styles::custom_scrollbar),
        )
        .width(Fill)
        .height(Fill)
        .style(card_style)
        .clip(true)
        .into()
    };

    column![title_row, Space::new().height(Length::Fixed(14.0)), body]
        .width(Fill)
        .height(Fill)
        .into()
}

fn history_row<'a>(
    app: &'a ShellApp,
    entry: &'a workspace_data::ScanHistoryEntry,
) -> Element<'a, Message> {
    let lang = app.app_language;
    let time_text = workspace_data::format_time_full(entry.scanned_at);
    let subnet = entry.subnet.trim();
    let network_line = if subnet.is_empty() {
        entry.network_name.clone()
    } else {
        format!("{} · {}", entry.network_name, subnet)
    };

    let is_current = app.current_history_entry_id.as_deref() == Some(entry.id.as_str());
    let is_viewing = app
        .viewing_history
        .as_ref()
        .is_some_and(|viewing| viewing.id == entry.id);

    let info = column![
        text(time_text)
            .size(13)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
        text(network_line)
            .size(11)
            .font(fonts::body())
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    ]
    .spacing(3)
    .width(Fill);

    let mut chips = row![
        stat_chip(
            match lang {
                AppLanguage::Chinese => format!("{} 台设备", entry.devices.len()),
                AppLanguage::English => format!("{} devices", entry.devices.len()),
            },
            colors::rgb(0x5B, 0x58, 0x72),
            false,
        ),
        stat_chip(
            format!("SSH {}", entry.ssh_open_count()),
            colors::rgb(0x25, 0x63, 0xEB),
            false,
        ),
        stat_chip(
            match lang {
                AppLanguage::Chinese => format!("已验证 {}", entry.verified_count()),
                AppLanguage::English => format!("Verified {}", entry.verified_count()),
            },
            colors::rgb(0x15, 0x80, 0x3D),
            true,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if is_current {
        chips = chips.push(stat_chip(
            localized(lang, "当前", "Current").to_owned(),
            ACCENT,
            true,
        ));
    }
    if is_viewing {
        chips = chips.push(stat_chip(
            localized(lang, "查看中", "Viewing").to_owned(),
            ACCENT,
            true,
        ));
    }

    let view_label = localized(lang, "查看", "View");
    let delete_label = localized(lang, "删除", "Delete");

    let actions = row![
        button(
            row![
                icons::centered(Glyph::Search, 14.0, 11.0, ACCENT),
                text(view_label)
                    .size(11)
                    .font(fonts::semibold())
                    .style(move |_| theme::solid_text(ACCENT)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([6, 11])
        .style(move |theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(if hovered {
                    colors::rgba(0x6C, 0x5C, 0xE7, 0.22)
                } else {
                    accent_soft(theme)
                })),
                text_color: accent(theme),
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(9),
                },
                shadow: iced::Shadow::default(),
            }
        })
        .on_press(Message::ViewHistoryEntry(entry.id.clone())),
        button(
            row![
                icons::centered(Glyph::Trash, 14.0, 11.0, colors::rgb(0xE5, 0x48, 0x4D)),
                text(delete_label)
                    .size(11)
                    .font(fonts::body())
                    .style(move |_| theme::solid_text(colors::rgb(0xC0, 0x2D, 0x33))),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .style(move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(if hovered {
                    colors::rgba(0xE5, 0x48, 0x4D, 0.10)
                } else {
                    iced::Color::TRANSPARENT
                })),
                text_color: colors::rgb(0xC0, 0x2D, 0x33),
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(9),
                },
                shadow: iced::Shadow::default(),
            }
        })
        .on_press(Message::DeleteHistoryEntry(entry.id.clone())),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(
        row![info, chips, actions]
            .spacing(14)
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .width(Fill)
    .padding(Padding {
        top: 14.0,
        right: 18.0,
        bottom: 14.0,
        left: 18.0,
    })
    .into()
}

fn stat_chip<'a>(label: String, tone: iced::Color, tinted: bool) -> Element<'a, Message> {
    container(
        text(label)
            .size(10)
            .font(fonts::body())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([3, 8])
    .style(move |theme: &Theme| {
        container::Style::default()
            .background(if tinted {
                colors::rgba(
                    (tone.r * 255.0) as u8,
                    (tone.g * 255.0) as u8,
                    (tone.b * 255.0) as u8,
                    if is_dark(theme) { 0.16 } else { 0.08 },
                )
            } else {
                surface_soft(theme)
            })
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn ghost_accent_button<'a>(
    glyph: Glyph,
    label: &'static str,
    message: Message,
) -> Element<'a, Message> {
    button(
        row![
            icons::centered(glyph, 14.0, 11.0, ACCENT),
            text(label)
                .size(11)
                .font(fonts::semibold())
                .style(move |_| theme::solid_text(ACCENT)),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([8, 13])
    .style(move |theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(if hovered {
                colors::rgba(0x6C, 0x5C, 0xE7, 0.22)
            } else {
                accent_soft(theme)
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
    .on_press(message)
    .into()
}

fn empty_state(lang: AppLanguage) -> Element<'static, Message> {
    let title = localized(lang, "还没有扫描记录", "No scan history yet");
    let description = localized(
        lang,
        "完成一次扫描后，结果会自动保存在这里，方便对比网络变化。",
        "Run a scan and the results will be saved here automatically for later comparison.",
    );
    container(
        column![
            container(icons::centered(Glyph::History, 56.0, 24.0, ACCENT))
                .width(56.0)
                .height(56.0)
                .style(|theme: &Theme| {
                    container::Style::default()
                        .background(accent_soft(theme))
                        .border(iced::Border {
                            color: iced::Color::TRANSPARENT,
                            width: 0.0,
                            radius: border::radius(18),
                        })
                }),
            Space::new().height(Length::Fixed(14.0)),
            text(title)
                .size(15)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
            text(description)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .center_x(Fill)
    .center_y(Fill)
    .style(card_style)
    .into()
}

fn localized(lang: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match lang {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}
