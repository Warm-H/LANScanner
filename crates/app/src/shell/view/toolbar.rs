use iced::widget::{Space, button, container, row, text, text_input};
use iced::{Alignment, Element, Fill, Length, Theme, border};
use ssh_core::scanner::SshPortProbeStatus;
use ui::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;
use crate::workspace_data;

use super::super::{ScanResultFilter, ShellApp};

const TOOLBAR_HEIGHT: f32 = 32.0;

/// Foreground tone for the history banner, readable on both light and dark surfaces.
fn banner_foreground(theme: &Theme) -> iced::Color {
    if colors::palette(theme).card == colors::DARK.card {
        colors::rgb(0xBF, 0xDB, 0xFE)
    } else {
        colors::rgb(0x1D, 0x4E, 0x89)
    }
}

pub(super) fn result_title<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let mut title_row = row![
        text(localized(app.app_language, "扫描结果", "Scan Results"))
            .font(fonts::semibold())
            .size(14)
            .style(|theme: &Theme| theme::text_primary(theme)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if app.has_scanned && !app.online_devices.is_empty() {
        let total = app.online_devices.len();
        let shown = app.devices.len();
        let label = if shown == total {
            match app.app_language {
                AppLanguage::Chinese => format!("{total} 台"),
                AppLanguage::English => format!("{total} devices"),
            }
        } else {
            match app.app_language {
                AppLanguage::Chinese => format!("{shown}/{total} 台"),
                AppLanguage::English => format!("{shown}/{total} devices"),
            }
        };
        title_row = title_row.push(count_badge(label, app.app_language));
    }

    title_row.into()
}

fn count_badge<'a, Message: 'a>(label: String, _language: AppLanguage) -> Element<'a, Message> {
    container(
        text(label)
            .font(fonts::body())
            .size(11)
            .style(|theme: &Theme| theme::text_muted(theme)),
    )
    .padding([2, 8])
    .style(|theme: &Theme| {
        let palette = colors::palette(theme);
        container::Style::default()
            .background(palette.input)
            .border(iced::Border {
                color: palette.border,
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

pub(super) fn result_toolbar<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let search = search_box(app);
    let history = tool_button(
        app,
        Glyph::History,
        localized(app.app_language, "历史", "History"),
        (!app.history.is_empty()).then_some(app.history.len()),
        Message::OpenHistoryModal,
        app.is_scanning || app.is_verifying || app.is_connecting,
    );
    let export = tool_button(
        app,
        Glyph::Download,
        localized(app.app_language, "导出", "Export"),
        None,
        Message::ExportResults,
        false,
    );

    row![search, history, export]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}

fn search_box<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let placeholder = localized(
        app.app_language,
        "搜索设备…",
        "Search devices",
    );
    let input = text_input(placeholder, &app.search_query)
        .on_input(Message::SetSearchQuery)
        .padding([4, 0])
        .size(12)
        .font(fonts::body())
        .style(search_input_style)
        .width(Fill);

    let clear: Option<Element<'a, Message>> = (!app.search_query.is_empty()).then(|| {
        button(icons::centered(
            Glyph::Close,
            16.0,
            10.0,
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
        icons::centered(Glyph::Search, 16.0, 13.0, colors::rgb(0x9C, 0xA3, 0xAF)),
        input,
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .width(Fill);
    if let Some(clear) = clear {
        content = content.push(clear);
    }

    container(content)
        .width(Length::Fixed(144.0))
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .padding([0, 9])
        .align_y(iced::alignment::Vertical::Center)
        .style(|theme: &Theme| {
            let palette = colors::palette(theme);
            container::Style::default()
                .background(palette.input)
                .border(iced::Border {
                    color: palette.border,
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

fn tool_button<'a>(
    app: &ShellApp,
    glyph: Glyph,
    label: &'static str,
    badge: Option<usize>,
    message: Message,
    disabled: bool,
) -> Element<'a, Message> {
    let is_dark = matches!(app.theme_mode, ui::theme::ThemeMode::Dark);
    let icon_tone = if disabled {
        colors::rgb(0x9C, 0xA3, 0xAF)
    } else if is_dark {
        colors::palette(&app.theme()).text
    } else {
        colors::rgb(0x4B, 0x55, 0x63)
    };

    let mut content = row![
        icons::centered(glyph, 16.0, 13.0, icon_tone),
        text(label)
            .font(fonts::body())
            .size(12)
            .style(move |theme: &Theme| {
                if disabled {
                    theme::solid_text(colors::rgb(0x9C, 0xA3, 0xAF))
                } else {
                    theme::text_primary(theme)
                }
            }),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    if let Some(count) = badge {
        content = content.push(
            container(
                text(count.to_string())
                    .font(fonts::semibold())
                    .size(10)
                    .style(|_| theme::solid_text(colors::BRAND_BLUE)),
            )
            .padding([1, 5])
            .style(|_| {
                container::Style::default()
                    .background(colors::rgba(0x3B, 0x82, 0xF6, 0.12))
                    .border(iced::Border {
                        color: colors::rgba(0x3B, 0x82, 0xF6, 0.26),
                        width: 1.0,
                        radius: border::radius(999),
                    })
            }),
        );
    }

    button(content)
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .padding([0, 10])
        .style(move |theme: &Theme, status| tool_button_style(theme, status, disabled))
        .on_press_maybe((!disabled).then_some(message))
        .into()
}

fn tool_button_style(theme: &Theme, status: button::Status, disabled: bool) -> button::Style {
    let palette = colors::palette(theme);
    let is_dark = palette.card == colors::DARK.card;
    let (background, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed if !disabled => (
            if is_dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
            } else {
                colors::rgba(0xE5, 0xE7, 0xEB, 0.75)
            },
            palette.border,
        ),
        _ => (palette.input, palette.border),
    };

    button::Style {
        snap: false,
        background: Some(iced::Background::Color(background)),
        text_color: palette.text,
        border: iced::Border {
            color: border_color,
            width: 1.0,
            radius: border::radius(10),
        },
        shadow: iced::Shadow::default(),
    }
}

/// Right side of the status row: last-scan meta or a compact comparison summary.
pub(super) fn result_meta<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    if let Some(comparison) = &app.comparison {
        let new_count = comparison.new_ips.len();
        let gone_count = comparison.gone_devices.len();
        let changed_count = comparison.changed_ips.len();
        let summary = if !comparison.has_differences() {
            localized(app.app_language, "与上次扫描一致", "Same as last scan").to_owned()
        } else {
            match app.app_language {
                AppLanguage::Chinese => {
                    let mut parts = Vec::new();
                    if new_count > 0 {
                        parts.push(format!("新增 {new_count}"));
                    }
                    if gone_count > 0 {
                        parts.push(format!("消失 {gone_count}"));
                    }
                    if changed_count > 0 {
                        parts.push(format!("变化 {changed_count}"));
                    }
                    format!("较上次：{}", parts.join(" · "))
                }
                AppLanguage::English => {
                    let mut parts = Vec::new();
                    if new_count > 0 {
                        parts.push(format!("+{new_count} new"));
                    }
                    if gone_count > 0 {
                        parts.push(format!("{gone_count} gone"));
                    }
                    if changed_count > 0 {
                        parts.push(format!("{changed_count} changed"));
                    }
                    format!("vs last: {}", parts.join(" · "))
                }
            }
        };
        let tone = if comparison.has_differences() {
            colors::BRAND_BLUE
        } else {
            colors::rgb(0x16, 0xA3, 0x4A)
        };
        return container(
            text(summary)
                .font(fonts::body())
                .size(11)
                .style(move |_| theme::solid_text(tone)),
        )
        .padding([5, 9])
        .style(move |theme: &Theme| {
            let is_dark = colors::palette(theme).card == colors::DARK.card;
            let (r, g, b) = if comparison.has_differences() {
                (0x3Bu8, 0x82u8, 0xF6u8)
            } else {
                (0x16u8, 0xA3u8, 0x4Au8)
            };
            container::Style::default()
                .background(colors::rgba(r, g, b, if is_dark { 0.14 } else { 0.08 }))
                .border(iced::Border {
                    color: colors::rgba(r, g, b, 0.24),
                    width: 1.0,
                    radius: border::radius(999),
                })
        })
        .into();
    }

    let meta = scan_meta_text(app);
    match meta {
        Some(meta) => text(meta)
            .size(11)
            .style(|theme: &Theme| theme::text_muted(theme))
            .into(),
        None => Space::new().width(0).height(0).into(),
    }
}

fn scan_meta_text(app: &ShellApp) -> Option<String> {
    let finished_at = app.scan_finished_at?;
    let time = workspace_data::format_time_short(finished_at);
    let duration = app
        .scan_duration_ms
        .map(workspace_data::format_duration)
        .unwrap_or_else(|| String::from("--"));
    let source = app
        .scan_network_name
        .as_deref()
        .or_else(|| app.selected_network().map(|network| network.name.as_str()));
    Some(match app.app_language {
        AppLanguage::Chinese => match source {
            Some(name) => format!("上次扫描 {time} · {name} · 用时 {duration}"),
            None => format!("上次扫描 {time} · 用时 {duration}"),
        },
        AppLanguage::English => match source {
            Some(name) => format!("Last scan {time} · {name} · {duration}"),
            None => format!("Last scan {time} · {duration}"),
        },
    })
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
        .padding([7, 10])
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
                    radius: border::radius(10),
                })
        })
        .into(),
    )
}

pub(super) fn ssh_ready_count(app: &ShellApp) -> usize {
    app.online_devices
        .iter()
        .filter(|layered| layered.ssh_port_status == SshPortProbeStatus::Open)
        .count()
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
pub(super) fn _filter_reference(_filter: ScanResultFilter) {}
