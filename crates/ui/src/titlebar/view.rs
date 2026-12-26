use iced::widget::{Space, button, column, container, mouse_area, row, text};
use iced::{Alignment, Element, Fill, Length, Padding, Theme};
use platform::window::WindowAction;

use crate::theme::{
    self, AppLanguage, ThemeMode, colors, fonts,
    icons::{self, Glyph},
};

const BAR_HEIGHT: u32 = 42;
const BAR_DIVIDER_HEIGHT: f32 = 1.0;
const LOGO_EDGE: f32 = 24.0;
const LOGO_RADIUS: f32 = 7.0;
const LOGO_GLYPH: f32 = 12.0;
const STATUS_DOT: f32 = 6.0;
const TOOL_BUTTON_W: f32 = 30.0;
const TOOL_BUTTON_H: f32 = 28.0;
const TOOL_GLYPH: f32 = 15.0;
const CONTROL_BUTTON_W: f32 = 34.0;
const CONTROL_BUTTON_H: f32 = 28.0;
const CONTROL_GLYPH: f32 = 14.0;
const MACOS_TRAFFIC_LIGHTS_RESERVED_WIDTH: f32 = 82.0;

fn bar_bg(theme: &Theme) -> iced::Color {
    if theme_mode_is_dark(theme) {
        colors::rgb(0x07, 0x0B, 0x12)
    } else {
        colors::rgb(0x0E, 0x15, 0x25)
    }
}

fn theme_mode_is_dark(theme: &Theme) -> bool {
    colors::palette(theme).card == colors::DARK.card
}

fn bar_text(theme: &Theme) -> iced::Color {
    if theme_mode_is_dark(theme) {
        colors::rgb(0xF1, 0xF5, 0xF9)
    } else {
        colors::rgb(0xF8, 0xFA, 0xFC)
    }
}

fn bar_muted() -> iced::Color {
    colors::rgb(0x94, 0xA3, 0xB8)
}

pub fn view<'a, Message>(
    theme_mode: ThemeMode,
    app_language: AppLanguage,
    is_maximized: bool,
    status_label: &'a str,
    status_busy: bool,
    on_toggle_theme: Message,
    on_toggle_language: Message,
    on_window_action: impl Fn(WindowAction) -> Message + Copy + 'a,
    radius: f32,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let drag_zone = mouse_area(
        container(
            row![
                brand_cluster(status_label, status_busy),
                Space::new().width(Fill),
            ]
            .align_y(Alignment::Center)
            .height(Fill),
        )
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 12.0,
        })
        .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(on_window_action(WindowAction::Drag));

    let right_controls = container(
        row![
            tool_button(
                theme_mode,
                language_toggle_glyph(app_language),
                on_toggle_language,
            ),
            tool_button(
                theme_mode,
                theme_toggle_glyph(theme_mode),
                on_toggle_theme,
            ),
            container(Space::new().width(1.0).height(16.0)).style(|_| {
                container::Style::default().background(colors::rgba(0xFF, 0xFF, 0xFF, 0.10))
            }),
            control_button(
                Glyph::Minimize,
                on_window_action(WindowAction::Minimize),
                ControlKind::Normal,
            ),
            control_button(
                if is_maximized {
                    Glyph::Restore
                } else {
                    Glyph::Maximize
                },
                on_window_action(WindowAction::ToggleMaximize),
                ControlKind::Normal,
            ),
            control_button(
                Glyph::Close,
                on_window_action(WindowAction::Close),
                ControlKind::Close,
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 0.0,
    });

    bar_shell(
        row![drag_zone, right_controls]
            .align_y(Alignment::Center)
            .height(Fill)
            .into(),
        radius,
        BAR_HEIGHT,
    )
}

pub fn macos_overlay_view<'a, Message>(
    theme_mode: ThemeMode,
    app_language: AppLanguage,
    status_label: &'a str,
    status_busy: bool,
    on_toggle_theme: Message,
    on_toggle_language: Message,
    on_window_action: impl Fn(WindowAction) -> Message + Copy + 'a,
    radius: f32,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let drag_zone = mouse_area(
        container(
            row![
                Space::new().width(Length::Fixed(MACOS_TRAFFIC_LIGHTS_RESERVED_WIDTH)),
                brand_cluster(status_label, status_busy),
            ]
            .align_y(Alignment::Center)
            .width(Fill)
            .height(Fill),
        )
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 12.0,
        })
        .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(on_window_action(WindowAction::Drag));

    let right_tools = container(
        row![
            tool_button(
                theme_mode,
                language_toggle_glyph(app_language),
                on_toggle_language,
            ),
            tool_button(
                theme_mode,
                theme_toggle_glyph(theme_mode),
                on_toggle_theme,
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 0.0,
    });

    bar_shell(
        row![drag_zone, right_tools]
            .align_y(Alignment::Center)
            .height(Fill)
            .into(),
        radius,
        BAR_HEIGHT,
    )
}

fn brand_cluster<'a, Message: 'a>(
    status_label: &'a str,
    status_busy: bool,
) -> Element<'a, Message> {
    row![
        logo(),
        text("LANScanner")
            .font(fonts::semibold())
            .size(13)
            .style(|theme: &Theme| theme::solid_text(bar_text(theme))),
        Space::new().width(2),
        status_pill(status_label, status_busy),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn logo<'a, Message: 'a>() -> Element<'a, Message> {
    let gradient = iced::gradient::Linear::new(0.9_f32)
        .add_stop(0.0, colors::rgb(0x34, 0xD3, 0x99))
        .add_stop(1.0, colors::rgb(0x05, 0x96, 0x69));
    container(icons::glyph(Glyph::Terminal, LOGO_GLYPH, iced::Color::WHITE))
        .width(LOGO_EDGE)
        .height(LOGO_EDGE)
        .center_x(Length::Fixed(LOGO_EDGE))
        .center_y(Length::Fixed(LOGO_EDGE))
        .style(move |_theme: &Theme| {
            container::Style::default()
                .background(iced::Background::Gradient(iced::Gradient::Linear(
                    gradient,
                )))
                .border(iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: iced::border::radius(LOGO_RADIUS),
                })
        })
        .into()
}

fn status_pill<'a, Message: 'a>(label: &'a str, busy: bool) -> Element<'a, Message> {
    let (dot_color, text_color) = if busy {
        (
            colors::rgb(0xFB, 0xBF, 0x24),
            colors::rgb(0xFD, 0xE6, 0x8A),
        )
    } else {
        (colors::rgb(0x34, 0xD3, 0x99), colors::rgb(0xCB, 0xD5, 0xE1))
    };

    container(
        row![
            container(Space::new().width(STATUS_DOT).height(STATUS_DOT)).style(move |_| {
                container::Style::default()
                    .background(dot_color)
                    .border(iced::Border {
                        color: iced::Color::TRANSPARENT,
                        width: 0.0,
                        radius: iced::border::radius(999),
                    })
            }),
            text(label)
                .font(fonts::semibold())
                .size(11)
                .style(move |_| theme::solid_text(text_color)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([4, 9])
    .style(|_| {
        container::Style::default()
            .background(colors::rgba(0xFF, 0xFF, 0xFF, 0.07))
            .border(iced::Border {
                color: colors::rgba(0xFF, 0xFF, 0xFF, 0.10),
                width: 1.0,
                radius: iced::border::radius(999),
            })
    })
    .into()
}

fn tool_button<'a, Message>(theme_mode: ThemeMode, glyph: Glyph, message: Message) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let tone = if theme_mode == ThemeMode::Dark {
        colors::rgb(0x94, 0xA3, 0xB8)
    } else {
        colors::rgb(0xA3, 0xB0, 0xC2)
    };
    button(icons::centered(glyph, TOOL_BUTTON_H, TOOL_GLYPH, tone))
        .width(Length::Fixed(TOOL_BUTTON_W))
        .height(Length::Fixed(TOOL_BUTTON_H))
        .padding(0)
        .style(bar_tool_button_style)
        .on_press(message)
        .into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ControlKind {
    Normal,
    Close,
}

fn control_button<'a, Message>(
    glyph: Glyph,
    message: Message,
    kind: ControlKind,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(icons::centered(
        glyph,
        CONTROL_BUTTON_H,
        CONTROL_GLYPH,
        bar_muted(),
    ))
    .width(Length::Fixed(CONTROL_BUTTON_W))
    .height(Length::Fixed(CONTROL_BUTTON_H))
    .padding(0)
    .style(move |_theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (background, text_color) = match (kind, hovered) {
            (ControlKind::Close, true) => (colors::rgb(0xE5, 0x48, 0x4D), iced::Color::WHITE),
            (_, true) => (colors::rgba(0xFF, 0xFF, 0xFF, 0.10), iced::Color::WHITE),
            (_, false) => (iced::Color::TRANSPARENT, bar_muted()),
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color,
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::radius(7),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press(message)
    .into()
}

fn bar_tool_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        snap: false,
        background: Some(iced::Background::Color(if hovered {
            colors::rgba(0xFF, 0xFF, 0xFF, 0.10)
        } else {
            iced::Color::TRANSPARENT
        })),
        text_color: colors::rgb(0x94, 0xA3, 0xB8),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::radius(7),
        },
        shadow: iced::Shadow::default(),
    }
}

fn bar_shell<'a, Message>(
    body: Element<'a, Message>,
    radius: f32,
    height: u32,
) -> Element<'a, Message>
where
    Message: 'a,
{
    container(
        column![
            container(body).height(Fill).width(Fill),
            container("")
                .width(Fill)
                .height(BAR_DIVIDER_HEIGHT)
                .style(|_| container::Style::default()
                    .background(colors::rgba(0xFF, 0xFF, 0xFF, 0.07))),
        ]
        .height(height),
    )
    .style(move |theme| {
        let mut style = theme::styles::titlebar_with_radius(theme, radius);
        style.background = Some(iced::Background::Color(bar_bg(theme)));
        style.border.color = iced::Color::TRANSPARENT;
        style
    })
    .into()
}

fn theme_toggle_glyph(theme_mode: ThemeMode) -> Glyph {
    if theme_mode == ThemeMode::Dark {
        Glyph::Sun
    } else {
        Glyph::Moon
    }
}

fn language_toggle_glyph(app_language: AppLanguage) -> Glyph {
    match app_language {
        AppLanguage::Chinese | AppLanguage::English => Glyph::Languages,
    }
}
