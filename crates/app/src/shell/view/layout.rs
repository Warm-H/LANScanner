use iced::widget::{button, column, container, row, stack};
use iced::{Element, Fill, Padding, Theme};
use ssh_core::credential::Credential;
use ssh_core::network::{InterfaceType, NetworkInterface};
use ui::theme::icons::{self, Glyph};
use ui::theme::{AppLanguage, colors};
use ui::widgets::dropdown::{self, DropdownEntry};

use crate::message::Message;
use crate::workspace_data;

use super::super::{ActiveModal, ShellApp};
use super::dropdown_metrics::{
    CONTENT_BOTTOM_PADDING, CONTENT_SIDE_PADDING, CONTENT_TOP_PADDING,
    credential_dropdown_left, credential_dropdown_top, credential_dropdown_width,
    scan_dropdown_left, scan_dropdown_top, scan_dropdown_width,
};
use super::resize_overlay::window_resize_overlay;
use super::{dashboard, sidebar};

pub(super) fn view(app: &ShellApp) -> Element<'_, Message> {
    let is_rounded = platform::window::uses_transparent_surface() && !app.is_window_maximized;
    let radius = if is_rounded {
        ui::theme::styles::window_shell_radius(&app.theme())
    } else {
        0.0
    };

    let (status_label, status_busy) = titlebar_status(app);
    let header = if platform::window::uses_custom_titlebar() {
        ui::titlebar::view(
            app.theme_mode,
            app.app_language,
            app.is_window_maximized,
            status_label,
            status_busy,
            Message::ToggleTheme,
            Message::ToggleLanguage,
            Message::WindowAction,
            radius,
        )
    } else {
        ui::titlebar::macos_overlay_view(
            app.theme_mode,
            app.app_language,
            status_label,
            status_busy,
            Message::ToggleTheme,
            Message::ToggleLanguage,
            Message::WindowAction,
            radius,
        )
    };

    dropdown::render(
        dropdown::DropdownProps {
            items: &app.credentials,
            selection: app.selected_credential(),
            placeholder: dropdown::DropdownPlaceholder {
                glyph: Glyph::KeyRound,
                title: localized(app.app_language, "用户名", "Username"),
                subtitle: None,
            },
            show_trigger_icon: false,
            show_option_icon: false,
            footer_action: (!app.is_verifying && !app.is_connecting)
                .then_some(Message::OpenCredModal),
            state: dropdown::DropdownState {
                is_open: app.user_dropdown_open,
                on_toggle: app.user_dropdown_toggle_message(),
                on_dismiss: Message::UserDropdownClosed,
            },
            placement: dropdown::DropdownPlacement {
                left: credential_dropdown_left(),
                top: credential_dropdown_top(),
                width: credential_dropdown_width(),
            },
            describe: describe_credential,
            on_selected: |credential: Credential| Message::SelectUser(credential.username),
        },
        |_credential_dropdown| {
            dropdown::render(
                dropdown::DropdownProps {
                    items: &app.networks,
                    selection: app.selected_network(),
                    placeholder: dropdown::DropdownPlaceholder {
                        glyph: Glyph::Wifi,
                        title: localized(
                            app.app_language,
                            "选择网络接口...",
                            "Select Network Interface...",
                        ),
                        subtitle: None,
                    },
                    show_trigger_icon: false,
                    show_option_icon: false,
                    footer_action: None,
                    state: dropdown::DropdownState {
                        is_open: app.network_dropdown_open,
                        on_toggle: app.network_dropdown_toggle_message(),
                        on_dismiss: Message::NetworkDropdownClosed,
                    },
                    placement: dropdown::DropdownPlacement {
                        left: scan_dropdown_left(),
                        top: scan_dropdown_top(),
                        width: scan_dropdown_width(),
                    },
                    describe: |network| describe_network(network, &app.networks, app.app_language),
                    on_selected: |network: NetworkInterface| Message::SelectNetwork(network.id),
                },
                |network_dropdown| {
                    let credential_affordance = credential_dropdown_affordance(app);
                    let body = dashboard::body(app, network_dropdown, credential_affordance);

                    let content = container(body)
                        .width(Fill)
                        .height(Fill)
                        .padding(Padding {
                            top: CONTENT_TOP_PADDING,
                            right: CONTENT_SIDE_PADDING,
                            bottom: CONTENT_BOTTOM_PADDING,
                            left: CONTENT_SIDE_PADDING,
                        })
                        .style(content_background);

                    let main = row![sidebar::view(app), content]
                        .width(Fill)
                        .height(Fill);

                    let shell: Element<'_, Message> =
                        container(column![header, main].height(Fill).spacing(0))
                            .width(Fill)
                            .height(Fill)
                            .clip(true)
                            .style(move |theme| {
                                ui::theme::styles::window_shell_with_radius(theme, radius)
                            })
                            .into();

                    let shell: Element<'_, Message> = if app.is_window_maximized
                        || !platform::window::uses_custom_resize_overlay()
                    {
                        shell
                    } else {
                        stack([shell, window_resize_overlay()])
                            .width(Fill)
                            .height(Fill)
                            .into()
                    };

                    match app.active_modal.as_ref() {
                        Some(ActiveModal::HelpGuide) => ui::widgets::modal::overlay(
                            shell,
                            ui::modals::help::view(ui::modals::help::HelpGuideProps {
                                language: app.app_language,
                                on_close: Message::CloseHelpModal,
                                on_open_github: Message::OpenGitHub,
                                show_rustdesk_section: app.help_modal_show_rustdesk,
                                on_show_basic: Message::ShowHelpGuideBasic,
                                on_show_rustdesk: Message::ShowHelpGuideRustDesk,
                            }),
                            Message::CloseHelpModal,
                            536.0,
                        ),
                        Some(ActiveModal::CredentialManagement) => ui::widgets::modal::overlay(
                            shell,
                            ui::modals::cred_mgmt::view(
                                ui::modals::cred_mgmt::CredentialManagementProps {
                                    language: app.app_language,
                                    credentials: &app.credentials,
                                    editing_username: app.editing_credential_username.as_deref(),
                                    username: &app.new_credential_username,
                                    password: &app.new_credential_password,
                                    on_username_input: Message::SetNewCredentialUsername,
                                    on_password_input: Message::SetNewCredentialPassword,
                                    on_edit: Message::StartEditCredential,
                                    on_cancel_edit: app
                                        .editing_credential_username
                                        .as_ref()
                                        .map(|_| Message::CancelEditCredential),
                                    on_save: app.save_credential_message(),
                                    on_remove: Message::RemoveCredential,
                                    on_close: Message::CloseCredModal,
                                    vnc_enabled: app.vnc_enabled,
                                    vnc_password: &app.vnc_password,
                                    on_toggle_vnc: (!app.is_verifying && !app.is_connecting)
                                        .then_some(Message::ToggleVnc),
                                    on_vnc_password_input: Message::SetVncPassword,
                                },
                            ),
                            Message::CloseCredModal,
                            420.0,
                        ),
                        Some(ActiveModal::DockerSelect(state)) => ui::widgets::modal::overlay(
                            shell,
                            ui::modals::docker_select::view(
                                ui::modals::docker_select::DockerSelectProps {
                                    language: app.app_language,
                                    containers: &state.containers,
                                    selected_container_id: state.selected_container_id.as_deref(),
                                    on_select: Message::SelectContainer,
                                    on_close: Message::CloseDockerModal,
                                    on_connect: state
                                        .selected_container_id
                                        .as_ref()
                                        .map(|_| Message::AttachSelectedContainer),
                                },
                            ),
                            Message::CloseDockerModal,
                            560.0,
                        ),
                        Some(ActiveModal::ScanHistory) => {
                            let rows = app
                                .history
                                .iter()
                                .map(|entry| ui::modals::history::HistoryEntryRow {
                                    id: entry.id.clone(),
                                    time_text: workspace_data::format_time_full(entry.scanned_at),
                                    network_text: entry.network_name.clone(),
                                    subnet_text: entry.subnet.clone(),
                                    device_count: entry.devices.len(),
                                    ssh_open_count: entry.ssh_open_count(),
                                    verified_count: entry.verified_count(),
                                    is_current: app.current_history_entry_id.as_deref()
                                        == Some(entry.id.as_str()),
                                    is_viewing: app
                                        .viewing_history
                                        .as_ref()
                                        .is_some_and(|viewing| viewing.id == entry.id),
                                })
                                .collect::<Vec<_>>();

                            ui::widgets::modal::overlay(
                                shell,
                                ui::modals::history::view(ui::modals::history::HistoryModalProps {
                                    language: app.app_language,
                                    entries: &rows,
                                    on_view: Message::ViewHistoryEntry,
                                    on_delete: Message::DeleteHistoryEntry,
                                    on_close: Message::CloseHistoryModal,
                                    on_exit_view: app
                                        .viewing_history
                                        .as_ref()
                                        .map(|_| Message::ExitHistoryView),
                                }),
                                Message::CloseHistoryModal,
                                580.0,
                            )
                        }
                        Some(ActiveModal::DeviceDetail) => match device_detail_overlay(app) {
                            Some(detail) => ui::widgets::modal::overlay(
                                shell,
                                ui::device_detail::view(detail, app.app_language),
                                Message::CloseDetail,
                                420.0,
                            ),
                            None => shell,
                        },
                        None => shell,
                    }
                },
            )
        },
    )
}

fn titlebar_status(app: &ShellApp) -> (&'static str, bool) {
    let lang = app.app_language;
    if app.is_scanning {
        (localized(lang, "扫描中", "Scanning"), true)
    } else if app.is_verifying {
        (localized(lang, "验证中", "Verifying"), true)
    } else if app.is_connecting {
        (localized(lang, "连接中", "Connecting"), true)
    } else if app.is_refreshing_networks {
        (localized(lang, "同步网卡", "Refreshing"), true)
    } else {
        (localized(lang, "就绪", "Ready"), false)
    }
}

fn content_background(theme: &Theme) -> container::Style {
    let dark = colors::palette(theme).card == colors::DARK.card;
    container::Style::default().background(if dark {
        colors::rgb(0x0B, 0x0F, 0x17)
    } else {
        colors::rgb(0xF4, 0xF5, 0xF7)
    })
}

fn device_detail_overlay<'a>(
    app: &'a ShellApp,
) -> Option<ui::device_detail::DetailState<'a, Message>> {
    let device = app.selected_device()?;
    let note = app
        .device_notes
        .get(device.ip.as_str())
        .map(String::as_str)
        .unwrap_or_default();
    let mac_address = app
        .online_evidence_by_ip
        .get(device.ip.as_str())
        .and_then(|evidence| evidence.mac_address.as_deref());
    let probe_info = app.probe_info_by_ip.get(device.ip.as_str());
    let probe = probe_info.map(|info| (info.port, info.latency_ms));
    let banner = probe_info.and_then(|info| info.banner.as_deref());
    let verified_username = app
        .verified_credentials_by_ip
        .get(device.ip.as_str())
        .map(|pair| pair.username.clone());
    let active_launcher_key = app.active_quick_connect_launcher_for_device(device.ip.as_str());
    let ip_for_note = device.ip.clone();
    let ip = device.ip.clone();

    Some(ui::device_detail::DetailState::Selected(
        ui::device_detail::SelectedDetailState {
            device,
            status_text: String::new(),
            mac_address,
            note,
            diff: device_diff_tag(app, device.ip.as_str()),
            probe,
            banner,
            verified_username,
            on_note_input: Some(Box::new(move |value| Message::SetDeviceNote {
                ip: ip_for_note.clone(),
                note: value,
            })),
            on_copy_ip: Some(Message::CopyDeviceIp(ip.clone())),
            active_launcher_key,
            on_shell: Some(Message::ConnectShell(ip.clone())),
            on_vscode: Some(Message::ConnectVSCode(ip.clone())),
            on_vnc: Some(Message::ConnectVNC(ip.clone())),
            on_mobaxterm: Some(Message::ConnectMobaXterm(ip.clone())),
            on_docker: Some(Message::ConnectDocker(ip.clone())),
            on_rustdesk: Some(Message::ConnectRustDesk(ip.clone())),
            on_close: Some(Message::CloseDetail),
        },
    ))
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

fn credential_dropdown_affordance(app: &ShellApp) -> Element<'_, Message> {
    let on_toggle = app.user_dropdown_toggle_message();
    let is_open = app.user_dropdown_open;
    let is_disabled = on_toggle.is_none();
    let chevron = if is_open {
        Glyph::ChevronUp
    } else {
        Glyph::ChevronDown
    };
    let tone = if is_disabled {
        colors::rgba(0x9C, 0xA3, 0xAF, 0.55)
    } else {
        colors::rgb(0x8A, 0x93, 0xA1)
    };

    let content = icons::centered(chevron, 30.0, 14.0, tone);
    let mut affordance = button(content)
        .width(Fill)
        .height(Fill)
        .padding(0)
        .style(move |theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let dark = colors::palette(theme).card == colors::DARK.card;
            button::Style {
                snap: false,
                background: Some(iced::Background::Color(
                    if hovered && !is_disabled {
                        colors::rgba(0x3B, 0x82, 0xF6, if dark { 0.16 } else { 0.07 })
                    } else {
                        iced::Color::TRANSPARENT
                    },
                )),
                text_color: tone,
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: iced::border::radius(8),
                },
                shadow: iced::Shadow::default(),
            }
        });

    if let Some(message) = on_toggle {
        affordance = affordance.on_press(message);
    }

    container(affordance)
        .width(Fill)
        .height(Fill)
        .padding([4, 0])
        .center_y(Fill)
        .into()
}

fn describe_network(
    network: &NetworkInterface,
    all_networks: &[NetworkInterface],
    language: AppLanguage,
) -> DropdownEntry {
    let (glyph, kind_label) = describe_network_kind(network, language);
    let mut details = vec![
        format!(
            "{} {}",
            localized(language, "网段", "Subnet"),
            network.ip_range
        ),
        kind_label.to_owned(),
    ];

    if needs_interface_disambiguation(network, all_networks) {
        details.push(format!(
            "{} {}",
            localized(language, "接口", "Interface"),
            network.id
        ));
    }

    DropdownEntry {
        glyph,
        title: format!("{} · {}", network.name, network.ip_range),
        details,
    }
}

fn describe_credential(credential: &Credential) -> DropdownEntry {
    DropdownEntry {
        glyph: Glyph::KeyRound,
        title: credential.username.clone(),
        details: Vec::new(),
    }
}

fn describe_network_kind(
    network: &NetworkInterface,
    language: AppLanguage,
) -> (Glyph, &'static str) {
    let fingerprint = format!("{} {}", network.name, network.id).to_ascii_lowercase();

    match network.iface_type {
        InterfaceType::Wifi => (Glyph::Wifi, "Wi-Fi"),
        InterfaceType::Ethernet => (Glyph::Ethernet, localized(language, "以太网", "Ethernet")),
        InterfaceType::Docker => classify_virtual_network(&fingerprint, language).unwrap_or((
            Glyph::Docker,
            localized(language, "虚拟网络", "Virtual Network"),
        )),
        InterfaceType::Other => classify_virtual_network(&fingerprint, language).unwrap_or((
            Glyph::Network,
            localized(language, "网络接口", "Network Interface"),
        )),
    }
}

fn needs_interface_disambiguation(
    network: &NetworkInterface,
    all_networks: &[NetworkInterface],
) -> bool {
    all_networks.iter().any(|candidate| {
        candidate.id != network.id
            && candidate.name == network.name
            && candidate.ip_range == network.ip_range
            && describe_network_kind(candidate, AppLanguage::Chinese).1
                == describe_network_kind(network, AppLanguage::Chinese).1
    })
}

fn classify_virtual_network(
    fingerprint: &str,
    language: AppLanguage,
) -> Option<(Glyph, &'static str)> {
    if fingerprint.contains("vmware") || fingerprint.contains("vmnet") {
        Some((
            Glyph::Docker,
            localized(language, "VMware 虚拟网卡", "VMware Virtual Adapter"),
        ))
    } else if fingerprint.contains("docker") {
        Some((
            Glyph::Docker,
            localized(language, "Docker 虚拟网卡", "Docker Virtual Adapter"),
        ))
    } else if fingerprint.contains("vethernet")
        || fingerprint.contains("hyper-v")
        || fingerprint.contains("hyperv")
        || fingerprint.contains("wsl")
    {
        Some((
            Glyph::Docker,
            localized(language, "Windows 虚拟网卡", "Windows Virtual Adapter"),
        ))
    } else if fingerprint.contains("virtualbox") || fingerprint.contains("vbox") {
        Some((
            Glyph::Docker,
            localized(
                language,
                "VirtualBox 虚拟网卡",
                "VirtualBox Virtual Adapter",
            ),
        ))
    } else if fingerprint.contains("tailscale")
        || fingerprint.contains("zerotier")
        || fingerprint.contains("vpn")
        || fingerprint.contains("tun")
        || fingerprint.contains("tap")
    {
        Some((
            Glyph::Network,
            localized(language, "隧道网络接口", "Tunnel Interface"),
        ))
    } else if fingerprint.contains("virtual") || fingerprint.contains("bridge") {
        Some((
            Glyph::Docker,
            localized(language, "虚拟网络", "Virtual Network"),
        ))
    } else {
        None
    }
}

fn localized(language: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match language {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}
