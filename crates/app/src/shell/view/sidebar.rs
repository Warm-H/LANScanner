use iced::widget::{Space, button, column, container, row, text, tooltip};
use iced::{Alignment, Element, Fill, Length, Theme};
use ui::theme::{
    self, AppLanguage, ThemeMode, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;

use super::super::ShellApp;

pub(super) const SIDEBAR_WIDTH: f32 = 57.0;

const RAIL_WIDTH: f32 = 56.0;
const ITEM_SLOT: f32 = 40.0;
const ITEM_ICON: f32 = 18.0;
const ITEM_RADIUS: f32 = 10.0;
const INDICATOR_WIDTH: f32 = 3.0;
const INDICATOR_HEIGHT: f32 = 18.0;
const ITEMS_SPACING: f32 = 6.0;
const TOP_PADDING: f32 = 10.0;

fn rail_bg(theme_mode: ThemeMode) -> iced::Color {
    if theme_mode == ThemeMode::Dark {
        colors::rgb(0x07, 0x0B, 0x12)
    } else {
        colors::rgb(0x0E, 0x15, 0x25)
    }
}

pub(super) fn view(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    let busy = app.is_verifying || app.is_connecting;
    let history_enabled = !(app.is_scanning || app.is_verifying || app.is_connecting);
    let verify_enabled = app.can_start_verify();
    let credentials_enabled = !busy;

    let nav = column![
        nav_item(
            app.theme_mode,
            lang,
            Glyph::ScanLine,
            localized(lang, "扫描", "Scan"),
            true,
            false,
            None,
        ),
        nav_item(
            app.theme_mode,
            lang,
            Glyph::Zap,
            localized(lang, "验证凭证", "Verify Credentials"),
            false,
            !verify_enabled,
            verify_enabled.then_some(Message::StartVerify),
        ),
        nav_item(
            app.theme_mode,
            lang,
            Glyph::FileText,
            localized(lang, "扫描历史", "Scan History"),
            false,
            !history_enabled,
            history_enabled.then_some(Message::OpenHistoryModal),
        ),
        nav_item(
            app.theme_mode,
            lang,
            Glyph::Settings,
            localized(lang, "凭据管理", "Manage Credentials"),
            false,
            !credentials_enabled,
            credentials_enabled.then_some(Message::OpenCredModal),
        ),
    ]
    .spacing(ITEMS_SPACING)
    .align_x(Alignment::Center)
    .width(Fill);

    let bottom = nav_item(
        app.theme_mode,
        lang,
        Glyph::Help,
        localized(lang, "帮助", "Help"),
        false,
        false,
        Some(Message::OpenHelpModal),
    );

    let rail = container(
        column![
            Space::new().height(Length::Fixed(TOP_PADDING)),
            nav,
            Space::new().height(Fill),
            bottom,
            Space::new().height(Length::Fixed(12.0)),
        ]
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(RAIL_WIDTH))
    .height(Fill)
    .style(move |_| {
        container::Style::default()
            .background(rail_bg(app.theme_mode))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::radius(0),
            })
    });

    let divider = container(Space::new().width(1.0).height(Fill)).style(move |_| {
        container::Style::default().background(if app.theme_mode == ThemeMode::Dark {
            colors::rgba(0xFF, 0xFF, 0xFF, 0.05)
        } else {
            colors::rgba(0xFF, 0xFF, 0xFF, 0.07)
        })
    });

    row![rail, divider]
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Fill)
        .into()
}

fn nav_item<'a>(
    theme_mode: ThemeMode,
    lang: AppLanguage,
    glyph: Glyph,
    label: &'a str,
    active: bool,
    disabled: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    let indicator = container(
        container(Space::new().width(INDICATOR_WIDTH).height(INDICATOR_HEIGHT)).style(|_| {
            container::Style::default()
                .background(colors::rgb(0x34, 0xD3, 0x99))
                .border(iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: iced::border::radius(999),
                })
        }),
    )
    .width(Length::Fixed(INDICATOR_WIDTH + 5.0))
    .center_x(Length::Fixed(INDICATOR_WIDTH + 5.0));

    let icon_tone = if disabled {
        colors::rgba(0x64, 0x74, 0x8B, 0.55)
    } else if active {
        colors::rgb(0x34, 0xD3, 0x99)
    } else {
        colors::rgb(0x7C, 0x8A, 0xA0)
    };

    let content = container(icons::centered(glyph, ITEM_SLOT, ITEM_ICON, icon_tone))
        .width(Length::Fixed(ITEM_SLOT))
        .height(Length::Fixed(ITEM_SLOT))
        .center_x(Length::Fixed(ITEM_SLOT))
        .center_y(Length::Fixed(ITEM_SLOT));

    let mut item = button(content)
        .width(Length::Fixed(ITEM_SLOT))
        .height(Length::Fixed(ITEM_SLOT))
        .padding(0)
        .style(move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let background = if active {
                colors::rgba(0x10, 0xB9, 0x81, 0.16)
            } else if hovered && !disabled {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.07)
            } else {
                iced::Color::TRANSPARENT
            };
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(background)),
                text_color: icon_tone,
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: iced::border::radius(ITEM_RADIUS),
                },
                shadow: iced::Shadow::default(),
            }
        });
    if let Some(message) = message {
        item = item.on_press(message);
    }

    let with_indicator: Element<'a, Message> = if active {
        row![indicator, item]
            .align_y(Alignment::Center)
            .width(Length::Fixed(RAIL_WIDTH))
            .into()
    } else {
        container(item)
            .width(Length::Fixed(RAIL_WIDTH))
            .center_x(Length::Fixed(RAIL_WIDTH))
            .into()
    };

    let _ = (theme_mode, lang);
    tooltip(
        with_indicator,
        container(
            text(label)
                .size(11)
                .font(fonts::body())
                .style(|_| theme::solid_text(colors::rgb(0xF8, 0xFA, 0xFC))),
        )
        .padding([5, 9])
        .style(|_| {
            container::Style::default()
                .background(colors::rgb(0x1E, 0x29, 0x3B))
                .border(iced::Border {
                    color: colors::rgba(0xFF, 0xFF, 0xFF, 0.10),
                    width: 1.0,
                    radius: iced::border::radius(7),
                })
        }),
        tooltip::Position::Right,
    )
    .gap(8)
    .into()
}

fn localized(lang: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match lang {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}
