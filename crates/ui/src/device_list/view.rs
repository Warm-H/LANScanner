use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Fill, Length, Theme, border};
use ssh_core::scanner::{Device, DeviceStatus, DeviceType, SshPortProbeStatus};

use crate::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

const DEVICE_ROW_HORIZONTAL_PADDING: f32 = 12.0;
const DEVICE_ROW_VERTICAL_PADDING: f32 = 10.0;

/// Badge describing how a device differs from the previous scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceDiffTag {
    New,
    Changed,
}

impl DeviceDiffTag {
    pub fn label(self, app_language: AppLanguage) -> &'static str {
        match (self, app_language) {
            (Self::New, AppLanguage::Chinese) => "新增",
            (Self::New, AppLanguage::English) => "New",
            (Self::Changed, AppLanguage::Chinese) => "有变化",
            (Self::Changed, AppLanguage::English) => "Changed",
        }
    }
}

/// Extra per-row information rendered next to the device name/IP.
#[derive(Debug, Clone)]
pub struct DeviceRowMeta {
    pub ssh_port_status: SshPortProbeStatus,
    pub note: Option<String>,
    pub diff: Option<DeviceDiffTag>,
    /// Open SSH port and measured latency in milliseconds.
    pub probe: Option<(u16, u32)>,
}

impl Default for DeviceRowMeta {
    fn default() -> Self {
        Self {
            ssh_port_status: SshPortProbeStatus::Unchecked,
            note: None,
            diff: None,
            probe: None,
        }
    }
}

pub enum PlaceholderState {
    Idle,
    RefreshingNetworks {
        spinner_frame: &'static str,
    },
    Scanning {
        spinner_frame: &'static str,
        progress: Option<(usize, usize)>,
    },
    /// The scan finished but the subnet reported no online hosts at all.
    EmptySubnet,
    /// Online devices exist but none match the current search query.
    NoSearchResults {
        query: String,
    },
    /// Online devices exist but none have an open SSH port.
    NoSshDevices {
        online: usize,
    },
    /// Results are hidden by the active filter (e.g. SSH filter with no hosts).
    NoMatches,
}

pub fn view<'a, Message>(
    devices: &'a [Device],
    selected_device_id: Option<&'a str>,
    app_language: AppLanguage,
    meta: impl Fn(&Device) -> DeviceRowMeta + Copy + 'a,
    on_select: impl Fn(String) -> Message + Copy + 'a,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    if devices.is_empty() {
        return placeholder(PlaceholderState::NoMatches, app_language);
    }

    let items = devices.iter().fold(
        column!().spacing(4).padding([12.0, 12.0]),
        |column, device| {
            let is_selected = selected_device_id == Some(device.id.as_str());
            let select_message = on_select(device.id.clone());
            let row_meta = meta(device);
            let item = button(device_row(device, row_meta, is_selected, app_language))
                .width(Fill)
                .padding([DEVICE_ROW_VERTICAL_PADDING, DEVICE_ROW_HORIZONTAL_PADDING])
                .style(move |theme: &Theme, status| device_row_style(theme, status, is_selected))
                .on_press(select_message);

            column.push(item)
        },
    );

    scrollable(items)
        .width(Fill)
        .height(Fill)
        .style(theme::styles::custom_scrollbar)
        .into()
}

fn device_row<'a, Message: 'a>(
    device: &'a Device,
    meta: DeviceRowMeta,
    is_selected: bool,
    app_language: AppLanguage,
) -> Element<'a, Message> {
    let name_container = container(
        text(&device.name)
            .font(fonts::semibold())
            .size(14)
            .line_height(1.2)
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| {
                let palette = colors::palette(theme);
                let is_dark = palette.card == colors::DARK.card;

                if is_selected {
                    if is_dark {
                        theme::solid_text(colors::rgb(0xBF, 0xDB, 0xFE))
                    } else {
                        theme::solid_text(palette.primary)
                    }
                } else {
                    theme::text_primary(theme)
                }
            }),
    )
    .width(Fill)
    .clip(true);

    let name_row = row![
        name_container,
        meta.diff
            .map(|tag| diff_tag(tag, app_language))
            .unwrap_or_else(|| container(text("")).width(0).into()),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut detail_row = row![
        ip_selection_affordance(&device.ip, is_selected),
        ssh_port_pill(
            meta.ssh_port_status,
            meta.probe.map(|(port, _)| port),
            app_language,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if let Some((_, latency_ms)) = meta
        .probe
        .filter(|_| meta.ssh_port_status == SshPortProbeStatus::Open)
    {
        detail_row = detail_row.push(latency_pill(latency_ms));
    }

    let mut details = column![name_row, detail_row].spacing(5).width(Fill);

    if let Some(note) = meta.note.filter(|note| !note.trim().is_empty()) {
        details = details.push(note_line(note, app_language));
    }

    row![
        device_icon(device.device_type, is_selected),
        details,
        status_badge(device.status, app_language),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn note_line<'a, Message: 'a>(note: String, app_language: AppLanguage) -> Element<'a, Message> {
    let note = note.trim().to_owned();
    let label = match app_language {
        AppLanguage::Chinese => format!("备注：{note}"),
        AppLanguage::English => format!("Note: {note}"),
    };
    let muted = colors::rgb(0x8A, 0x93, 0xA1);
    container(
        row![
            icons::centered(Glyph::Pencil, 14.0, 10.0, muted),
            text(label)
                .size(11)
                .wrapping(iced::widget::text::Wrapping::None)
                .style(|theme: &Theme| theme::text_muted(theme)),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .clip(true)
    .into()
}

fn diff_tag<'a, Message: 'a>(
    tag: DeviceDiffTag,
    app_language: AppLanguage,
) -> Element<'a, Message> {
    let (r, g, b) = match tag {
        DeviceDiffTag::New => (0x16u8, 0xA3u8, 0x4Au8),
        DeviceDiffTag::Changed => (0xD9u8, 0x77u8, 0x06u8),
    };
    let tone = colors::rgb(r, g, b);
    let label = tag.label(app_language);
    container(
        text(label)
            .font(fonts::semibold())
            .size(10)
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([2, 6])
    .style(move |_theme: &Theme| {
        container::Style::default()
            .background(colors::rgba(r, g, b, 0.12))
            .border(iced::Border {
                color: colors::rgba(r, g, b, 0.34),
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn latency_pill<'a, Message: 'a>(latency_ms: u32) -> Element<'a, Message> {
    container(
        text(format!("{latency_ms} ms"))
            .font(fonts::body())
            .size(10)
            .wrapping(iced::widget::text::Wrapping::None)
            .style(|theme: &Theme| theme::text_muted(theme)),
    )
    .padding([3, 7])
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

fn ssh_port_pill<'a, Message: 'a>(
    status: SshPortProbeStatus,
    open_port: Option<u16>,
    app_language: AppLanguage,
) -> Element<'a, Message> {
    let (label, tone) = match status {
        SshPortProbeStatus::Open => (
            format!("SSH {}", open_port.unwrap_or(22)),
            colors::rgb(0x16, 0xA3, 0x4A),
        ),
        SshPortProbeStatus::Closed => (
            match app_language {
                AppLanguage::Chinese => String::from("无 SSH"),
                AppLanguage::English => String::from("No SSH"),
            },
            colors::rgb(0x8A, 0x93, 0xA1),
        ),
        SshPortProbeStatus::Unchecked => (String::from("SSH ?"), colors::rgb(0x8A, 0x93, 0xA1)),
    };

    container(
        text(label)
            .font(fonts::body())
            .size(10)
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |_| theme::solid_text(tone)),
    )
    .padding([3, 7])
    .style(move |theme: &Theme| {
        let palette = colors::palette(theme);
        let is_dark = palette.card == colors::DARK.card;
        let (r, g, b, alpha) = match status {
            SshPortProbeStatus::Open => (0x16u8, 0xA3u8, 0x4Au8, 0.09),
            _ => (0x8Au8, 0x93u8, 0xA1u8, if is_dark { 0.14 } else { 0.10 }),
        };
        container::Style::default()
            .background(colors::rgba(r, g, b, alpha))
            .border(iced::Border {
                color: colors::rgba(r, g, b, 0.26),
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

fn device_row_style(theme: &Theme, status: button::Status, is_selected: bool) -> button::Style {
    let palette = colors::palette(theme);
    let is_dark = palette.card == colors::DARK.card;

    let background = if is_selected {
        if is_dark {
            colors::DARK_SELECTION
        } else {
            colors::LIGHT_SELECTION
        }
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => {
                if is_dark {
                    colors::DARK_ROW_HOVER
                } else {
                    colors::LIGHT_ROW_HOVER
                }
            }
            _ => iced::Color::TRANSPARENT,
        }
    };

    button::Style {
        snap: false,
        background: Some(iced::Background::Color(background)),
        text_color: palette.text,
        border: iced::Border {
            color: if is_selected {
                if is_dark {
                    colors::rgba(0x3B, 0x82, 0xF6, 0.4)
                } else {
                    colors::rgba(0x3B, 0x82, 0xF6, 0.2)
                }
            } else {
                iced::Color::TRANSPARENT
            },
            width: if is_selected { 1.0 } else { 0.0 },
            radius: border::radius(12),
        },
        shadow: iced::Shadow::default(),
    }
}

fn ip_selection_affordance<'a, Message>(ip: &'a str, selected: bool) -> Element<'a, Message>
where
    Message: 'a,
{
    container(
        text(format!("IP: {ip}"))
            .size(11)
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| {
                let palette = colors::palette(theme);
                if selected {
                    if palette.card == colors::DARK.card {
                        theme::solid_text(colors::rgb(0xBF, 0xDB, 0xFE))
                    } else {
                        theme::solid_text(colors::rgb(0x1D, 0x4E, 0x89))
                    }
                } else {
                    theme::text_muted(theme)
                }
            }),
    )
    .padding([3.0, 8.0])
    .style(move |theme: &Theme| {
        let palette = colors::palette(theme);
        let is_dark = palette.card == colors::DARK.card;
        let (background, border_color) = if selected {
            (
                colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.24 } else { 0.16 }),
                colors::rgba(0x3B, 0x82, 0xF6, if is_dark { 0.46 } else { 0.30 }),
            )
        } else {
            (palette.input, palette.border)
        };

        container::Style::default()
            .background(background)
            .border(iced::Border {
                color: border_color,
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

pub fn placeholder<'a, Message>(
    state: PlaceholderState,
    app_language: AppLanguage,
) -> Element<'a, Message>
where
    Message: 'a,
{
    container(empty_state_panel(state, app_language))
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .padding(18)
        .into()
}

fn empty_state_panel<'a, Message: 'a>(
    state: PlaceholderState,
    app_language: AppLanguage,
) -> Element<'a, Message> {
    let (visual, chip_label, accent, title, description) = match state {
        PlaceholderState::Idle => (
            PlaceholderVisual::Glyph(Glyph::Radar),
            localized(app_language, "等待开始", "Ready To Scan"),
            colors::rgb(0x6B, 0x72, 0x80),
            localized_string(app_language, "尚未进行扫描", "No Scan Yet"),
            localized_string(
                app_language,
                "选择上方网卡后点击“开始扫描”，发现的局域网设备会实时显示在这里。",
                "Pick a network adapter above and click \"Start Scan\". Discovered LAN devices will appear here in real time.",
            ),
        ),
        PlaceholderState::RefreshingNetworks { spinner_frame } => (
            PlaceholderVisual::RotatingRefresh(spinner_frame),
            localized(app_language, "同步网卡", "Refreshing Networks"),
            colors::rgb(0x3B, 0x82, 0xF6),
            localized_string(app_language, "正在准备扫描上下文", "Preparing Scan Context"),
            localized_string(
                app_language,
                "正在读取本机网络接口与目标网段，完成后即可选择可扫描网卡。",
                "Reading local network interfaces and target subnets. You can start scanning as soon as the list is ready.",
            ),
        ),
        PlaceholderState::Scanning {
            spinner_frame,
            progress,
        } => (
            PlaceholderVisual::RotatingRefresh(spinner_frame),
            localized(app_language, "扫描进行中", "Scanning"),
            colors::rgb(0x3B, 0x82, 0xF6),
            localized_string(app_language, "结果列表等待回填", "Waiting For Results"),
            match progress {
                Some((scanned, total)) if total > 0 => match app_language {
                    AppLanguage::Chinese => {
                        format!("当前扫描进度 {scanned}/{total}，发现的设备会在这里逐步回到列表。")
                    }
                    AppLanguage::English => format!(
                        "Progress {scanned}/{total}. Newly discovered devices will appear here as the scan continues."
                    ),
                },
                _ => localized_string(
                    app_language,
                    "扫描任务刚刚启动，正在建立目标列表并等待第一批结果返回。",
                    "The scan has just started. Building the target list and waiting for the first results.",
                ),
            },
        ),
        PlaceholderState::EmptySubnet => (
            PlaceholderVisual::Glyph(Glyph::Radar),
            localized(app_language, "未发现在线设备", "No Online Devices"),
            colors::rgb(0xEA, 0x58, 0x0C),
            localized_string(
                app_language,
                "当前网段未发现设备",
                "No Devices On This Subnet",
            ),
            localized_string(
                app_language,
                "没有主机响应 ARP / 邻居发现。请确认所选网卡是否为真实局域网接口（避免虚拟或隧道网卡），也可以稍后重试。",
                "No hosts responded to ARP / neighbor discovery. Make sure you picked a real LAN interface (not a virtual or tunnel adapter), or try again later.",
            ),
        ),
        PlaceholderState::NoSearchResults { query } => {
            let title = match app_language {
                AppLanguage::Chinese => format!("没有匹配“{query}”的设备"),
                AppLanguage::English => format!("No devices match \"{query}\""),
            };
            (
                PlaceholderVisual::Glyph(Glyph::Search),
                localized(app_language, "搜索无结果", "No Matches"),
                colors::rgb(0xEA, 0x58, 0x0C),
                title,
                localized_string(
                    app_language,
                    "可以尝试 IP、设备名称、MAC 地址或备注中的关键字，或清空搜索框查看全部结果。",
                    "Try an IP, device name, MAC address, or note keyword, or clear the search box to see all results.",
                ),
            )
        }
        PlaceholderState::NoSshDevices { online } => {
            let title = match app_language {
                AppLanguage::Chinese => {
                    format!("已发现 {online} 台在线设备，但都没有开放 SSH 端口")
                }
                AppLanguage::English => {
                    format!("Found {online} online device(s), but none expose an SSH port")
                }
            };
            (
                PlaceholderVisual::Glyph(Glyph::Terminal),
                localized(app_language, "SSH 筛选为空", "No SSH Devices"),
                colors::rgb(0xEA, 0x58, 0x0C),
                title,
                localized_string(
                    app_language,
                    "切换到“全部在线”可以查看所有已发现的设备，或确认目标设备已开启 SSH 服务后再重新扫描。",
                    "Switch to \"All Online\" to see every discovered device, or make sure the target device has SSH enabled and scan again.",
                ),
            )
        }
        PlaceholderState::NoMatches => (
            PlaceholderVisual::Glyph(Glyph::Search),
            localized(app_language, "无匹配结果", "No Matches"),
            colors::rgb(0xEA, 0x58, 0x0C),
            localized_string(
                app_language,
                "当前筛选条件下没有设备",
                "No Devices Under Current Filter",
            ),
            localized_string(
                app_language,
                "调整筛选条件或清空搜索关键字后再试。",
                "Adjust the filters or clear the search query and try again.",
            ),
        ),
    };

    container(
        column![
            status_chip(visual, chip_label, accent),
            empty_state_icon(visual, accent),
            text(title)
                .font(fonts::semibold())
                .size(15)
                .width(Fill)
                .align_x(Alignment::Center)
                .style(|theme: &Theme| theme::text_primary(theme)),
            text(description)
                .size(12)
                .line_height(1.45)
                .width(Fill)
                .align_x(Alignment::Center)
                .style(|theme: &Theme| theme::text_muted(theme)),
        ]
        .spacing(12)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .max_width(452.0)
    .padding([24, 24])
    .style(|theme: &Theme| {
        let palette = colors::palette(theme);

        container::Style::default()
            .background(palette.card)
            .border(iced::Border {
                color: palette.border,
                width: 1.0,
                radius: border::radius(16),
            })
    })
    .into()
}

fn empty_state_icon<'a, Message: 'a>(
    visual: PlaceholderVisual,
    tone: iced::Color,
) -> Element<'a, Message> {
    let icon = placeholder_visual_centered(visual, tone, 48.0, 16.0);

    container(icon)
        .width(48)
        .height(48)
        .center_x(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .style(move |_| {
            container::Style::default()
                .background(colors::rgba(
                    (tone.r * 255.0).round() as u8,
                    (tone.g * 255.0).round() as u8,
                    (tone.b * 255.0).round() as u8,
                    0.12,
                ))
                .border(iced::Border {
                    color: colors::rgba(
                        (tone.r * 255.0).round() as u8,
                        (tone.g * 255.0).round() as u8,
                        (tone.b * 255.0).round() as u8,
                        0.22,
                    ),
                    width: 1.0,
                    radius: border::radius(16),
                })
        })
        .into()
}

fn device_icon<'a, Message: 'a>(device_type: DeviceType, selected: bool) -> Element<'a, Message> {
    let tone = if selected {
        iced::Color::WHITE
    } else {
        colors::rgb(0x6B, 0x72, 0x80)
    };

    container(icons::centered(
        device_type_glyph(device_type),
        40.0,
        14.0,
        tone,
    ))
    .width(40)
    .height(40)
    .center_x(Length::Fixed(40.0))
    .center_y(Length::Fixed(40.0))
    .style(move |theme: &Theme| {
        let palette = colors::palette(theme);
        let (background, border_color) = if selected {
            (palette.primary, palette.primary)
        } else {
            (palette.input, palette.border)
        };

        container::Style::default()
            .background(background)
            .border(iced::Border {
                color: border_color,
                width: 1.0,
                radius: border::radius(12),
            })
    })
    .into()
}

fn status_badge<'a, Message: 'a>(
    status: DeviceStatus,
    app_language: AppLanguage,
) -> Element<'a, Message> {
    let (label, glyph, tone) = match status {
        DeviceStatus::Untested => (
            status_badge_untested_label(app_language),
            Glyph::Pending,
            colors::rgb(0x9C, 0xA3, 0xAF),
        ),
        DeviceStatus::Ready => (
            status_badge_ready_label(app_language),
            Glyph::CircleCheck,
            colors::rgb(0x22, 0xC5, 0x5E),
        ),
        DeviceStatus::Denied | DeviceStatus::Error => (
            status_badge_failed_label(app_language),
            Glyph::CircleX,
            colors::rgb(0xEF, 0x44, 0x44),
        ),
    };

    container(
        row![
            container(icons::centered(glyph, 20.0, 14.0, tone))
                .width(22)
                .height(22)
                .center_x(Length::Fixed(22.0))
                .center_y(Length::Fixed(22.0))
                .style(move |_theme: &Theme| {
                    container::Style::default()
                        .background(colors::rgba(
                            (tone.r * 255.0).round() as u8,
                            (tone.g * 255.0).round() as u8,
                            (tone.b * 255.0).round() as u8,
                            0.1,
                        ))
                        .border(iced::Border {
                            color: colors::rgba(
                                (tone.r * 255.0).round() as u8,
                                (tone.g * 255.0).round() as u8,
                                (tone.b * 255.0).round() as u8,
                                0.3,
                            ),
                            width: 1.0,
                            radius: border::radius(999),
                        })
                }),
            text(label)
                .font(fonts::body())
                .size(11)
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |_| theme::solid_text(tone)),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([5, 9])
    .style(move |theme: &Theme| {
        let is_dark = colors::palette(theme).card == colors::DARK.card;
        container::Style::default()
            .background(colors::rgba(
                (tone.r * 255.0).round() as u8,
                (tone.g * 255.0).round() as u8,
                (tone.b * 255.0).round() as u8,
                if is_dark { 0.1 } else { 0.08 },
            ))
            .border(iced::Border {
                color: colors::rgba(
                    (tone.r * 255.0).round() as u8,
                    (tone.g * 255.0).round() as u8,
                    (tone.b * 255.0).round() as u8,
                    0.2,
                ),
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

fn localized_string(language: AppLanguage, chinese: &'static str, english: &'static str) -> String {
    localized(language, chinese, english).to_owned()
}

fn status_badge_untested_label(app_language: AppLanguage) -> &'static str {
    match app_language {
        AppLanguage::Chinese => "未检测",
        AppLanguage::English => "Untested",
    }
}

fn status_badge_ready_label(app_language: AppLanguage) -> &'static str {
    match app_language {
        AppLanguage::Chinese => "验证成功",
        AppLanguage::English => "Ready",
    }
}

fn status_badge_failed_label(app_language: AppLanguage) -> &'static str {
    match app_language {
        AppLanguage::Chinese => "验证失败",
        AppLanguage::English => "Failed",
    }
}

fn status_chip<'a, Message: 'a>(
    visual: PlaceholderVisual,
    label: &'static str,
    tone: iced::Color,
) -> Element<'a, Message> {
    container(
        row![
            container(placeholder_visual_centered(visual, tone, 10.0, 6.5))
                .width(14)
                .height(14)
                .center_x(Length::Fixed(14.0))
                .center_y(Length::Fixed(14.0))
                .style(move |theme| {
                    let is_dark = colors::palette(theme).card == colors::DARK.card;
                    container::Style::default()
                        .background(if is_dark {
                            colors::DARK_ACCENT_SOFT
                        } else {
                            colors::LIGHT_ACCENT_SOFT
                        })
                        .border(iced::Border {
                            color: colors::rgba(
                                (tone.r * 255.0).round() as u8,
                                (tone.g * 255.0).round() as u8,
                                (tone.b * 255.0).round() as u8,
                                0.32,
                            ),
                            width: 1.0,
                            radius: border::radius(999),
                        })
                }),
            text(label)
                .font(fonts::body())
                .size(11)
                .wrapping(iced::widget::text::Wrapping::None)
                .style(move |_| theme::solid_text(tone)),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([5, 9])
    .style(move |theme| {
        let is_dark = colors::palette(theme).card == colors::DARK.card;
        container::Style::default()
            .background(if is_dark {
                colors::DARK_ACCENT_SOFT
            } else {
                colors::LIGHT_ACCENT_SOFT
            })
            .border(iced::Border {
                color: colors::rgba(
                    (tone.r * 255.0).round() as u8,
                    (tone.g * 255.0).round() as u8,
                    (tone.b * 255.0).round() as u8,
                    0.24,
                ),
                width: 1.0,
                radius: border::radius(999),
            })
    })
    .into()
}

#[derive(Debug, Clone, Copy)]
enum PlaceholderVisual {
    Glyph(Glyph),
    RotatingRefresh(&'static str),
}

fn placeholder_visual_centered<'a, Message: 'a>(
    visual: PlaceholderVisual,
    tone: iced::Color,
    slot: f32,
    size: f32,
) -> Element<'a, Message> {
    match visual {
        PlaceholderVisual::Glyph(glyph) => icons::centered(glyph, slot, size, tone),
        PlaceholderVisual::RotatingRefresh(frame) => {
            icons::rotating_refresh_centered(frame, slot, size, tone)
        }
    }
}

fn device_type_glyph(device_type: DeviceType) -> Glyph {
    match device_type {
        DeviceType::Laptop => Glyph::Laptop,
        DeviceType::Server => Glyph::Server,
        DeviceType::Desktop => Glyph::Desktop,
    }
}
