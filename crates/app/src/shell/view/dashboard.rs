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
use super::header_status::result_header_status;
use super::toolbar;

const CARD_RADIUS: f32 = 14.0;
const SCAN_CARD_PADDING: f32 = 14.0;
const FIELD_LABEL_HEIGHT: f32 = 14.0;
const FIELD_LABEL_GAP: f32 = 4.0;
const FIELD_HEIGHT: f32 = 38.0;
const SCAN_ROW_GAP: f32 = 10.0;
const ADAPTER_FIELD_WIDTH: f32 = 200.0;
const PORTS_FIELD_WIDTH: f32 = 100.0;
const WORKERS_WIDTH: f32 = 150.0;
const VERIFY_BUTTON_WIDTH: f32 = 92.0;
const START_BUTTON_WIDTH: f32 = 132.0;
const PAGE_HEADER_HEIGHT: f32 = 30.0;
const METRICS_HEIGHT: f32 = 62.0;
const ROW_HEIGHT: f32 = 62.0;
const ROW_LATENCY_WIDTH: f32 = 54.0;
const ROW_STATUS_WIDTH: f32 = 92.0;
const ROW_ACTIONS_WIDTH: f32 = 88.0;
const LOG_CONSOLE_HEIGHT: f32 = 98.0;
const LOG_TIME_WIDTH: f32 = 58.0;

const EMERALD: iced::Color = colors::rgb(0x10, 0xB9, 0x81);
const EMERALD_LIGHT: iced::Color = colors::rgb(0x34, 0xD3, 0x99);

pub(super) fn body<'a>(
    app: &'a ShellApp,
    network_dropdown: Element<'a, Message>,
    credential_dropdown: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut content = column![].width(Fill).height(Fill);

    content = content.push(page_header(app));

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
        .push(Space::new().height(Length::Fixed(12.0)))
        .push(scan_bar_card(app, network_dropdown, credential_dropdown))
        .push(Space::new().height(Length::Fixed(12.0)))
        .push(metrics_strip(app))
        .push(Space::new().height(Length::Fixed(14.0)))
        .push(results_header(app))
        .push(Space::new().height(Length::Fixed(10.0)))
        .push(container(device_area(app)).width(Fill).height(Fill))
        .push(Space::new().height(Length::Fixed(12.0)))
        .push(log_console(app));

    content.into()
}

fn page_header(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    let subtitle = match lang {
        AppLanguage::Chinese => "发现局域网主机并验证 SSH 凭据",
        AppLanguage::English => "Discover LAN hosts and verify SSH credentials",
    };
    container(
        row![
            text(localized(lang, "扫描", "Scan"))
                .size(20)
                .font(fonts::semibold())
                .style(|theme: &Theme| theme::text_primary(theme)),
            text(subtitle)
                .size(11)
                .font(fonts::body())
                .style(|theme: &Theme| theme::text_muted(theme)),
        ]
        .spacing(10)
        .align_y(Alignment::End)
        .width(Fill),
    )
    .width(Fill)
    .height(Length::Fixed(PAGE_HEADER_HEIGHT))
    .align_y(iced::alignment::Vertical::Bottom)
    .padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: 4.0,
        left: 2.0,
    })
    .into()
}

fn scan_bar_card<'a>(
    app: &'a ShellApp,
    network_dropdown: Element<'a, Message>,
    credential_dropdown: Element<'a, Message>,
) -> Element<'a, Message> {
    let lang = app.app_language;
    let disabled = app.is_scanning || app.is_verifying || app.is_connecting;

    // Row 1: adapter / target subnet / ports / workers.
    let adapter_field = column![
        field_label(localized(lang, "网卡", "Adapter")),
        container(network_dropdown)
            .width(Fill)
            .height(Length::Fixed(FIELD_HEIGHT))
            .center_y(Length::Fixed(FIELD_HEIGHT)),
    ]
    .spacing(FIELD_LABEL_GAP)
    .width(Length::Fixed(ADAPTER_FIELD_WIDTH));

    let subnet_field = column![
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

    let row_one = row![adapter_field, subnet_field, ports_field, workers_field]
        .spacing(12)
        .align_y(Alignment::Start)
        .width(Fill);

    // Row 2: username / password / verify / start.
    let username_box = container(
        row![
            container(icons::centered(Glyph::KeyRound, 16.0, 12.0, muted_icon()))
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 10.0,
                }),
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

    let username_field = column![
        field_label(username_label(lang)),
        username_box,
    ]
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

    let verify_enabled = app.can_start_verify();
    let verify_label = if app.is_verifying {
        localized(lang, "验证中…", "Verifying")
    } else {
        localized(lang, "验证凭证", "Verify")
    };
    let verify_button = button(
        row![
            icons::centered(
                Glyph::Zap,
                14.0,
                12.0,
                if verify_enabled {
                    colors::rgb(0x47, 0x55, 0x69)
                } else {
                    colors::rgb(0xA0, 0xA8, 0xB5)
                }
            ),
            text(verify_label)
                .size(11)
                .font(fonts::semibold())
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |theme: &Theme| {
                    if verify_enabled {
                        theme::text_primary(theme)
                    } else {
                        theme::solid_text(colors::rgb(0xA0, 0xA8, 0xB5))
                    }
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(VERIFY_BUTTON_WIDTH))
    .height(Length::Fixed(FIELD_HEIGHT))
    .padding(0)
    .style(move |theme: &Theme, status| {
        secondary_button_style(theme, status, !verify_enabled)
    })
    .on_press_maybe(verify_enabled.then_some(Message::StartVerify));

    let scan_enabled = app.is_scanning
        || (!app.is_verifying && !app.is_connecting && !app.is_refreshing_networks);
    let scan_button = button(scan_button_content(app))
        .width(Length::Fixed(START_BUTTON_WIDTH))
        .height(Length::Fixed(FIELD_HEIGHT))
        .padding([0, 10])
        .style(move |theme: &Theme, status| {
            primary_button_style(theme, status, scan_enabled, app.is_scanning)
        })
        .on_press_maybe(scan_enabled.then_some(if app.is_scanning {
            Message::CancelScan
        } else {
            Message::StartScan
        }));

    let action_spacer = || Space::new().height(Length::Fixed(FIELD_LABEL_HEIGHT + FIELD_LABEL_GAP));
    let verify_col = column![action_spacer(), verify_button]
        .spacing(0)
        .width(Length::Shrink);
    let start_col = column![action_spacer(), scan_button]
        .spacing(0)
        .width(Length::Shrink);

    let row_two = row![username_field, password_field, verify_col, start_col]
        .spacing(12)
        .align_y(Alignment::Start)
        .width(Fill);

    let card = column![]
        .spacing(SCAN_ROW_GAP)
        .width(Fill)
        .push(row_one)
        .push(row_two);

    container(card)
        .width(Fill)
        .padding(SCAN_CARD_PADDING)
        .style(card_style)
        .into()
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
            .style(|_| theme::solid_text(colors::rgb(0x05, 0x96, 0x69))),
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
    let dark = is_dark(theme);
    let track = if dark {
        colors::rgb(0x24, 0x2E, 0x40)
    } else {
        colors::rgb(0xE4, 0xE9, 0xEF)
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                iced::Background::Color(EMERALD),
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
            background: iced::Background::Color(EMERALD),
            border_width: 3.0,
            border_color: colors::rgba(0x10, 0xB9, 0x81, 0.22),
        },
    }
}

fn white_spinner_tone(_theme: &Theme) -> iced::Color {
    iced::Color::WHITE
}

fn scan_button_content<'a>(app: &ShellApp) -> Element<'a, Message> {
    let lang = app.app_language;
    let white = iced::Color::WHITE;
    if app.is_scanning {
        row![
            icons::themed_rotating_refresh_centered(
                app.spinner_frame(),
                14.0,
                12.0,
                white_spinner_tone,
            ),
            text(localized(lang, "停止扫描", "Stop Scan"))
                .font(fonts::semibold())
                .size(12)
                .style(move |_| theme::solid_text(white)),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            icons::centered(Glyph::Zap, 14.0, 13.0, white),
            text(localized(lang, "开始扫描", "Start Scan"))
                .font(fonts::semibold())
                .size(12)
                .style(move |_| theme::solid_text(white)),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    }
}

fn metrics_strip(app: &ShellApp) -> Element<'_, Message> {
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

    let online_seg = metric_segment(
        localized(lang, "在线主机", "Online Hosts"),
        online.to_string(),
        localized(lang, "台", "devices"),
        Some((Glyph::Server, colors::rgb(0x38, 0xBD, 0xF8))),
    );
    let latency_seg = metric_segment(
        localized(lang, "平均延迟", "Average Latency"),
        avg_latency
            .map(|value| value.to_string())
            .unwrap_or_else(|| String::from("--")),
        "ms",
        Some((Glyph::Activity, EMERALD)),
    );
    let progress_seg = progress_segment(app);

    container(
        row![
            online_seg,
            vertical_divider(),
            latency_seg,
            vertical_divider(),
            progress_seg,
        ]
        .width(Fill)
        .height(Fill)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(Length::Fixed(METRICS_HEIGHT))
    .style(card_style)
    .into()
}

fn metric_segment<'a>(
    label: &'static str,
    value: String,
    unit: &'static str,
    icon: Option<(Glyph, iced::Color)>,
) -> Element<'a, Message> {
    let mut header = row![
        text(label)
            .size(11)
            .font(fonts::body())
            .style(|theme: &Theme| theme::text_muted(theme)),
        Space::new().width(Fill),
    ]
    .align_y(Alignment::Center)
    .width(Fill);
    if let Some((glyph, tone)) = icon {
        header = header.push(icons::centered(glyph, 14.0, 12.0, tone));
    }

    let content = column![
        header,
        row![
            text(value)
                .size(20)
                .font(fonts::semibold())
                .style(|theme: &Theme| theme::text_primary(theme)),
            text(unit)
                .size(11)
                .font(fonts::body())
                .style(|theme: &Theme| theme::text_muted(theme)),
        ]
        .spacing(5)
        .align_y(Alignment::End),
    ]
    .spacing(2)
    .width(Fill);

    container(content)
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            top: 9.0,
            right: 16.0,
            bottom: 9.0,
            left: 16.0,
        })
        .into()
}

fn progress_segment<'a>(app: &'a ShellApp) -> Element<'a, Message> {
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
                .style(|theme: &Theme| theme::text_muted(theme)),
            Space::new().width(Fill),
            text(count_label)
                .size(11)
                .font(fonts::body())
                .style(|theme: &Theme| theme::text_muted(theme)),
        ]
        .align_y(Alignment::Center)
        .width(Fill),
        scan_progress_bar(fraction),
        row![
            text(percent_label)
                .size(11)
                .font(fonts::semibold())
                .style(|_| theme::solid_text(colors::rgb(0x05, 0x96, 0x69))),
            Space::new().width(Fill),
            text(elapsed_label)
                .size(11)
                .font(fonts::body())
                .style(|theme: &Theme| theme::text_muted(theme)),
        ]
        .align_y(Alignment::Center)
        .width(Fill),
    ]
    .spacing(5)
    .width(Fill);

    container(content)
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            top: 9.0,
            right: 16.0,
            bottom: 9.0,
            left: 16.0,
        })
        .into()
}

fn vertical_divider<'a>() -> Element<'a, Message> {
    container(Space::new().width(1.0).height(Fill)).style(|theme: &Theme| {
        container::Style::default().background(hairline(theme))
    })
    .into()
}

fn horizontal_divider<'a>() -> Element<'a, Message> {
    container(Space::new().width(Fill).height(1.0))
        .style(|theme: &Theme| container::Style::default().background(hairline(theme)))
        .into()
}

fn scan_progress_bar<'a>(fraction: f32) -> Element<'a, Message> {
    let fraction = fraction.clamp(0.0, 1.0);
    let gradient = iced::gradient::Linear::new(0.0_f32)
        .add_stop(0.0, colors::rgb(0x10, 0xB9, 0x81))
        .add_stop(1.0, colors::rgb(0x22, 0xD3, 0xEE));
    progress_bar(0.0..=1.0, fraction)
        .girth(5)
        .style(move |theme: &Theme| progress_bar::Style {
            background: iced::Background::Color(if is_dark(theme) {
                colors::rgb(0x24, 0x2E, 0x40)
            } else {
                colors::rgb(0xE8, 0xEC, 0xF1)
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
            .style(|theme: &Theme| theme::text_primary(theme)),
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
            .style(|theme: &Theme| theme::text_muted(theme)),
    )
    .padding([2, 8])
    .style(|theme: &Theme| {
        container::Style::default()
            .background(if is_dark(theme) {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
            } else {
                colors::rgb(0xE8, 0xEB, 0xEF)
            })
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
    let tone = if has_diff {
        colors::rgb(0x25, 0x63, 0xEB)
    } else {
        colors::rgb(0x05, 0x96, 0x69)
    };
    Some(
        container(
            text(summary)
                .size(11)
                .font(fonts::body())
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |_| theme::solid_text(tone)),
        )
        .padding([3, 8])
        .style(move |theme: &Theme| {
            let (r, g, b) = if has_diff {
                (0x25u8, 0x63u8, 0xEBu8)
            } else {
                (0x05u8, 0x96u8, 0x69u8)
            };
            container::Style::default()
                .background(colors::rgba(r, g, b, if is_dark(theme) { 0.16 } else { 0.08 }))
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
        return device_list_card(app);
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

fn device_list_card(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    let mut rows = column![].width(Fill);
    for (index, device) in app.devices.iter().enumerate() {
        if index > 0 {
            rows = rows.push(horizontal_divider());
        }
        rows = rows.push(device_row(app, device));
    }

    let header = container(
        row![
            Space::new().width(Length::Fixed(53.0)),
            text(localized(lang, "主机 / SSH 服务", "HOST / SSH SERVICE"))
                .size(10)
                .font(fonts::semibold())
                .style(|theme: &Theme| theme::text_muted(theme))
                .width(Fill),
            text(localized(lang, "延迟", "LATENCY"))
                .size(10)
                .font(fonts::semibold())
                .style(|theme: &Theme| theme::text_muted(theme))
                .width(Length::Fixed(ROW_LATENCY_WIDTH))
                .align_x(Alignment::End),
            Space::new().width(10.0),
            text(localized(lang, "状态", "STATUS"))
                .size(10)
                .font(fonts::semibold())
                .style(|theme: &Theme| theme::text_muted(theme))
                .width(Length::Fixed(ROW_STATUS_WIDTH))
                .align_x(Alignment::Center),
            Space::new().width(Length::Fixed(ROW_ACTIONS_WIDTH + 10.0)),
        ]
        .align_y(Alignment::Center)
        .width(Fill)
        .height(Length::Fixed(28.0)),
    )
    .padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 14.0,
    })
    .width(Fill);

    container(
        column![
            header,
            horizontal_divider(),
            scrollable(rows)
                .width(Fill)
                .height(Fill)
                .style(theme::styles::custom_scrollbar),
        ]
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(card_style)
    .clip(true)
    .into()
}

fn device_row<'a>(app: &'a ShellApp, device: &'a Device) -> Element<'a, Message> {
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
    let stripe_color = match device.status {
        DeviceStatus::Ready => colors::rgb(0x10, 0xB9, 0x81),
        DeviceStatus::Denied | DeviceStatus::Error => colors::rgb(0xEF, 0x44, 0x44),
        DeviceStatus::Untested => {
            if ssh_open {
                colors::rgb(0xF5, 0x9E, 0x0B)
            } else {
                colors::rgb(0xCB, 0xD5, 0xE1)
            }
        }
    };
    let icon_color = if failed {
        colors::rgb(0xEF, 0x44, 0x44)
    } else if ssh_open {
        colors::rgb(0x2E, 0x90, 0xF5)
    } else {
        colors::rgb(0x9C, 0xA3, 0xAF)
    };
    let icon_tint = if failed {
        colors::rgba(0xEF, 0x44, 0x44, 0.10)
    } else if ssh_open {
        colors::rgba(0x2E, 0x90, 0xF5, 0.10)
    } else {
        colors::rgba(0x9C, 0xA3, 0xAF, 0.12)
    };

    let stripe = container(Space::new().width(3.0).height(30.0)).style(move |_| {
        container::Style::default()
            .background(stripe_color)
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(999),
            })
    });

    let icon_box = container(icons::centered(Glyph::Terminal, 30.0, 14.0, icon_color))
        .width(30.0)
        .height(30.0)
        .style(move |_| {
            container::Style::default()
                .background(icon_tint)
                .border(iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(8),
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

    let mut title_line = row![
        text(&device.ip)
            .size(13)
            .font(fonts::semibold())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(|theme: &Theme| theme::text_primary(theme)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if let Some(port) = port {
        title_line = title_line.push(port_chip(format!(":{port}")));
    }
    if !name_text.is_empty() {
        title_line = title_line.push(
            text(name_text)
                .size(11)
                .wrapping(iced::widget::text::Wrapping::None)
                .style(|theme: &Theme| theme::text_muted(theme)),
        );
    }
    if let Some(tag) = diff {
        title_line = title_line.push(diff_badge(tag, lang));
    }
    if device.status == DeviceStatus::Ready {
        if let Some(pair) = credential {
            let label = match pair.password.as_deref().filter(|value| !value.trim().is_empty()) {
                Some(password) => format!("{} / {}", pair.username, password),
                None => pair.username.clone(),
            };
            title_line = title_line.push(credential_chip(label));
        }
    }

    let mut subtitle_line = row![].spacing(10).align_y(Alignment::Center);
    let banner_text = banner
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.trim().to_owned())
        .unwrap_or_else(|| localized(lang, "未获取到 SSH Banner", "No SSH banner captured").to_owned());
    subtitle_line = subtitle_line.push(
        text(banner_text)
            .size(11)
            .font(fonts::body())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(|theme: &Theme| theme::text_muted(theme)),
    );
    if let Some(note) = note {
        subtitle_line = subtitle_line.push(
            row![
                icons::centered(Glyph::Pencil, 12.0, 9.0, colors::rgb(0x94, 0xA3, 0xB8)),
                text(note.trim())
                    .size(10)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .style(|theme: &Theme| theme::text_muted(theme)),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );
    }
    let subtitle_line: Element<'a, Message> = container(subtitle_line)
        .width(Fill)
        .clip(true)
        .into();

    let info = column![title_line, subtitle_line]
        .spacing(3)
        .width(Fill);

    let latency_cell: Element<'a, Message> = container(
        text(
            latency
                .map(|value| format!("{value} ms"))
                .unwrap_or_else(|| String::from("--")),
        )
        .size(11)
        .font(fonts::body())
        .wrapping(iced::widget::text::Wrapping::None)
        .style(|theme: &Theme| theme::text_muted(theme)),
    )
    .width(Length::Fixed(ROW_LATENCY_WIDTH))
    .align_x(Alignment::End)
    .into();

    let status_cell: Element<'a, Message> = container(status_chip(lang, device.status, ssh_open))
        .width(Length::Fixed(ROW_STATUS_WIDTH))
        .center_x(Length::Fixed(ROW_STATUS_WIDTH))
        .into();

    let clickable = button(
        row![stripe, icon_box, info, latency_cell, status_cell]
            .spacing(10)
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
        left: 14.0,
    })
    .style(row_button_style)
    .on_press(Message::SelectDevice(device.id.clone()));

    let actions = container(
        row![
            row_action_button(
                Glyph::Copy,
                localized(lang, "复制 IP", "Copy IP"),
                Some(Message::CopyDeviceIp(device.ip.clone())),
            ),
            row_action_button(
                Glyph::Terminal,
                localized(lang, "打开终端", "Open Terminal"),
                ssh_open.then(|| Message::ConnectShell(device.ip.clone())),
            ),
            row_action_button(
                Glyph::ChevronRight,
                localized(lang, "查看详情", "View Details"),
                Some(Message::SelectDevice(device.id.clone())),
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

    row![clickable, actions]
        .width(Fill)
        .height(Length::Fixed(ROW_HEIGHT))
        .align_y(Alignment::Center)
        .into()
}

fn status_chip<'a>(
    lang: AppLanguage,
    status: DeviceStatus,
    ssh_open: bool,
) -> Element<'a, Message> {
    let (label, dot, bg_light, bg_dark, border_light, text_light, text_dark): (
        &'static str,
        iced::Color,
        iced::Color,
        iced::Color,
        iced::Color,
        iced::Color,
        iced::Color,
    ) = match status {
        DeviceStatus::Ready => (
            localized(lang, "已验证", "Verified"),
            colors::rgb(0x10, 0xB9, 0x81),
            colors::rgb(0xEC, 0xFD, 0xF5),
            colors::rgba(0x10, 0xB9, 0x81, 0.16),
            colors::rgb(0xBB, 0xF7, 0xD9),
            colors::rgb(0x04, 0x78, 0x57),
            colors::rgb(0x6E, 0xE7, 0xB7),
        ),
        DeviceStatus::Denied | DeviceStatus::Error => (
            localized(lang, "验证失败", "Failed"),
            colors::rgb(0xEF, 0x44, 0x44),
            colors::rgb(0xFE, 0xF2, 0xF2),
            colors::rgba(0xEF, 0x44, 0x44, 0.14),
            colors::rgb(0xFE, 0xCA, 0xCA),
            colors::rgb(0xB9, 0x1C, 0x1C),
            colors::rgb(0xFC, 0xA5, 0xA5),
        ),
        DeviceStatus::Untested => {
            if ssh_open {
                (
                    localized(lang, "待验证", "Unverified"),
                    colors::rgb(0xF5, 0x9E, 0x0B),
                    colors::rgb(0xFF, 0xFB, 0xEB),
                    colors::rgba(0xF5, 0x9E, 0x0B, 0.14),
                    colors::rgb(0xFD, 0xE6, 0x8A),
                    colors::rgb(0x92, 0x40, 0x0E),
                    colors::rgb(0xFC, 0xD3, 0x4D),
                )
            } else {
                (
                    localized(lang, "无 SSH", "No SSH"),
                    colors::rgb(0x94, 0xA3, 0xB8),
                    colors::rgb(0xF1, 0xF5, 0xF9),
                    colors::rgba(0x94, 0xA3, 0xB8, 0.14),
                    colors::rgb(0xE2, 0xE8, 0xF0),
                    colors::rgb(0x47, 0x55, 0x69),
                    colors::rgb(0x94, 0xA3, 0xB8),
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
                    theme::solid_text(if is_dark(theme) { text_dark } else { text_light })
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
                color: if is_dark(theme) {
                    colors::rgba(0xFF, 0xFF, 0xFF, 0.10)
                } else {
                    border_light
                },
                width: 1.0,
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
            .style(|theme: &Theme| theme::text_muted(theme)),
    )
    .padding([1, 5])
    .style(|theme: &Theme| {
        container::Style::default()
            .background(if is_dark(theme) {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.07)
            } else {
                colors::rgb(0xF1, 0xF4, 0xF7)
            })
            .border(iced::Border {
                color: if is_dark(theme) {
                    colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
                } else {
                    colors::rgb(0xE2, 0xE7, 0xEE)
                },
                width: 1.0,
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
            .style(|theme: &Theme| {
                theme::solid_text(if is_dark(theme) {
                    colors::rgb(0x6E, 0xE7, 0xB7)
                } else {
                    colors::rgb(0x04, 0x78, 0x57)
                })
            }),
    )
    .padding([1, 6])
    .style(|theme: &Theme| {
        container::Style::default()
            .background(colors::rgba(0x10, 0xB9, 0x81, if is_dark(theme) { 0.16 } else { 0.09 }))
            .border(iced::Border {
                color: colors::rgba(0x10, 0xB9, 0x81, 0.24),
                width: 1.0,
                radius: border::radius(5),
            })
    })
    .into()
}

fn diff_badge<'a>(tag: ui::device_list::DeviceDiffTag, lang: AppLanguage) -> Element<'a, Message> {
    let (r, g, b) = match tag {
        ui::device_list::DeviceDiffTag::New => (0x10u8, 0xB9u8, 0x81u8),
        ui::device_list::DeviceDiffTag::Changed => (0xF5u8, 0x9Eu8, 0x0Bu8),
    };
    let tone = colors::rgb(r, g, b);
    container(
        text(tag.label(lang))
            .size(10)
            .font(fonts::semibold())
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([1, 5])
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

fn row_action_button<'a>(
    glyph: Glyph,
    tip: &'a str,
    message: Option<Message>,
) -> Element<'a, Message> {
    let enabled = message.is_some();
    let tone = if enabled {
        colors::rgb(0x64, 0x74, 0x8B)
    } else {
        colors::rgb(0xC3, 0xCB, 0xD6)
    };
    let content: Element<'a, Message> = button(icons::centered(glyph, 28.0, 14.0, tone))
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .padding(0)
        .style(move |theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let dark = is_dark(theme);
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(
                    if hovered && enabled {
                        if dark {
                            colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
                        } else {
                            colors::rgb(0xEE, 0xF1, 0xF5)
                        }
                    } else {
                        iced::Color::TRANSPARENT
                    },
                )),
                text_color: tone,
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::radius(7),
                },
                shadow: iced::Shadow::default(),
            }
        })
        .on_press_maybe(message)
        .into();

    tooltip(
        content,
        container(
            text(tip)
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
                    radius: border::radius(7),
                })
        }),
        tooltip::Position::Top,
    )
    .gap(6)
    .into()
}

fn log_console<'a>(app: &'a ShellApp) -> Element<'a, Message> {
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
        icons::centered(Glyph::Terminal, 14.0, 12.0, EMERALD_LIGHT),
        text(localized(lang, "运行日志", "Run Log"))
            .font(fonts::semibold())
            .size(11)
            .style(|_| theme::solid_text(colors::rgb(0xE2, 0xE8, 0xF0))),
        Space::new().width(Fill),
        text(count_label)
            .size(10)
            .style(|_| theme::solid_text(colors::rgb(0x64, 0x74, 0x8B))),
        button(icons::centered(chevron, 18.0, 11.0, colors::rgb(0x94, 0xA3, 0xB8)))
            .padding(2)
            .style(|_theme: &Theme, status| {
                let hovered =
                    matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    snap: false,
                    background: Some(iced::Background::Color(if hovered {
                        colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
                    } else {
                        iced::Color::TRANSPARENT
                    })),
                    text_color: colors::rgb(0x94, 0xA3, 0xB8),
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

    let console_style = |theme: &Theme| container::Style {
        background: Some(iced::Background::Color(if is_dark(theme) {
            colors::rgb(0x07, 0x0B, 0x12)
        } else {
            colors::rgb(0x0B, 0x12, 0x20)
        })),
        border: iced::Border {
            color: colors::rgba(0xFF, 0xFF, 0xFF, 0.07),
            width: 1.0,
            radius: border::radius(12),
        },
        ..container::Style::default()
    };

    if !app.log_panel_open {
        return container(header)
            .width(Fill)
            .padding([9, 14])
            .style(console_style)
            .into();
    }

    let body: Element<'a, Message> = if app.run_logs.is_empty() {
        text(localized(
            lang,
            "暂无日志，开始扫描后会在这里实时记录",
            "No logs yet. Scan activity will appear here.",
        ))
        .size(11)
        .style(|_| theme::solid_text(colors::rgb(0x64, 0x74, 0x8B)))
        .into()
    } else {
        let list = app
            .run_logs
            .iter()
            .rev()
            .fold(column!().spacing(2).width(Fill), |column, entry| {
                let tone = match entry.tone {
                    super::super::state::RunLogTone::Info => colors::rgb(0x94, 0xA3, 0xB8),
                    super::super::state::RunLogTone::Success => colors::rgb(0x34, 0xD3, 0x99),
                    super::super::state::RunLogTone::Warning => colors::rgb(0xFB, 0xBF, 0x24),
                    super::super::state::RunLogTone::Error => colors::rgb(0xF8, 0x71, 0x71),
                };
                column.push(
                    row![
                        text(crate::workspace_data::format_time_hms(entry.time_ms))
                            .size(10)
                            .font(fonts::body())
                            .width(Length::Fixed(LOG_TIME_WIDTH))
                            .style(|_| theme::solid_text(colors::rgb(0x64, 0x74, 0x8B))),
                        text(&entry.text)
                            .size(11)
                            .font(fonts::body())
                            .width(Fill)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                            .style(move |_| theme::solid_text(tone)),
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
    .height(Length::Fixed(LOG_CONSOLE_HEIGHT))
    .padding([9, 14])
    .style(console_style)
    .into()
}

fn field_label<'a>(label: &'a str) -> Element<'a, Message> {
    container(
        text(label)
            .size(10)
            .font(fonts::semibold())
            .style(|theme: &Theme| theme::text_muted(theme)),
    )
    .height(Length::Fixed(FIELD_LABEL_HEIGHT))
    .align_y(iced::alignment::Vertical::Center)
    .into()
}

fn card_style(theme: &Theme) -> container::Style {
    let dark = is_dark(theme);
    container::Style::default()
        .background(if dark {
            colors::rgb(0x11, 0x18, 0x27)
        } else {
            colors::rgb(0xFF, 0xFF, 0xFF)
        })
        .border(iced::Border {
            color: hairline(theme),
            width: 1.0,
            radius: border::radius(CARD_RADIUS),
        })
        .shadow(iced::Shadow {
            color: if dark {
                colors::rgba(0, 0, 0, 0.32)
            } else {
                colors::rgba(0x0F, 0x17, 0x2A, 0.03)
            },
            offset: iced::Vector::new(0.0, 2.0),
            blur_radius: 10.0,
        })
}

fn hairline(theme: &Theme) -> iced::Color {
    if is_dark(theme) {
        colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
    } else {
        colors::rgb(0xE3, 0xE7, 0xED)
    }
}

fn field_box_style(theme: &Theme) -> container::Style {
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
}

fn field_input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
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
        value: if is_dark(theme) {
            palette.text
        } else {
            colors::rgb(0x0F, 0x17, 0x2A)
        },
        selection: colors::rgba(0x10, 0xB9, 0x81, 0.18),
    }
}

fn merged_input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    field_input_style(theme, text_input::Status::Active)
}

fn secondary_button_style(theme: &Theme, status: button::Status, disabled: bool) -> button::Style {
    let dark = is_dark(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let (background, border_color) = if disabled {
        (
            if dark {
                colors::rgb(0x12, 0x19, 0x26)
            } else {
                colors::rgb(0xF6, 0xF8, 0xFA)
            },
            if dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.06)
            } else {
                colors::rgb(0xEA, 0xEE, 0xF3)
            },
        )
    } else if hovered {
        (
            if dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.08)
            } else {
                colors::rgb(0xF3, 0xF6, 0xF9)
            },
            if dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.16)
            } else {
                colors::rgb(0xCF, 0xD8, 0xE3)
            },
        )
    } else {
        (
            if dark {
                colors::rgb(0x0D, 0x13, 0x20)
            } else {
                colors::rgb(0xFF, 0xFF, 0xFF)
            },
            if dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.10)
            } else {
                colors::rgb(0xDF, 0xE4, 0xEB)
            },
        )
    };
    button::Style {
        snap: false,
        background: Some(iced::Background::Color(background)),
        text_color: if dark {
            colors::rgb(0xE6, 0xEA, 0xF2)
        } else {
            colors::rgb(0x1E, 0x29, 0x3B)
        },
        border: iced::Border {
            color: border_color,
            width: 1.0,
            radius: border::radius(10),
        },
        shadow: iced::Shadow::default(),
    }
}

fn primary_button_style(
    theme: &Theme,
    status: button::Status,
    enabled: bool,
    is_scanning: bool,
) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let (start_color, end_color) = if !enabled {
        (
            colors::rgb(0xA7, 0xB4, 0xC4),
            colors::rgb(0xB6, 0xC2, 0xD0),
        )
    } else if is_scanning {
        (
            colors::rgb(0xB4, 0x53, 0x09),
            colors::rgb(0xD9, 0x77, 0x06),
        )
    } else if hovered {
        (
            colors::rgb(0x05, 0x96, 0x69),
            colors::rgb(0x0E, 0xA5, 0x77),
        )
    } else {
        (
            colors::rgb(0x10, 0xB9, 0x81),
            colors::rgb(0x05, 0x96, 0x69),
        )
    };
    let gradient = iced::gradient::Linear::new(0.0_f32)
        .add_stop(0.0, start_color)
        .add_stop(1.0, end_color);
    let _ = theme;
    button::Style {
        snap: false,
        background: Some(iced::Background::Gradient(iced::Gradient::Linear(
            gradient,
        ))),
        text_color: iced::Color::WHITE,
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(10),
        },
        shadow: iced::Shadow {
            color: colors::rgba(0x10, 0xB9, 0x81, 0.28),
            offset: iced::Vector::new(0.0, 3.0),
            blur_radius: 10.0,
        },
    }
}

fn row_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let dark = is_dark(theme);
    button::Style {
        snap: false,
        background: Some(iced::Background::Color(if hovered {
            if dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.04)
            } else {
                colors::rgb(0xF8, 0xFA, 0xFC)
            }
        } else {
            iced::Color::TRANSPARENT
        })),
        text_color: colors::palette(theme).text,
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(0),
        },
        shadow: iced::Shadow::default(),
    }
}

fn muted_icon() -> iced::Color {
    colors::rgb(0x94, 0xA3, 0xB8)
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

fn is_dark(theme: &Theme) -> bool {
    colors::palette(theme).card == colors::DARK.card
}
