use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Fill, Length, Theme, border};

use crate::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

const LIST_HEIGHT: f32 = 360.0;

pub struct HistoryEntryRow {
    pub id: String,
    pub time_text: String,
    pub network_text: String,
    pub subnet_text: String,
    pub device_count: usize,
    pub ssh_open_count: usize,
    pub verified_count: usize,
    pub is_current: bool,
    pub is_viewing: bool,
}

pub struct HistoryModalProps<'b, Message> {
    pub language: AppLanguage,
    pub entries: &'b [HistoryEntryRow],
    pub on_view: fn(String) -> Message,
    pub on_delete: fn(String) -> Message,
    pub on_close: Message,
    pub on_exit_view: Option<Message>,
}

pub fn view<'a, 'b, Message>(props: HistoryModalProps<'b, Message>) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let HistoryModalProps {
        language,
        entries,
        on_view,
        on_delete,
        on_close,
        on_exit_view,
    } = props;

    let header = container(
        row![
            row![
                icons::centered(
                    Glyph::History,
                    18.0,
                    15.0,
                    colors::rgb(0x4B, 0x55, 0x63)
                ),
                text(localized(language, "扫描历史", "Scan History"))
                    .font(fonts::semibold())
                    .size(15)
                    .style(|theme: &Theme| theme::text_primary(theme)),
                text(format!(
                    "{} {}",
                    entries.len(),
                    localized(language, "条记录", "records")
                ))
                .size(11)
                .style(|theme: &Theme| theme::text_muted(theme)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            Space::new().width(Length::Fill),
            close_button(on_close.clone()),
        ]
        .align_y(Alignment::Center),
    )
    .padding([16, 20]);

    let header_divider = container(Space::new().height(1.0))
        .width(Fill)
        .style(theme::styles::titlebar_divider);

    let body: Element<'a, Message> = if entries.is_empty() {
        container(
            column![
                icons::centered(
                    Glyph::History,
                    44.0,
                    26.0,
                    colors::rgb(0x9C, 0xA3, 0xAF)
                ),
                text(localized(
                    language,
                    "还没有扫描记录",
                    "No Scan History Yet"
                ))
                .font(fonts::semibold())
                .size(14)
                .style(|theme: &Theme| theme::text_primary(theme)),
                text(localized(
                    language,
                    "完成一次扫描后，结果会自动保存在这里，方便查看历史快照与对比网段变化。",
                    "After a scan finishes, results are saved here automatically so you can review snapshots and compare changes.",
                ))
                .size(12)
                .align_x(Alignment::Center)
                .style(|theme: &Theme| theme::text_muted(theme)),
            ]
            .spacing(10)
            .align_x(Alignment::Center),
        )
        .width(Fill)
        .height(Length::Fixed(LIST_HEIGHT))
        .center_x(Fill)
        .center_y(Length::Fixed(LIST_HEIGHT))
        .padding([24, 32])
        .into()
    } else {
        let list = entries.iter().fold(column!().spacing(8), |column, entry| {
            column.push(history_row(entry, language, on_view, on_delete))
        });
        scrollable(list)
            .height(Length::Fixed(LIST_HEIGHT))
            .width(Fill)
            .style(theme::styles::custom_scrollbar)
            .into()
    };

    let footer = container(
        row![
            text(localized(
                language,
                "自动保留最近 30 次扫描，历史记录仅保存在本机。",
                "The latest 30 scans are kept locally on this device.",
            ))
            .size(11)
            .style(|theme: &Theme| theme::text_muted(theme)),
            Space::new().width(Length::Fill),
            on_exit_view
                .clone()
                .map(|message| secondary_button(language, message))
                .unwrap_or_else(|| container(text("")).width(0).into()),
            done_button(language, on_close),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([12, 20])
    .style(footer_style);

    column![
        header,
        header_divider,
        container(body).padding(iced::Padding {
            top: 16.0,
            right: 20.0,
            bottom: 16.0,
            left: 20.0,
        }),
        footer,
    ]
    .width(Fill)
    .into()
}

fn history_row<'a, Message>(
    entry: &HistoryEntryRow,
    language: AppLanguage,
    on_view: fn(String) -> Message,
    on_delete: fn(String) -> Message,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let entry_is_current = entry.is_current;
    let entry_is_viewing = entry.is_viewing;
    let entry_id_view = entry.id.clone();
    let entry_id_delete = entry.id.clone();
    let mut title_row = row![
        text(entry.time_text.clone())
            .font(fonts::semibold())
            .size(13)
            .style(|theme: &Theme| theme::text_primary(theme)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if entry.is_current {
        title_row = title_row.push(small_badge(
            localized(language, "当前结果", "Current"),
            (0x3B, 0x82, 0xF6),
        ));
    }
    if entry.is_viewing {
        title_row = title_row.push(small_badge(
            localized(language, "查看中", "Viewing"),
            (0x16, 0xA3, 0x4A),
        ));
    }

    let subtitle = if entry.subnet_text.trim().is_empty() {
        entry.network_text.clone()
    } else {
        format!("{} · {}", entry.network_text, entry.subnet_text)
    };
    let _ = entry_is_current;

    let info = column![
        title_row,
        text(subtitle)
            .size(11)
            .style(|theme: &Theme| theme::text_muted(theme)),
    ]
    .spacing(3)
    .width(Fill);

    let stats = row![
        stat_chip(
            language,
            entry.device_count,
            localized(language, "设备", "devices"),
            (0x4B, 0x55, 0x63),
        ),
        stat_chip(
            language,
            entry.ssh_open_count,
            localized(language, "SSH", "SSH"),
            (0x16, 0xA3, 0x4A),
        ),
        stat_chip(
            language,
            entry.verified_count,
            localized(language, "已验证", "verified"),
            (0x3B, 0x82, 0xF6),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let view_label = if entry.is_viewing {
        localized(language, "查看中", "Viewing")
    } else {
        localized(language, "查看", "View")
    };

    let view_button = button(
        text(view_label)
            .font(fonts::semibold())
            .size(11)
            .style(move |_| {
                if entry_is_viewing {
                    theme::solid_text(colors::rgb(0x9C, 0xA3, 0xAF))
                } else {
                    theme::solid_text(colors::BRAND_BLUE)
                }
            }),
    )
    .padding([6, 12])
    .style(move |theme: &Theme, status| {
        let is_viewing = entry_is_viewing;
        let is_dark = colors::palette(theme).card == colors::DARK.card;
        let (background, border_color) = if is_viewing {
            (colors::rgba(0x9C, 0xA3, 0xAF, 0.10), colors::rgba(0x9C, 0xA3, 0xAF, 0.24))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => (
                    colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.24 } else { 0.16 }),
                    colors::rgba(0x3B, 0x82, 0xF6, 0.42),
                ),
                _ => (
                    colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.16 } else { 0.10 }),
                    colors::rgba(0x3B, 0x82, 0xF6, 0.28),
                ),
            }
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color: colors::BRAND_BLUE,
            border: iced::Border {
                color: border_color,
                width: 1.0,
                radius: border::radius(8),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press_maybe((!entry_is_viewing).then(|| on_view(entry_id_view.clone())));

    let delete_button = button(icons::centered(
        Glyph::Trash,
        18.0,
        13.0,
        colors::rgb(0x9C, 0xA3, 0xAF),
    ))
    .padding([6, 7])
    .style(|_theme: &Theme, status| {
        let (tone, background, border_color) = match status {
            button::Status::Hovered | button::Status::Pressed => (
                colors::DANGER_RED,
                colors::rgba(0xEF, 0x44, 0x44, 0.10),
                colors::rgba(0xEF, 0x44, 0x44, 0.24),
            ),
            _ => (
                colors::rgb(0x9C, 0xA3, 0xAF),
                iced::Color::TRANSPARENT,
                iced::Color::TRANSPARENT,
            ),
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color: tone,
            border: iced::Border {
                color: border_color,
                width: 1.0,
                radius: border::radius(8),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press(on_delete(entry_id_delete));

    container(
        row![info, stats, view_button, delete_button]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([10, 12])
    .style(move |theme: &Theme| {
        let palette = colors::palette(theme);
        let is_dark = palette.card == colors::DARK.card;
        let border_color = if entry_is_viewing {
            colors::rgba(0x16, 0xA3, 0x4A, 0.40)
        } else if entry_is_current {
            colors::rgba(0x3B, 0x82, 0xF6, 0.36)
        } else if is_dark {
            colors::rgba(0x3F, 0x3F, 0x46, 1.0)
        } else {
            colors::rgba(0xE5, 0xE7, 0xEB, 0.9)
        };
        container::Style::default()
            .background(if is_dark {
                colors::rgb(0x1E, 0x1E, 0x1E)
            } else {
                colors::rgb(0xF8, 0xF9, 0xFA)
            })
            .border(iced::Border {
                color: border_color,
                width: 1.0,
                radius: border::radius(12),
            })
    })
    .into()
}

fn small_badge<'a, Message: 'a>(label: &'static str, (r, g, b): (u8, u8, u8)) -> Element<'a, Message> {
    let tone = colors::rgb(r, g, b);
    container(
        text(label)
            .font(fonts::semibold())
            .size(10)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([2, 6])
    .style(move |_| {
        container::Style::default()
            .background(colors::rgba(r, g, b, 0.12))
            .border(iced::Border {
                color: colors::rgba(r, g, b, 0.30),
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn stat_chip<'a, Message: 'a>(
    language: AppLanguage,
    count: usize,
    label: &'static str,
    (r, g, b): (u8, u8, u8),
) -> Element<'a, Message> {
    let tone = colors::rgb(r, g, b);
    let text_value = match language {
        AppLanguage::Chinese => format!("{label} {count}"),
        AppLanguage::English => format!("{count} {label}"),
    };
    container(
        text(text_value)
            .size(11)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([4, 8])
    .style(move |theme: &Theme| {
        let is_dark = colors::palette(theme).card == colors::DARK.card;
        container::Style::default()
            .background(colors::rgba(r, g, b, if is_dark { 0.14 } else { 0.08 }))
            .border(iced::Border {
                color: colors::rgba(r, g, b, 0.22),
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn localized(language: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match language {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}

fn close_button<'a, Message>(on_press: Message) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(icons::centered(
        Glyph::Close,
        16.0,
        11.0,
        colors::rgb(0x9C, 0xA3, 0xAF),
    ))
    .padding(4)
    .style(theme::styles::close_button)
    .on_press(on_press)
    .into()
}

fn done_button<'a, Message>(language: AppLanguage, on_press: Message) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(
        text(localized(language, "完成", "Done"))
            .font(fonts::semibold())
            .size(13)
            .style(|_| theme::solid_text(colors::LIGHT.card)),
    )
    .padding([10, 18])
    .style(theme::styles::primary_button)
    .on_press(on_press)
    .into()
}

fn secondary_button<'a, Message>(language: AppLanguage, on_press: Message) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(
        row![
            icons::centered(
                Glyph::ArrowLeft,
                14.0,
                12.0,
                colors::rgb(0x4B, 0x55, 0x63)
            ),
            text(localized(language, "返回实时结果", "Back To Live Results"))
                .font(fonts::semibold())
                .size(12)
                .style(|theme: &Theme| {
                    let palette = colors::palette(theme);
                    if palette.card == colors::DARK.card {
                        theme::text_primary(theme)
                    } else {
                        theme::solid_text(colors::rgb(0x37, 0x41, 0x51))
                    }
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([9, 14])
    .style(|theme: &Theme, status| {
        let palette = colors::palette(theme);
        let is_dark = palette.card == colors::DARK.card;
        let (background, border_color) = match status {
            button::Status::Hovered | button::Status::Pressed => (
                colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.14 } else { 0.10 }),
                colors::rgba(0x3B, 0x82, 0xF6, 0.32),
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
    })
    .on_press(on_press)
    .into()
}

fn footer_style(theme: &Theme) -> container::Style {
    let palette = colors::palette(theme);

    container::Style::default()
        .background(if palette.card == colors::DARK.card {
            colors::rgb(0x1E, 0x1E, 0x1E)
        } else {
            colors::rgb(0xF8, 0xF9, 0xFA)
        })
        .border(iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 16.0,
                bottom_left: 16.0,
            },
        })
}
