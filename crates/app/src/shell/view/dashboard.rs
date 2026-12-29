use iced::widget::{
    Space, button, column, container, progress_bar, row, scrollable, slider, text, text_input,
    tooltip,
};
use iced::{Alignment, Element, Fill, Length, Padding, Theme, border};
use ssh_core::scanner::{Device, DeviceStatus, SshPortProbeStatus};
use ui::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;

use super::super::ShellApp;
use super::dropdown_metrics::{
    FIELD_HEIGHT, FIELD_LABEL_GAP, FIELD_LABEL_HEIGHT, FIELD_ROW_GAP, HERO_GAP, HERO_WIDTH,
    SCAN_CARD_PADDING,
};
use super::header_status::result_header_status;
use super::style::{
    self, ACCENT, ACCENT_DEEP, ACCENT_LIGHT, DANGER, SUCCESS, WARNING, accent, accent_soft,
    card_style, field_box_style, hairline, is_dark, muted_icon, surface_soft, text_muted,
    text_strong,
};
use super::toolbar;

const ADAPTER_FIELD_WIDTH: f32 = 190.0;
const PORTS_FIELD_WIDTH: f32 = 96.0;
const WORKERS_WIDTH: f32 = 150.0;
const FORM_ROW_HEIGHT: f32 = FIELD_LABEL_HEIGHT + FIELD_LABEL_GAP + FIELD_HEIGHT;
const HERO_HEIGHT: f32 = FORM_ROW_HEIGHT * 2.0 + FIELD_ROW_GAP;
const LOG_PANEL_HEIGHT: f32 = 96.0;
const LOG_TIME_WIDTH: f32 = 58.0;

const DEVICE_CARD_RADIUS: f32 = 16.0;
const DEVICE_ICON_BOX: f32 = 34.0;
const DEVICE_TOP_ROW: f32 = 34.0;
const DEVICE_BANNER_ROW: f32 = 16.0;
const DEVICE_FOOTER_ROW: f32 = 26.0;
const DEVICE_CARD_PADDING: f32 = 14.0;
const DEVICE_CARD_CONTENT_HEIGHT: f32 =
    DEVICE_TOP_ROW + 8.0 + DEVICE_BANNER_ROW + 8.0 + DEVICE_FOOTER_ROW;
const DEVICE_CARD_HEIGHT: f32 = DEVICE_CARD_CONTENT_HEIGHT + DEVICE_CARD_PADDING * 2.0;

pub(super) fn body<'a>(
    app: &'a ShellApp,
    network_dropdown: Element<'a, Message>,
    credential_dropdown: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut content = column![].width(Fill).height(Fill);

    content = content.push(scan_panel(app, network_dropdown, credential_dropdown));

    if let Some(status_strip) = result_header_status(
        app.notice.as_ref(),
        app.connection_status.as_deref(),
        app.app_language,
    ) {
        content = content
            .push(Space::new().height(Length::Fixed(10.0)))
            .push(status_strip);
    }

    if let Some(banner) = toolbar::history_banner(app) {
        content = content
            .push(Space::new().height(Length::Fixed(10.0)))
            .push(banner);
    }

    content = content
        .push(Space::new().height(Length::Fixed(14.0)))
        .push(metrics_row(app))
        .push(Space::new().height(Length::Fixed(16.0)))
        .push(results_header(app))
        .push(Space::new().height(Length::Fixed(12.0)))
        .push(container(device_area(app)).width(Fill).height(Fill))
        .push(Space::new().height(Length::Fixed(12.0)))
        .push(log_feed(app));

    content.into()
}

fn scan_panel<'a>(
    app: &'a ShellApp,
    network_dropdown: Element<'a, Message>,
    credential_dropdown: Element<'a, Message>,
) -> Element<'a, Message> {
    let lang = app.app_language;
    let disabled = app.is_scanning || app.is_verifying || app.is_connecting;

    // Row 1: adapter / target / ports / workers.
    let adapter_field = column![
        field_label(localized(lang, "网卡", "Adapter")),
        container(network_dropdown)
            .width(Fill)
            .height(Length::Fixed(FIELD_HEIGHT))
            .center_y(Length::Fixed(FIELD_HEIGHT)),
    ]
    .spacing(FIELD_LABEL_GAP)
    .width(Length::Fixed(ADAPTER_FIELD_WIDTH));

    let target_field = column![
        field_label(localized(lang, "目标网段", "Target Subnet")),
        container(
            row![
                icons::centered(Glyph::Radar, 16.0, 13.0, muted_icon()),
                text_input("192.168.1.0/24", &app.scan_target_input)
                    .on_input_maybe((!disabled).then_some(Message::SetScanTarget))
                    .size(12)
                    .font(fonts::body())
                    .padding([9, 0])
                    .style(field_input_style)
                    .width(Fill),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(FIELD_HEIGHT))
        .padding([0, 10])
        .align_y(iced::alignment::Vertical::Center)
        .style(field_box_style),
    ]
    .spacing(FIELD_LABEL_GAP)
    .width(Fill);

    let ports_field = column![
        field_label(localized(lang, "端口", "Ports")),
        container(
            text_input("22, 2222", &app.scan_ports_input)
                .on_input_maybe((!disabled).then_some(Message::SetScanPorts))
                .size(12)
                .font(fonts::body())
                .padding([9, 0])
                .style(field_input_style)
                .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(FIELD_HEIGHT))
        .padding([0, 10])
        .align_y(iced::alignment::Vertical::Center)
        .style(field_box_style),
    ]
    .spacing(FIELD_LABEL_GAP)
    .width(Length::Fixed(PORTS_FIELD_WIDTH));

    let workers_field = workers_field(app);

    let row_one = row![adapter_field, target_field, ports_field, workers_field]
        .spacing(10)
        .align_y(Alignment::Start)
        .width(Fill);

    // Row 2: username / password.
    let username_box = container(
        row![
            container(icons::centered(Glyph::KeyRound, 16.0, 12.0, muted_icon())).padding(
                Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 10.0,
                }
            ),
            container(
                text_input(username_input_placeholder(lang), &app.ssh_username)
                    .on_input_maybe((!disabled).then_some(Message::SetUsername))
                    .size(12)
                    .font(fonts::body())
                    .padding([9, 0])
                    .style(merged_input_style)
                    .width(Fill),
            )
            .width(Fill)
            .height(Fill)
            .center_y(Fill),
            container(credential_dropdown)
                .width(Length::Fixed(28.0))
                .height(Fill)
                .center_y(Fill),
        ]
        .width(Fill)
        .height(Fill)
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(Length::Fixed(FIELD_HEIGHT))
    .style(field_box_style)
    .clip(true);

    let username_field = column![field_label(username_label(lang)), username_box]
        .spacing(FIELD_LABEL_GAP)
        .width(Fill);

    let password_field = column![
        field_label(password_label(lang)),
        container(
            row![
                icons::centered(Glyph::Lock, 16.0, 12.0, muted_icon()),
                text_input(password_input_placeholder(lang), &app.password)
                    .secure(true)
                    .on_input_maybe((!disabled).then_some(Message::SetPassword))
                    .size(12)
                    .font(fonts::body())
                    .padding([9, 0])
                    .style(field_input_style)
                    .width(Fill),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(FIELD_HEIGHT))
        .padding([0, 10])
        .align_y(iced::alignment::Vertical::Center)
        .style(field_box_style),
    ]
    .spacing(FIELD_LABEL_GAP)
    .width(Fill);

    let row_two = row![username_field, password_field]
        .spacing(10)
        .align_y(Alignment::Start)
        .width(Fill);

    let form = column![row_one, row_two].spacing(FIELD_ROW_GAP).width(Fill);

    let panel = row![hero_panel(app), form]
        .spacing(HERO_GAP)
        .align_y(Alignment::Start)
        .width(Fill);

    container(panel)
        .width(Fill)
        .padding(SCAN_CARD_PADDING)
        .style(card_style)
        .into()
}

fn hero_panel<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let lang = app.app_language;
    let (status_text, status_hint) = hero_status(app);

    let header = row![
        text(localized(lang, "扫描控制", "SCAN CONTROL"))
            .size(10)
            .font(fonts::semibold())
            .style(|_| theme::solid_text(colors::rgba(0xFF, 0xFF, 0xFF, 0.72))),
        Space::new().width(Fill),
        container(Space::new().width(7.0).height(7.0)).style(move |_| {
            container::Style::default()
                .background(
                    if app.is_scanning || app.is_verifying || app.is_connecting {
                        colors::rgb(0xFD, 0xE6, 0x8A)
                    } else {
                        colors::rgb(0x86, 0xEF, 0xAC)
                    },
                )
                .border(iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(999),
                })
        }),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let title = text(status_text)
        .size(17)
        .font(fonts::semibold())
        .wrapping(iced::widget::text::Wrapping::None)
        .style(|_| theme::solid_text(colors::rgb(0xFF, 0xFF, 0xFF)));

    let hint = text(status_hint)
        .size(10)
        .font(fonts::body())
        .wrapping(iced::widget::text::Wrapping::None)
        .style(|_| theme::solid_text(colors::rgba(0xFF, 0xFF, 0xFF, 0.78)));

    let scan_enabled =
        app.is_scanning || (!app.is_verifying && !app.is_connecting && !app.is_refreshing_networks);
    let start_button = button(scan_button_content(app))
        .width(Fill)
        .height(Length::Fixed(36.0))
        .padding([0, 10])
        .style(move |_theme: &Theme, status| {
            hero_button_style(status, scan_enabled, app.is_scanning)
        })
        .on_press_maybe(scan_enabled.then_some(if app.is_scanning {
            Message::CancelScan
        } else {
            Message::StartScan
        }));

    let verify_enabled = app.can_start_verify();
    let verify_tip = localized(lang, "验证凭证", "Verify credentials");
    let verify_button: Element<'a, Message> = tooltip(
        button(icons::centered(
            Glyph::Zap,
            36.0,
            15.0,
            if verify_enabled {
                colors::rgb(0xFF, 0xFF, 0xFF)
            } else {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.45)
            },
        ))
        .width(Length::Fixed(36.0))
        .height(Length::Fixed(36.0))
        .padding(0)
        .style(move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let background = if !verify_enabled {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.10)
            } else if hovered {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.30)
            } else {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.18)
            };
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(background)),
                text_color: iced::Color::WHITE,
                border: iced::Border {
                    color: colors::rgba(0xFF, 0xFF, 0xFF, 0.22),
                    width: 1.0,
                    radius: border::radius(11),
                },
                shadow: iced::Shadow::default(),
            }
        })
        .on_press_maybe(verify_enabled.then_some(Message::StartVerify)),
        container(
            text(verify_tip)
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
    .into();

    let content = column![
        header,
        Space::new().height(Length::Fixed(6.0)),
        title,
        Space::new().height(Length::Fixed(2.0)),
        hint,
        Space::new().height(Fill),
        row![start_button, verify_button]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
    ]
    .width(Fill)
    .height(Fill);

    container(content)
        .width(Length::Fixed(HERO_WIDTH))
        .height(Length::Fixed(HERO_HEIGHT))
        .padding(14)
        .style(hero_style)
        .into()
}

fn hero_status(app: &ShellApp) -> (String, String) {
    let lang = app.app_language;
    let ports = app.scan_ports_input.trim();
    let ports = if ports.is_empty() { "22" } else { ports };
    let workers = app.scan_concurrency_input.trim();
    let workers = if workers.is_empty() { "256" } else { workers };
    let hint = match lang {
        AppLanguage::Chinese => format!("端口 {ports} · 并发 {workers}"),
        AppLanguage::English => format!("Ports {ports} · Workers {workers}"),
    };

    if app.is_scanning {
        let percent = app
            .scan_progress
            .filter(|(_, total)| *total > 0)
            .map(|(scanned, total)| ((scanned as f32 / total as f32) * 100.0).round() as u32);
        let text = match (lang, percent) {
            (AppLanguage::Chinese, Some(percent)) => format!("正在扫描 {percent}%"),
            (AppLanguage::English, Some(percent)) => format!("Scanning {percent}%"),
            (AppLanguage::Chinese, None) => String::from("正在扫描…"),
            (AppLanguage::English, None) => String::from("Scanning…"),
        };
        return (text, hint);
    }
    if app.is_verifying {
        let text = match (lang, app.verify_progress) {
            (AppLanguage::Chinese, Some((done, total))) => format!("正在验证 {done}/{total}"),
            (AppLanguage::English, Some((done, total))) => format!("Verifying {done}/{total}"),
            (AppLanguage::Chinese, None) => String::from("正在验证…"),
            (AppLanguage::English, None) => String::from("Verifying…"),
        };
        return (text, hint);
    }
    if app.is_connecting {
        return (
            match lang {
                AppLanguage::Chinese => String::from("正在连接…"),
                AppLanguage::English => String::from("Connecting…"),
            },
            hint,
        );
    }
    if app.is_refreshing_networks {
        return (
            match lang {
                AppLanguage::Chinese => String::from("同步网卡…"),
                AppLanguage::English => String::from("Refreshing…"),
            },
            hint,
        );
    }
    (
        match lang {
            AppLanguage::Chinese => String::from("准备就绪"),
            AppLanguage::English => String::from("Ready to scan"),
        },
        hint,
    )
}

fn hero_style(_theme: &Theme) -> container::Style {
    let gradient = iced::gradient::Linear::new(2.2_f32)
        .add_stop(0.0, ACCENT)
        .add_stop(0.55, colors::rgb(0x7C, 0x63, 0xEE))
        .add_stop(1.0, ACCENT_LIGHT);
    container::Style::default()
        .background(iced::Background::Gradient(iced::Gradient::Linear(gradient)))
        .border(iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(16),
        })
        .shadow(iced::Shadow {
            color: colors::rgba(0x6C, 0x5C, 0xE7, 0.28),
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 18.0,
        })
}

fn hero_button_style(status: button::Status, enabled: bool, is_scanning: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = if !enabled {
        colors::rgba(0xFF, 0xFF, 0xFF, 0.55)
    } else if hovered {
        colors::rgb(0xF1, 0xEE, 0xFF)
    } else {
        colors::rgb(0xFF, 0xFF, 0xFF)
    };
    let text_color = if is_scanning {
        colors::rgb(0xB4, 0x53, 0x09)
    } else {
        ACCENT_DEEP
    };
    button::Style {
        snap: false,
        background: Some(iced::Background::Color(background)),
        text_color,
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(11),
        },
        shadow: iced::Shadow {
            color: colors::rgba(0x2B, 0x1F, 0x6B, 0.22),
            offset: iced::Vector::new(0.0, 3.0),
            blur_radius: 10.0,
        },
    }
}

fn workers_field<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let lang = app.app_language;
    let value = app
        .scan_concurrency_input
        .trim()
        .parse::<f32>()
        .unwrap_or(256.0)
        .clamp(16.0, 1024.0);
    let value_label = app.scan_concurrency_input.clone();

    let header = row![
        field_label(localized(lang, "并发", "Workers")),
        Space::new().width(Fill),
        text(value_label)
            .size(11)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(accent(theme))),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let control = slider(16.0_f32..=1024.0_f32, value, move |next| {
        Message::SetScanConcurrency(format!("{}", next.round() as u32))
    })
    .step(16.0_f32)
    .width(Fill)
    .style(slider_style);

    let slider_box: Element<'a, Message> = container(control)
        .width(Fill)
        .height(Length::Fixed(FIELD_HEIGHT))
        .center_y(Length::Fixed(FIELD_HEIGHT))
        .into();

    column![header, slider_box]
        .spacing(FIELD_LABEL_GAP)
        .width(Length::Fixed(WORKERS_WIDTH))
        .into()
}

fn slider_style(theme: &Theme, _status: slider::Status) -> slider::Style {
    let track = if is_dark(theme) {
        colors::rgb(0x2C, 0x29, 0x42)
    } else {
        colors::rgb(0xE2, 0xDE, 0xF2)
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                iced::Background::Color(ACCENT),
                iced::Background::Color(track),
            ),
            width: 4.0,
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.5 },
            background: iced::Background::Color(ACCENT),
            border_width: 3.0,
            border_color: colors::rgba(0x6C, 0x5C, 0xE7, 0.20),
        },
    }
}

fn white_spinner_tone(_theme: &Theme) -> iced::Color {
    iced::Color::WHITE
}

fn accent_spinner_tone(_theme: &Theme) -> iced::Color {
    ACCENT_DEEP
}

fn scan_button_content<'a>(app: &ShellApp) -> Element<'a, Message> {
    let lang = app.app_language;
    let inner: Element<'a, Message> = if app.is_scanning {
        row![
            icons::themed_rotating_refresh_centered(
                app.spinner_frame(),
                14.0,
                12.0,
                accent_spinner_tone,
            ),
            text(localized(lang, "停止扫描", "Stop Scan"))
                .font(fonts::semibold())
                .size(12)
                .style(|_| theme::solid_text(colors::rgb(0xB4, 0x53, 0x09))),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            icons::centered(Glyph::Zap, 14.0, 13.0, ACCENT_DEEP),
            text(localized(lang, "开始扫描", "Start Scan"))
                .font(fonts::semibold())
                .size(12)
                .style(|_| theme::solid_text(ACCENT_DEEP)),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    };
    container(inner).width(Fill).center_x(Fill).into()
}

fn metrics_row(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    let online = app.online_devices.len();
    let avg_latency = if app.probe_info_by_ip.is_empty() {
        None
    } else {
        let total: u64 = app
            .probe_info_by_ip
            .values()
            .map(|info| u64::from(info.latency_ms))
            .sum();
        Some((total / app.probe_info_by_ip.len() as u64) as u32)
    };

    let online_metric = bare_metric(
        localized(lang, "在线主机", "Online Hosts"),
        online.to_string(),
        localized(lang, "台", "devices"),
    );
    let latency_metric = bare_metric(
        localized(lang, "平均延迟", "Average Latency"),
        avg_latency
            .map(|value| value.to_string())
            .unwrap_or_else(|| String::from("--")),
        "ms",
    );
    let progress_metric = progress_metric(app);

    row![
        online_metric,
        metric_divider(),
        latency_metric,
        metric_divider(),
        progress_metric,
    ]
    .width(Fill)
    .align_y(Alignment::Center)
    .into()
}

fn bare_metric<'a>(label: &'static str, value: String, unit: &'static str) -> Element<'a, Message> {
    container(
        column![
            text(label)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            row![
                text(value)
                    .size(22)
                    .font(fonts::semibold())
                    .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
                text(unit)
                    .size(11)
                    .font(fonts::body())
                    .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            ]
            .spacing(5)
            .align_y(Alignment::End),
        ]
        .spacing(2)
        .width(Length::Shrink),
    )
    .padding(Padding {
        top: 0.0,
        right: 18.0,
        bottom: 0.0,
        left: 4.0,
    })
    .into()
}

fn metric_divider<'a>() -> Element<'a, Message> {
    container(Space::new().width(1.0).height(34.0))
        .style(move |theme: &Theme| container::Style::default().background(hairline(theme)))
        .into()
}

fn progress_metric<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let lang = app.app_language;
    let (scanned, total, elapsed_ms) = scan_progress_display(app);
    let fraction = if total > 0 {
        (scanned as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let percent_label = if total > 0 {
        format!("{}%", (fraction * 100.0).round() as u32)
    } else {
        String::from("--")
    };
    let elapsed_label = elapsed_ms
        .map(crate::workspace_data::format_duration)
        .unwrap_or_else(|| String::from("--"));
    let count_label = if total > 0 {
        format!("{scanned} / {total}")
    } else {
        String::from("-- / --")
    };

    let content = column![
        row![
            text(localized(lang, "扫描进度", "Scan Progress"))
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            Space::new().width(Fill),
            text(count_label)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            Space::new().width(10.0),
            text(percent_label)
                .size(11)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(accent(theme))),
            Space::new().width(8.0),
            text(elapsed_label)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
        ]
        .align_y(Alignment::Center)
        .width(Fill),
        scan_progress_bar(fraction),
    ]
    .spacing(7)
    .width(Fill);

    container(content)
        .width(Fill)
        .padding(Padding {
            top: 0.0,
            right: 4.0,
            bottom: 0.0,
            left: 18.0,
        })
        .into()
}

fn scan_progress_bar<'a>(fraction: f32) -> Element<'a, Message> {
    let fraction = fraction.clamp(0.0, 1.0);
    let gradient = iced::gradient::Linear::new(0.0_f32)
        .add_stop(0.0, colors::rgb(0x6C, 0x5C, 0xE7))
        .add_stop(1.0, colors::rgb(0x9B, 0x6B, 0xF2));
    progress_bar(0.0..=1.0, fraction)
        .girth(5)
        .style(move |theme: &Theme| progress_bar::Style {
            background: iced::Background::Color(if is_dark(theme) {
                colors::rgb(0x2C, 0x29, 0x42)
            } else {
                colors::rgb(0xE6, 0xE3, 0xF0)
            }),
            bar: iced::Background::Gradient(iced::Gradient::Linear(gradient)),
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            },
        })
        .into()
}

fn scan_progress_display(app: &ShellApp) -> (usize, usize, Option<u64>) {
    if let Some((scanned, total)) = app.scan_progress {
        let elapsed = app.scan_started_at.map(|started| {
            crate::workspace_data::now_unix_millis()
                .saturating_sub(started)
                .max(0) as u64
        });
        return (scanned, total, elapsed.or(app.scan_probe_elapsed_ms));
    }
    if app.is_scanning {
        return (
            0,
            app.scan_total_targets.unwrap_or(0),
            app.scan_started_at.map(|started| {
                crate::workspace_data::now_unix_millis()
                    .saturating_sub(started)
                    .max(0) as u64
            }),
        );
    }
    if app.has_scanned {
        let total = app.scan_total_targets.unwrap_or(0);
        let elapsed = app.scan_probe_elapsed_ms.or(app.scan_duration_ms);
        if total > 0 {
            return (total, total, elapsed);
        }
        return (0, 0, elapsed);
    }
    (0, 0, None)
}

fn results_header(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    let total = app.online_devices.len();
    let shown = app.devices.len();
    let count_label = if shown == total {
        total.to_string()
    } else {
        format!("{shown}/{total}")
    };

    let mut header = row![
        text(localized(lang, "发现的主机", "Discovered Hosts"))
            .size(15)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if app.has_scanned {
        header = header.push(count_badge(count_label));
    }

    if let Some(chip) = comparison_chip(app) {
        header = header.push(chip);
    }

    header = header
        .push(Space::new().width(Fill))
        .push(super::filters::scan_result_filter_controls(app))
        .push(toolbar::search_box(app))
        .push(toolbar::export_button(app));

    header.width(Fill).into()
}

fn count_badge<'a>(label: String) -> Element<'a, Message> {
    container(
        text(label)
            .size(11)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(accent(theme))),
    )
    .padding([2, 9])
    .style(move |theme: &Theme| {
        container::Style::default()
            .background(accent_soft(theme))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn comparison_chip<'a>(app: &'a ShellApp) -> Option<Element<'a, Message>> {
    let comparison = app.comparison.as_ref()?;
    let new_count = comparison.new_ips.len();
    let gone_count = comparison.gone_devices.len();
    let changed_count = comparison.changed_ips.len();
    let summary = if !comparison.has_differences() {
        localized(app.app_language, "与上次一致", "Same as last scan").to_owned()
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
    let has_diff = comparison.has_differences();
    let (r, g, b) = if has_diff {
        (0x25u8, 0x63u8, 0xEBu8)
    } else {
        (0x16u8, 0xA3u8, 0x4Au8)
    };
    let tone = colors::rgb(r, g, b);
    Some(
        container(
            text(summary)
                .size(11)
                .font(fonts::body())
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |_| theme::solid_text(tone)),
        )
        .padding([3, 9])
        .style(move |theme: &Theme| {
            container::Style::default()
                .background(colors::rgba(
                    r,
                    g,
                    b,
                    if is_dark(theme) { 0.16 } else { 0.08 },
                ))
                .border(iced::Border {
                    color: colors::rgba(r, g, b, 0.22),
                    width: 1.0,
                    radius: border::radius(999),
                })
        })
        .into(),
    )
}

fn device_area(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    if app.is_scanning && app.devices.is_empty() {
        return ui::device_list::placeholder(
            ui::device_list::PlaceholderState::Scanning {
                spinner_frame: app.spinner_frame(),
                progress: app.scan_progress,
            },
            lang,
        );
    }
    if app.has_scanned {
        if app.devices.is_empty() {
            return ui::device_list::placeholder(result_placeholder_state(app), lang);
        }
        return device_grid(app);
    }
    if app.is_refreshing_networks {
        return ui::device_list::placeholder(
            ui::device_list::PlaceholderState::RefreshingNetworks {
                spinner_frame: app.spinner_frame(),
            },
            lang,
        );
    }
    ui::device_list::placeholder(ui::device_list::PlaceholderState::Idle, lang)
}

fn result_placeholder_state(app: &ShellApp) -> ui::device_list::PlaceholderState {
    if app.online_devices.is_empty() {
        return ui::device_list::PlaceholderState::EmptySubnet;
    }
    if !app.search_query.trim().is_empty() {
        return ui::device_list::PlaceholderState::NoSearchResults {
            query: app.search_query.trim().to_owned(),
        };
    }
    ui::device_list::PlaceholderState::NoMatches
}

fn device_grid(app: &ShellApp) -> Element<'_, Message> {
    let mut rows = column![].spacing(14).width(Fill);
    for chunk in app.devices.chunks(2) {
        let mut pair = row![].spacing(14).width(Fill).align_y(Alignment::Start);
        for device in chunk {
            pair = pair.push(device_card(app, device));
        }
        if chunk.len() == 1 {
            pair = pair.push(Space::new().width(Fill));
        }
        rows = rows.push(pair);
    }

    scrollable(container(rows).width(Fill).padding(Padding {
        top: 0.0,
        right: 4.0,
        bottom: 4.0,
        left: 0.0,
    }))
    .width(Fill)
    .height(Fill)
    .style(theme::styles::custom_scrollbar)
    .into()
}

fn device_card<'a>(app: &'a ShellApp, device: &'a Device) -> Element<'a, Message> {
    let lang = app.app_language;
    let layered_status = app
        .online_devices
        .iter()
        .find(|layered| layered.device.ip == device.ip)
        .map(|layered| layered.ssh_port_status)
        .unwrap_or(SshPortProbeStatus::Unchecked);
    let probe = app.probe_info_by_ip.get(device.ip.as_str());
    let ssh_open = probe.is_some() || layered_status == SshPortProbeStatus::Open;
    let port = probe
        .map(|info| info.port)
        .or_else(|| (layered_status == SshPortProbeStatus::Open).then_some(22));
    let latency = probe.map(|info| info.latency_ms);
    let banner = probe.and_then(|info| info.banner.as_deref());
    let note = app
        .device_notes
        .get(device.ip.as_str())
        .filter(|value| !value.trim().is_empty());
    let credential = app.verified_credentials_by_ip.get(device.ip.as_str());
    let diff = device_diff_tag(app, device.ip.as_str());

    let failed = matches!(device.status, DeviceStatus::Denied | DeviceStatus::Error);
    let (icon_color, icon_tint) = if failed {
        (DANGER, colors::rgba(0xE5, 0x48, 0x4D, 0.10))
    } else if device.status == DeviceStatus::Ready {
        (SUCCESS, colors::rgba(0x16, 0xA3, 0x4A, 0.10))
    } else if ssh_open {
        (ACCENT, colors::rgba(0x6C, 0x5C, 0xE7, 0.10))
    } else {
        (
            colors::rgb(0x9C, 0xA3, 0xAF),
            colors::rgba(0x9C, 0xA3, 0xAF, 0.12),
        )
    };

    let icon_box = container(icons::centered(
        Glyph::Terminal,
        DEVICE_ICON_BOX,
        15.0,
        icon_color,
    ))
    .width(DEVICE_ICON_BOX)
    .height(DEVICE_ICON_BOX)
    .style(move |_| {
        container::Style::default()
            .background(icon_tint)
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(10),
            })
    });

    let name_text = {
        let name = device.name.trim();
        if name.is_empty() || name == device.ip {
            String::new()
        } else {
            name.to_owned()
        }
    };

    let mut ip_line = row![
        text(&device.ip)
            .size(14)
            .font(fonts::semibold())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if let Some(port) = port {
        ip_line = ip_line.push(port_chip(format!(":{port}")));
    }

    let mut sub_line = row![].spacing(6).align_y(Alignment::Center);
    if !name_text.is_empty() {
        sub_line = sub_line.push(
            text(name_text)
                .size(11)
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
        );
    }
    if let Some(tag) = diff {
        sub_line = sub_line.push(diff_badge(tag, lang));
    }
    if device.status == DeviceStatus::Ready
        && let Some(pair) = credential
    {
        let label = match pair
            .password
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            Some(password) => format!("{} / {}", pair.username, password),
            None => pair.username.clone(),
        };
        sub_line = sub_line.push(credential_chip(label));
    }

    let title_column = column![ip_line, sub_line]
        .spacing(3)
        .width(Fill)
        .align_x(Alignment::Start);

    let mut top_row = row![
        icon_box,
        title_column,
        status_chip(lang, device.status, ssh_open)
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .height(Length::Fixed(DEVICE_TOP_ROW));
    let _ = &mut top_row;

    let banner_text = banner
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.trim().to_owned())
        .unwrap_or_else(|| {
            localized(lang, "未获取到 SSH Banner", "No SSH banner captured").to_owned()
        });
    let banner_row = container(
        text(banner_text)
            .size(11)
            .font(fonts::body())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    )
    .width(Fill)
    .height(Length::Fixed(DEVICE_BANNER_ROW))
    .align_y(iced::alignment::Vertical::Center)
    .clip(true);

    let mut footer = row![].spacing(6).align_y(Alignment::Center);
    if let Some(note) = note {
        footer = footer.push(
            container(
                row![
                    icons::centered(Glyph::Pencil, 12.0, 9.0, muted_icon()),
                    text(note.trim())
                        .size(10)
                        .wrapping(iced::widget::text::Wrapping::None)
                        .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
                ]
                .spacing(3)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .clip(true),
        );
    } else {
        footer = footer.push(Space::new().width(Fill));
    }
    if let Some(latency_ms) = latency {
        footer = footer.push(
            row![
                icons::centered(Glyph::Activity, 12.0, 10.0, muted_icon()),
                text(format!("{latency_ms} ms"))
                    .size(10)
                    .font(fonts::body())
                    .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );
    }
    footer = footer
        .push(card_action_button(
            Glyph::Copy,
            localized(lang, "复制", "Copy"),
            Some(Message::CopyDeviceIp(device.ip.clone())),
        ))
        .push(card_action_button(
            Glyph::Terminal,
            localized(lang, "终端", "Terminal"),
            ssh_open.then(|| Message::ConnectShell(device.ip.clone())),
        ))
        .push(card_action_button(
            Glyph::ChevronRight,
            localized(lang, "详情", "Details"),
            Some(Message::SelectDevice(device.id.clone())),
        ));

    let content = column![top_row, banner_row, footer]
        .spacing(8)
        .width(Fill)
        .height(Length::Fixed(DEVICE_CARD_CONTENT_HEIGHT));

    let is_selected = app.selected_device_id.as_deref() == Some(device.id.as_str());
    container(content)
        .width(Fill)
        .height(Length::Fixed(DEVICE_CARD_HEIGHT))
        .padding(DEVICE_CARD_PADDING)
        .style(move |theme: &Theme| {
            let mut style = card_style(theme);
            style.border.radius = border::radius(DEVICE_CARD_RADIUS);
            style.border.color = if is_selected {
                colors::rgba(0x6C, 0x5C, 0xE7, 0.55)
            } else {
                hairline(theme)
            };
            style
        })
        .into()
}

fn status_chip<'a>(
    lang: AppLanguage,
    status: DeviceStatus,
    ssh_open: bool,
) -> Element<'a, Message> {
    let (label, dot, bg_light, bg_dark, text_light, text_dark) = match status {
        DeviceStatus::Ready => (
            localized(lang, "已验证", "Verified"),
            SUCCESS,
            colors::rgb(0xE9, 0xF9, 0xEF),
            colors::rgba(0x16, 0xA3, 0x4A, 0.16),
            colors::rgb(0x15, 0x80, 0x3D),
            colors::rgb(0x86, 0xEF, 0xAC),
        ),
        DeviceStatus::Denied | DeviceStatus::Error => (
            localized(lang, "验证失败", "Failed"),
            DANGER,
            colors::rgb(0xFD, 0xEC, 0xEC),
            colors::rgba(0xE5, 0x48, 0x4D, 0.16),
            colors::rgb(0xB4, 0x23, 0x18),
            colors::rgb(0xFC, 0xA5, 0xA5),
        ),
        DeviceStatus::Untested => {
            if ssh_open {
                (
                    localized(lang, "待验证", "Unverified"),
                    WARNING,
                    colors::rgb(0xFE, 0xF3, 0xE2),
                    colors::rgba(0xD9, 0x77, 0x06, 0.16),
                    colors::rgb(0x92, 0x40, 0x0E),
                    colors::rgb(0xFC, 0xD3, 0x4D),
                )
            } else {
                (
                    localized(lang, "无 SSH", "No SSH"),
                    colors::rgb(0x9C, 0xA3, 0xAF),
                    colors::rgb(0xF1, 0xEF, 0xF7),
                    colors::rgba(0xFF, 0xFF, 0xFF, 0.08),
                    colors::rgb(0x5B, 0x58, 0x72),
                    colors::rgb(0x9B, 0x97, 0xB8),
                )
            }
        }
    };

    container(
        row![
            container(Space::new().width(6.0).height(6.0)).style(move |_| {
                container::Style::default()
                    .background(dot)
                    .border(iced::Border {
                        color: iced::Color::TRANSPARENT,
                        width: 0.0,
                        radius: border::radius(999),
                    })
            }),
            text(label)
                .size(10)
                .font(fonts::semibold())
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |theme: &Theme| {
                    theme::solid_text(if is_dark(theme) {
                        text_dark
                    } else {
                        text_light
                    })
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([5, 9])
    .style(move |theme: &Theme| {
        container::Style::default()
            .background(if is_dark(theme) { bg_dark } else { bg_light })
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn port_chip<'a>(label: String) -> Element<'a, Message> {
    container(
        text(label)
            .size(10)
            .font(fonts::body())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    )
    .padding([1, 5])
    .style(move |theme: &Theme| {
        container::Style::default()
            .background(surface_soft(theme))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(5),
            })
    })
    .into()
}

fn credential_chip<'a>(label: String) -> Element<'a, Message> {
    container(
        text(label)
            .size(10)
            .font(fonts::body())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| {
                theme::solid_text(if is_dark(theme) {
                    colors::rgb(0x86, 0xEF, 0xAC)
                } else {
                    colors::rgb(0x15, 0x80, 0x3D)
                })
            }),
    )
    .padding([1, 6])
    .style(move |theme: &Theme| {
        container::Style::default()
            .background(colors::rgba(
                0x16,
                0xA3,
                0x4A,
                if is_dark(theme) { 0.16 } else { 0.09 },
            ))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(5),
            })
    })
    .into()
}

fn diff_badge<'a>(tag: ui::device_list::DeviceDiffTag, lang: AppLanguage) -> Element<'a, Message> {
    let (r, g, b) = match tag {
        ui::device_list::DeviceDiffTag::New => (0x16u8, 0xA3u8, 0x4Au8),
        ui::device_list::DeviceDiffTag::Changed => (0xD9u8, 0x77u8, 0x06u8),
    };
    let tone = colors::rgb(r, g, b);
    container(
        text(tag.label(lang))
            .size(9)
            .font(fonts::semibold())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([1, 5])
    .style(move |_| {
        container::Style::default()
            .background(colors::rgba(r, g, b, 0.12))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn device_diff_tag(app: &ShellApp, ip: &str) -> Option<ui::device_list::DeviceDiffTag> {
    let comparison = app.comparison.as_ref()?;
    if comparison.new_ips.contains(ip) {
        Some(ui::device_list::DeviceDiffTag::New)
    } else if comparison.changed_ips.contains(ip) {
        Some(ui::device_list::DeviceDiffTag::Changed)
    } else {
        None
    }
}

fn card_action_button<'a>(
    glyph: Glyph,
    label: &'static str,
    message: Option<Message>,
) -> Element<'a, Message> {
    let enabled = message.is_some();
    let tone = if enabled {
        colors::rgb(0x5B, 0x58, 0x72)
    } else {
        colors::rgb(0xC0, 0xBC, 0xD2)
    };
    button(
        row![
            icons::centered(glyph, 13.0, 10.0, tone),
            text(label)
                .size(10)
                .font(fonts::body())
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |theme: &Theme| {
                    if enabled {
                        theme::solid_text(text_muted(theme))
                    } else {
                        theme::solid_text(colors::rgba(0x9B, 0x97, 0xB8, 0.55))
                    }
                }),
        ]
        .spacing(3)
        .align_y(Alignment::Center),
    )
    .padding([5, 8])
    .style(move |theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(if hovered && enabled {
                accent_soft(theme)
            } else {
                surface_soft(theme)
            })),
            text_color: text_muted(theme),
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(8),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press_maybe(message)
    .into()
}

fn log_feed<'a>(app: &'a ShellApp) -> Element<'a, Message> {
    let lang = app.app_language;
    let count_label = match lang {
        AppLanguage::Chinese => format!("{} 条", app.run_logs.len()),
        AppLanguage::English => format!("{} entries", app.run_logs.len()),
    };
    let chevron = if app.log_panel_open {
        Glyph::ChevronDown
    } else {
        Glyph::ChevronUp
    };
    let header = row![
        icons::centered(Glyph::Terminal, 14.0, 12.0, ACCENT),
        text(localized(lang, "运行日志", "Run Log"))
            .font(fonts::semibold())
            .size(12)
            .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
        Space::new().width(Fill),
        text(count_label)
            .size(10)
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
        button(icons::centered(chevron, 18.0, 11.0, muted_icon()))
            .padding(2)
            .style(move |theme: &Theme, status| {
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
                        radius: border::radius(6),
                    },
                    shadow: iced::Shadow::default(),
                }
            })
            .on_press(Message::ToggleLogPanel),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);

    if !app.log_panel_open {
        return container(header)
            .width(Fill)
            .padding([10, 16])
            .style(card_style)
            .into();
    }

    let body: Element<'a, Message> = if app.run_logs.is_empty() {
        text(localized(
            lang,
            "暂无日志，开始扫描后会在这里实时记录",
            "No logs yet. Scan activity will appear here.",
        ))
        .size(11)
        .style(move |theme: &Theme| theme::solid_text(text_muted(theme)))
        .into()
    } else {
        let list =
            app.run_logs
                .iter()
                .rev()
                .fold(column!().spacing(3).width(Fill), |column, entry| {
                    let dot = match entry.tone {
                        super::super::state::RunLogTone::Info => colors::rgb(0xA9, 0xA4, 0xC4),
                        super::super::state::RunLogTone::Success => SUCCESS,
                        super::super::state::RunLogTone::Warning => WARNING,
                        super::super::state::RunLogTone::Error => DANGER,
                    };
                    let text_tone = match entry.tone {
                        super::super::state::RunLogTone::Info => None,
                        super::super::state::RunLogTone::Success => Some(SUCCESS),
                        super::super::state::RunLogTone::Warning => Some(WARNING),
                        super::super::state::RunLogTone::Error => Some(DANGER),
                    };
                    column.push(
                        row![
                            text(crate::workspace_data::format_time_hms(entry.time_ms))
                                .size(10)
                                .font(fonts::body())
                                .width(Length::Fixed(LOG_TIME_WIDTH))
                                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
                            container(Space::new().width(5.0).height(5.0)).style(move |_| {
                                container::Style::default()
                                    .background(dot)
                                    .border(iced::Border {
                                        color: iced::Color::TRANSPARENT,
                                        width: 0.0,
                                        radius: border::radius(999),
                                    })
                            }),
                            text(&entry.text)
                                .size(11)
                                .font(fonts::body())
                                .width(Fill)
                                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                                .style(move |theme: &Theme| {
                                    theme::solid_text(
                                        text_tone.unwrap_or_else(|| text_muted(theme)),
                                    )
                                }),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .width(Fill),
                    )
                });
        scrollable(list)
            .width(Fill)
            .height(Fill)
            .style(theme::styles::custom_scrollbar)
            .into()
    };

    container(
        column![header, Space::new().height(Length::Fixed(6.0)), body]
            .width(Fill)
            .height(Fill),
    )
    .width(Fill)
    .height(Length::Fixed(LOG_PANEL_HEIGHT))
    .padding([10, 16])
    .style(card_style)
    .into()
}

fn field_label<'a>(label: &'a str) -> Element<'a, Message> {
    container(
        text(label)
            .size(10)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    )
    .height(Length::Fixed(FIELD_LABEL_HEIGHT))
    .align_y(iced::alignment::Vertical::Center)
    .into()
}

fn field_input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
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

fn merged_input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    field_input_style(theme, text_input::Status::Active)
}

fn username_label(lang: AppLanguage) -> &'static str {
    match lang {
        AppLanguage::Chinese => "用户名（点箭头多选，也可手输）",
        AppLanguage::English => "Username (pick from arrow or type)",
    }
}

fn username_input_placeholder(lang: AppLanguage) -> &'static str {
    match lang {
        AppLanguage::Chinese => "root",
        AppLanguage::English => "root",
    }
}

fn password_label(lang: AppLanguage) -> &'static str {
    match lang {
        AppLanguage::Chinese => "密码（逗号分隔）",
        AppLanguage::English => "Password (comma-separated)",
    }
}

fn password_input_placeholder(lang: AppLanguage) -> &'static str {
    match lang {
        AppLanguage::Chinese => "password",
        AppLanguage::English => "password",
    }
}

fn localized(lang: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match lang {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}

#[allow(dead_code)]
fn _style_refs() {
    let _ = (
        style::ACCENT,
        surface_soft as fn(&Theme) -> iced::Color,
        white_spinner_tone,
    );
}
