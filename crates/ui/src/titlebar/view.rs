use iced::widget::{Space, button, column, container, mouse_area, row, text};
use iced::{Alignment, Element, Fill, Length, Padding, Theme};
use platform::window::WindowAction;

use crate::theme::{
    AppLanguage, ThemeMode, colors, fonts,
    icons::{self, Glyph},
};

const BAR_HEIGHT: u32 = 50;
const BAR_DIVIDER_HEIGHT: f32 = 1.0;
const LOGO_EDGE: f32 = 26.0;
const LOGO_RADIUS: f32 = 8.0;
const LOGO_GLYPH: f32 = 14.0;
const STATUS_DOT: f32 = 6.0;
const TOOL_BUTTON: f32 = 32.0;
const TOOL_GLYPH: f32 = 15.0;
const CONTROL_BUTTON_W: f32 = 32.0;
const CONTROL_BUTTON_H: f32 = 30.0;
const CONTROL_GLYPH: f32 = 14.0;
const MACOS_TRAFFIC_LIGHTS_RESERVED_WIDTH: f32 = 82.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarTab {
    Scan,
    History,
    Credentials,
}

#[derive(Clone, Copy)]
struct BarColors {
    background: iced::Color,
    divider: iced::Color,
    text: iced::Color,
    muted: iced::Color,
    tab_active_bg: iced::Color,
    tab_active_text: iced::Color,
    tab_hover_bg: iced::Color,
    icon: iced::Color,
    icon_hover_bg: iced::Color,
}

fn bar_colors(theme_mode: ThemeMode) -> BarColors {
    if theme_mode == ThemeMode::Dark {
        BarColors {
            background: colors::rgb(0x18, 0x17, 0x25),
            divider: colors::rgb(0x2C, 0x29, 0x42),
            text: colors::rgb(0xEF, 0xED, 0xF9),
            muted: colors::rgb(0x9B, 0x97, 0xB8),
            tab_active_bg: colors::rgba(0x8B, 0x7C, 0xF6, 0.20),
            tab_active_text: colors::rgb(0xB4, 0xA8, 0xFF),
            tab_hover_bg: colors::rgba(0xFF, 0xFF, 0xFF, 0.05),
            icon: colors::rgb(0x9B, 0x97, 0xB8),
            icon_hover_bg: colors::rgba(0xFF, 0xFF, 0xFF, 0.07),
        }
    } else {
        BarColors {
            background: colors::rgb(0xFF, 0xFF, 0xFF),
            divider: colors::rgb(0xE6, 0xE3, 0xF0),
            text: colors::rgb(0x17, 0x15, 0x2A),
            muted: colors::rgb(0x6F, 0x6B, 0x87),
            tab_active_bg: colors::rgb(0xED, 0xEA, 0xFE),
            tab_active_text: colors::rgb(0x5A, 0x49, 0xD6),
            tab_hover_bg: colors::rgb(0xF3, 0xF1, 0xFA),
            icon: colors::rgb(0x6F, 0x6B, 0x87),
            icon_hover_bg: colors::rgb(0xF3, 0xF1, 0xFA),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn view<'a, Message>(
    theme_mode: ThemeMode,
    app_language: AppLanguage,
    is_maximized: bool,
    active_tab: TitlebarTab,
    status_label: &'a str,
    status_busy: bool,
    on_help: Message,
    on_tab_scan: Message,
    on_tab_history: Message,
    on_tab_credentials: Message,
    on_toggle_theme: Message,
    on_toggle_language: Message,
    on_window_action: impl Fn(WindowAction) -> Message + Copy + 'a,
    radius: f32,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let c = bar_colors(theme_mode);

    let drag_zone = mouse_area(
        container(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill),
    )
    .on_press(on_window_action(WindowAction::Drag));

    let right_controls = container(
        row![
            icon_button(c.icon, c.icon_hover_bg, Glyph::Help, on_help,),
            icon_button(
                c.icon,
                c.icon_hover_bg,
                language_toggle_glyph(app_language),
                on_toggle_language,
            ),
            icon_button(
                c.icon,
                c.icon_hover_bg,
                theme_toggle_glyph(theme_mode),
                on_toggle_theme,
            ),
            container(Space::new().width(1.0).height(18.0))
                .style(move |_| { container::Style::default().background(c.divider) }),
            control_button(
                c.icon,
                c.icon_hover_bg,
                Glyph::Minimize,
                on_window_action(WindowAction::Minimize),
                false,
            ),
            control_button(
                c.icon,
                c.icon_hover_bg,
                if is_maximized {
                    Glyph::Restore
                } else {
                    Glyph::Maximize
                },
                on_window_action(WindowAction::ToggleMaximize),
                false,
            ),
            control_button(
                c.icon,
                c.icon_hover_bg,
                Glyph::Close,
                on_window_action(WindowAction::Close),
                true,
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 0.0,
    });

    let content = row![
        container(brand_cluster(c, app_language, status_label, status_busy))
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 16.0,
            })
            .align_y(iced::alignment::Vertical::Center),
        container(nav_tabs(
            c,
            app_language,
            active_tab,
            on_tab_scan,
            on_tab_history,
            on_tab_credentials,
        ))
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 20.0,
        })
        .align_y(iced::alignment::Vertical::Center),
        drag_zone,
        right_controls,
    ]
    .align_y(Alignment::Center)
    .height(Fill);

    bar_shell(content.into(), c.background, c.divider, radius, BAR_HEIGHT)
}

#[allow(clippy::too_many_arguments)]
pub fn macos_overlay_view<'a, Message>(
    theme_mode: ThemeMode,
    app_language: AppLanguage,
    active_tab: TitlebarTab,
    status_label: &'a str,
    status_busy: bool,
    on_help: Message,
    on_tab_scan: Message,
    on_tab_history: Message,
    on_tab_credentials: Message,
    on_toggle_theme: Message,
    on_toggle_language: Message,
    on_window_action: impl Fn(WindowAction) -> Message + Copy + 'a,
    radius: f32,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let c = bar_colors(theme_mode);
    let drag_zone = mouse_area(
        container(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill),
    )
    .on_press(on_window_action(WindowAction::Drag));

    let right_tools = container(
        row![
            icon_button(c.icon, c.icon_hover_bg, Glyph::Help, on_help,),
            icon_button(
                c.icon,
                c.icon_hover_bg,
                language_toggle_glyph(app_language),
                on_toggle_language,
            ),
            icon_button(
                c.icon,
                c.icon_hover_bg,
                theme_toggle_glyph(theme_mode),
                on_toggle_theme,
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 0.0,
    });

    let content = row![
        Space::new().width(Length::Fixed(MACOS_TRAFFIC_LIGHTS_RESERVED_WIDTH)),
        container(brand_cluster(c, app_language, status_label, status_busy))
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 8.0,
            })
            .align_y(iced::alignment::Vertical::Center),
        container(nav_tabs(
            c,
            app_language,
            active_tab,
            on_tab_scan,
            on_tab_history,
            on_tab_credentials,
        ))
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 20.0,
        })
        .align_y(iced::alignment::Vertical::Center),
        drag_zone,
        right_tools,
    ]
    .align_y(Alignment::Center)
    .height(Fill);

    bar_shell(content.into(), c.background, c.divider, radius, BAR_HEIGHT)
}

fn brand_cluster<'a, Message: 'a>(
    c: BarColors,
    app_language: AppLanguage,
    status_label: &'a str,
    status_busy: bool,
) -> Element<'a, Message> {
    let subtitle = match app_language {
        AppLanguage::Chinese => "SSH 扫描",
        AppLanguage::English => "SSH Scanner",
    };
    row![
        logo(),
        text("LANScanner")
            .font(fonts::semibold())
            .size(14)
            .style(move |_| crate::theme::solid_text(c.text)),
        text(subtitle)
            .font(fonts::body())
            .size(10)
            .style(move |_| crate::theme::solid_text(c.muted)),
        Space::new().width(4),
        status_pill(c, status_label, status_busy),
    ]
    .spacing(7)
    .align_y(Alignment::Center)
    .into()
}

fn logo<'a, Message: 'a>() -> Element<'a, Message> {
    let gradient = iced::gradient::Linear::new(0.9_f32)
        .add_stop(0.0, colors::rgb(0x6C, 0x5C, 0xE7))
        .add_stop(1.0, colors::rgb(0x9B, 0x6B, 0xF2));
    container(icons::glyph(
        Glyph::ScanLine,
        LOGO_GLYPH,
        iced::Color::WHITE,
    ))
    .width(LOGO_EDGE)
    .height(LOGO_EDGE)
    .center_x(Length::Fixed(LOGO_EDGE))
    .center_y(Length::Fixed(LOGO_EDGE))
    .style(move |_theme: &Theme| {
        container::Style::default()
            .background(iced::Background::Gradient(iced::Gradient::Linear(gradient)))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::radius(LOGO_RADIUS),
            })
            .shadow(iced::Shadow {
                color: colors::rgba(0x6C, 0x5C, 0xE7, 0.30),
                offset: iced::Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            })
    })
    .into()
}

fn status_pill<'a, Message: 'a>(c: BarColors, label: &'a str, busy: bool) -> Element<'a, Message> {
    let (dot_color, text_color, bg, border) = if busy {
        (
            colors::rgb(0xF5, 0x9E, 0x0B),
            colors::rgb(0xB4, 0x53, 0x09),
            colors::rgba(0xF5, 0x9E, 0x0B, 0.10),
            colors::rgba(0xF5, 0x9E, 0x0B, 0.22),
        )
    } else {
        (
            colors::rgb(0x22, 0xC5, 0x5E),
            colors::rgb(0x15, 0x80, 0x3D),
            colors::rgba(0x22, 0xC5, 0x5E, 0.10),
            colors::rgba(0x22, 0xC5, 0x5E, 0.22),
        )
    };
    let _ = c;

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
                .size(10)
                .style(move |_| crate::theme::solid_text(text_color)),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(move |_| {
        container::Style::default()
            .background(bg)
            .border(iced::Border {
                color: border,
                width: 1.0,
                radius: iced::border::radius(999),
            })
    })
    .into()
}

fn nav_tabs<'a, Message>(
    c: BarColors,
    app_language: AppLanguage,
    active_tab: TitlebarTab,
    on_tab_scan: Message,
    on_tab_history: Message,
    on_tab_credentials: Message,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let scan_label = match app_language {
        AppLanguage::Chinese => "扫描",
        AppLanguage::English => "Scan",
    };
    let history_label = match app_language {
        AppLanguage::Chinese => "历史",
        AppLanguage::English => "History",
    };
    let credentials_label = match app_language {
        AppLanguage::Chinese => "凭据",
        AppLanguage::English => "Credentials",
    };

    row![
        nav_tab(c, scan_label, active_tab == TitlebarTab::Scan, on_tab_scan),
        nav_tab(
            c,
            history_label,
            active_tab == TitlebarTab::History,
            on_tab_history
        ),
        nav_tab(
            c,
            credentials_label,
            active_tab == TitlebarTab::Credentials,
            on_tab_credentials
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

fn nav_tab<'a, Message>(
    c: BarColors,
    label: &'static str,
    active: bool,
    message: Message,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(
        text(label)
            .font(if active {
                fonts::semibold()
            } else {
                fonts::body()
            })
            .size(12)
            .style(move |_| {
                crate::theme::solid_text(if active { c.tab_active_text } else { c.muted })
            }),
    )
    .padding([7, 14])
    .style(move |_theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if active {
            c.tab_active_bg
        } else if hovered {
            c.tab_hover_bg
        } else {
            iced::Color::TRANSPARENT
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color: if active { c.tab_active_text } else { c.muted },
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::radius(10),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press_maybe((!active).then_some(message))
    .into()
}

fn icon_button<'a, Message>(
    tone: iced::Color,
    hover_bg: iced::Color,
    glyph: Glyph,
    message: Message,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(icons::centered(glyph, TOOL_BUTTON, TOOL_GLYPH, tone))
        .width(Length::Fixed(TOOL_BUTTON))
        .height(Length::Fixed(TOOL_BUTTON))
        .padding(0)
        .style(move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(if hovered {
                    hover_bg
                } else {
                    iced::Color::TRANSPARENT
                })),
                text_color: tone,
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: iced::border::radius(9),
                },
                shadow: iced::Shadow::default(),
            }
        })
        .on_press(message)
        .into()
}

fn control_button<'a, Message>(
    tone: iced::Color,
    hover_bg: iced::Color,
    glyph: Glyph,
    message: Message,
    is_close: bool,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    button(icons::centered(
        glyph,
        CONTROL_BUTTON_H,
        CONTROL_GLYPH,
        tone,
    ))
    .width(Length::Fixed(CONTROL_BUTTON_W))
    .height(Length::Fixed(CONTROL_BUTTON_H))
    .padding(0)
    .style(move |_theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (background, text_color) = if hovered && is_close {
            (colors::rgb(0xE5, 0x48, 0x4D), iced::Color::WHITE)
        } else if hovered {
            (hover_bg, tone)
        } else {
            (iced::Color::TRANSPARENT, tone)
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color,
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::radius(9),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press(message)
    .into()
}

fn bar_shell<'a, Message>(
    body: Element<'a, Message>,
    background: iced::Color,
    divider: iced::Color,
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
                .style(move |_| container::Style::default().background(divider)),
        ]
        .height(height),
    )
    .style(move |theme| {
        let mut style = crate::theme::styles::titlebar_with_radius(theme, radius);
        style.background = Some(iced::Background::Color(background));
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
