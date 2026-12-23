use iced::widget::{Space, button, column, container, row, stack, text};
use iced::{Alignment, Element, Fill, Length, Theme};
use ssh_core::credential::Credential;
use ssh_core::network::{InterfaceType, NetworkInterface};
use ssh_core::scanner::{Device, DeviceStatus, SshPortProbeStatus};
use ui::device_detail::SelectedDetailState;
use ui::device_list::DeviceDiffTag;
use ui::theme::icons::{self, Glyph};
use ui::theme::{AppLanguage, ThemeMode};
use ui::widgets::dropdown::{self, DropdownEntry};

use crate::message::Message;
use crate::workspace_data;

use super::super::{ActiveModal, PendingToolAction, ScanResultFilter, ShellApp};
use super::super::network_meta;
use super::dropdown_metrics::{
    CONTENT_PADDING, CONTENT_SPACING, LEFT_COLUMN_SPACING, LEFT_COLUMN_WIDTH, RIGHT_PANEL_PADDING,
    credential_dropdown_left, credential_dropdown_top, credential_dropdown_width,
    scan_dropdown_left, scan_dropdown_top, scan_dropdown_width,
};
use super::filters::scan_result_filter_controls;
use super::header_status::{
    RESULT_HEADER_FILTER_SLOT_HEIGHT, RESULT_HEADER_STATUS_SLOT_HEIGHT, result_header_status,
};
use super::resize_overlay::window_resize_overlay;
use super::toolbar;

pub(super) fn view(app: &ShellApp) -> Element<'_, Message> {
    let is_rounded = platform::window::uses_transparent_surface() && !app.is_window_maximized;
    let radius = if is_rounded {
        ui::theme::styles::window_shell_radius(&app.theme())
    } else {
        0.0
    };

    let header = if platform::window::uses_custom_titlebar() {
        ui::titlebar::view(
            app.theme_mode,
            app.app_language,
            app.is_window_maximized,
            Message::ToggleTheme,
            Message::OpenHelpModal,
            Message::ToggleLanguage,
            Message::WindowAction,
            radius,
        )
    } else {
        ui::titlebar::macos_overlay_view(
            app.theme_mode,
            app.app_language,
            Message::ToggleTheme,
            Message::OpenHelpModal,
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
                    show_trigger_icon: true,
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
                    let left_column = column![
                        ui::scan_card::view(ui::scan_card::ScanCardProps {
                            app_language: app.app_language,
                            dropdown: network_dropdown,
                            selected_network: app.selected_network(),
                            is_refreshing: app.is_refreshing_networks,
                            is_scanning: app.is_scanning,
                            is_blocked: app.is_verifying || app.is_connecting,
                            spinner_frame: app.spinner_frame(),
                            on_refresh: Message::RefreshNetworks,
                            on_start_scan: if app.is_scanning {
                                Message::CancelScan
                            } else {
                                Message::StartScan
                            },
                            footer_hint: app.selected_network().map(|network| {
                                network_meta::network_footer_text(network, app.app_language)
                            }),
                            scan_progress: app.scan_progress,
                        }),
                        ui::credential_card::view(ui::credential_card::CredentialCardProps {
                            app_language: app.app_language,
                            dropdown: credential_dropdown_affordance(app),
                            is_dark_theme: matches!(app.theme_mode, ThemeMode::Dark),
                            username: &app.ssh_username,
                            password: &app.password,
                            vnc_enabled: app.vnc_enabled,
                            vnc_user: &app.vnc_user,
                            vnc_password: &app.vnc_password,
                            is_verifying: app.is_verifying,
                            has_scanned: app.has_scanned,
                            has_devices: !app.devices.is_empty(),
                            spinner_frame: app.spinner_frame(),
                            on_manage: (!app.is_verifying && !app.is_connecting)
                                .then_some(Message::OpenCredModal),
                            on_toggle_vnc: (!app.is_verifying && !app.is_connecting)
                                .then_some(Message::ToggleVnc),
                            on_verify: app.can_start_verify().then_some(Message::StartVerify),
                            on_username_input: Message::SetUsername,
                            on_password_input: Message::SetPassword,
                            on_vnc_user_input: Message::SetVncUser,
                            on_vnc_password_input: Message::SetVncPassword,
                        }),
                    ]
                    .width(LEFT_COLUMN_WIDTH)
                    .spacing(LEFT_COLUMN_SPACING);

                    let result_title_slot: Element<'_, Message> =
                        container(toolbar::result_title(app))
                            .height(Length::Fixed(RESULT_HEADER_FILTER_SLOT_HEIGHT))
                            .center_y(Length::Fixed(RESULT_HEADER_FILTER_SLOT_HEIGHT))
                            .into();

                    let status_strip_slot = container(
                        match result_header_status(
                            app.notice.as_ref(),
                            app.connection_status.as_deref(),
                            app.app_language,
                        ) {
                            Some(status_strip) => status_strip,
                            None => Space::new()
                                .width(Length::Shrink)
                                .height(Length::Shrink)
                                .into(),
                        },
                    )
                    .height(Length::Fixed(RESULT_HEADER_STATUS_SLOT_HEIGHT))
                    .center_y(Length::Fixed(RESULT_HEADER_STATUS_SLOT_HEIGHT));

                    let result_filter_slot = container(scan_result_filter_controls(app))
                        .height(Length::Fixed(RESULT_HEADER_FILTER_SLOT_HEIGHT))
                        .center_y(Length::Fixed(RESULT_HEADER_FILTER_SLOT_HEIGHT));
                    let toolbar_slot = container(toolbar::result_toolbar(app))
                        .height(Length::Fixed(RESULT_HEADER_FILTER_SLOT_HEIGHT))
                        .center_y(Length::Fixed(RESULT_HEADER_FILTER_SLOT_HEIGHT));

                    let header_top = row![
                        result_title_slot,
                        result_filter_slot,
                        Space::new().width(Fill),
                        toolbar_slot,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center);

                    let header_bottom = row![
                        status_strip_slot,
                        Space::new().width(Fill),
                        toolbar::result_meta(app),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center);

                    let mut header_column =
                        column![header_top, Space::new().height(6.0), header_bottom].width(Fill);
                    if let Some(banner) = toolbar::history_banner(app) {
                        header_column =
                            header_column.push(Space::new().height(8.0)).push(banner);
                    }

                    let result_header = container(header_column).padding(iced::Padding {
                        top: 16.0,
                        right: 20.0,
                        bottom: 12.0,
                        left: 20.0,
                    });

                    let list_content = if app.is_scanning && app.devices.is_empty() {
                        ui::device_list::placeholder(
                            ui::device_list::PlaceholderState::Scanning {
                                spinner_frame: app.spinner_frame(),
                                progress: app.scan_progress,
                            },
                            app.app_language,
                        )
                    } else if app.has_scanned {
                        if app.devices.is_empty() {
                            ui::device_list::placeholder(
                                result_placeholder_state(app),
                                app.app_language,
                            )
                        } else {
                            visual_check_device_list(app)
                        }
                    } else if app.is_refreshing_networks {
                        ui::device_list::placeholder(
                            ui::device_list::PlaceholderState::RefreshingNetworks {
                                spinner_frame: app.spinner_frame(),
                            },
                            app.app_language,
                        )
                    } else {
                        ui::device_list::placeholder(
                            ui::device_list::PlaceholderState::Idle,
                            app.app_language,
                        )
                    };

                    let detail_state = if app.is_scanning && app.devices.is_empty() {
                        ui::device_detail::DetailState::Scanning {
                            spinner_frame: app.spinner_frame(),
                            progress: app.scan_progress,
                        }
                    } else if app.is_refreshing_networks && !app.has_scanned {
                        ui::device_detail::DetailState::RefreshingNetworks {
                            spinner_frame: app.spinner_frame(),
                        }
                    } else if !app.has_scanned {
                        ui::device_detail::DetailState::Idle
                    } else if app.devices.is_empty() {
                        if app.online_devices.is_empty() {
                            ui::device_detail::DetailState::EmptyResults
                        } else {
                            ui::device_detail::DetailState::FilteredEmpty
                        }
                    } else if let Some(device) = app.selected_device() {
                        let status_text = device_detail_status(app, device);
                        let active_launcher_key =
                            app.active_quick_connect_launcher_for_device(device.ip.as_str());
                        let ip_for_note = device.ip.clone();
                        let note = app
                            .device_notes
                            .get(device.ip.as_str())
                            .map(String::as_str)
                            .unwrap_or_default();
                        let mac_address = app
                            .online_evidence_by_ip
                            .get(device.ip.as_str())
                            .and_then(|evidence| evidence.mac_address.as_deref());

                        ui::device_detail::DetailState::Selected(SelectedDetailState {
                            device,
                            status_text,
                            mac_address,
                            note,
                            diff: device_diff_tag(app, device.ip.as_str()),
                            on_note_input: Some(Box::new(move |value| Message::SetDeviceNote {
                                ip: ip_for_note.clone(),
                                note: value,
                            })),
                            on_copy_ip: Some(Message::CopyDeviceIp(device.ip.clone())),
                            active_launcher_key,
                            on_shell: Some(Message::ConnectShell(device.ip.clone())),
                            on_vscode: Some(Message::ConnectVSCode(device.ip.clone())),
                            on_vnc: Some(Message::ConnectVNC(device.ip.clone())),
                            on_mobaxterm: Some(Message::ConnectMobaXterm(device.ip.clone())),
                            on_docker: Some(Message::ConnectDocker(device.ip.clone())),
                            on_rustdesk: Some(Message::ConnectRustDesk(device.ip.clone())),
                            on_close: Some(Message::CloseDetail),
                        })
                    } else {
                        ui::device_detail::DetailState::NoSelection
                    };
                    let show_detail_panel =
                        matches!(&detail_state, ui::device_detail::DetailState::Selected(_));
                    let detail_panel: Option<Element<'_, Message>> = if show_detail_panel {
                        Some(ui::device_detail::view(detail_state, app.app_language))
                    } else {
                        None
                    };
                    let list_panel = container(list_content)
                        .width(Fill)
                        .height(Fill)
                        .padding([0, 4]);
                    let right_body: Element<'_, Message> = if let Some(detail_panel) = detail_panel
                    {
                        row![list_panel, divider(), detail_panel]
                            .spacing(0)
                            .width(Fill)
                            .height(Fill)
                            .align_y(Alignment::Start)
                            .into()
                    } else {
                        list_panel.into()
                    };

                    let right_panel_body = column![result_header, horizontal_divider(), right_body];

                    let right_panel = container(right_panel_body)
                        .width(Fill)
                        .height(Fill)
                        .padding(RIGHT_PANEL_PADDING)
                        .style(ui::theme::styles::card_panel);

                    let content_body: Element<'_, Message> = row![left_column, right_panel]
                        .spacing(CONTENT_SPACING)
                        .height(Fill)
                        .align_y(Alignment::Start)
                        .into();

                    let content = container(content_body)
                        .width(Fill)
                        .height(Fill)
                        .padding(CONTENT_PADDING);

                    let shell: Element<'_, Message> =
                        container(column![header, content].height(Fill).spacing(0))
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
                        None => shell,
                    }
                },
            )
        },
    )
}

fn visual_check_device_list(app: &ShellApp) -> Element<'_, Message> {
    ui::device_list::view(
        &app.devices,
        app.selected_device_id.as_deref(),
        app.app_language,
        |device| device_row_meta(app, device),
        Message::SelectDevice,
    )
}

fn device_row_meta(app: &ShellApp, device: &Device) -> ui::device_list::DeviceRowMeta {
    let ssh_port_status = app
        .online_devices
        .iter()
        .find(|layered| layered.device.ip == device.ip)
        .map(|layered| layered.ssh_port_status)
        .unwrap_or(SshPortProbeStatus::Unchecked);

    ui::device_list::DeviceRowMeta {
        ssh_port_status,
        note: app.device_notes.get(device.ip.as_str()).cloned(),
        diff: device_diff_tag(app, device.ip.as_str()),
    }
}

fn device_diff_tag(app: &ShellApp, ip: &str) -> Option<DeviceDiffTag> {
    let comparison = app.comparison.as_ref()?;
    if comparison.new_ips.contains(ip) {
        Some(DeviceDiffTag::New)
    } else if comparison.changed_ips.contains(ip) {
        Some(DeviceDiffTag::Changed)
    } else {
        None
    }
}

fn result_placeholder_state(app: &ShellApp) -> ui::device_list::PlaceholderState {
    if app.online_devices.is_empty() {
        return ui::device_list::PlaceholderState::EmptySubnet;
    }
    let ssh_ready = toolbar::ssh_ready_count(app);
    if app.scan_result_filter == ScanResultFilter::SshReady && ssh_ready == 0 {
        return ui::device_list::PlaceholderState::NoSshDevices {
            online: app.online_devices.len(),
        };
    }
    if !app.search_query.trim().is_empty() {
        return ui::device_list::PlaceholderState::NoSearchResults {
            query: app.search_query.trim().to_owned(),
        };
    }
    ui::device_list::PlaceholderState::NoMatches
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

    let mut affordance = button(
        container(icons::themed_centered(
            chevron,
            icons::DROPDOWN_CHEVRON_SLOT,
            icons::DROPDOWN_CHEVRON_GLYPH,
            if is_disabled {
                credential_dropdown_icon_disabled_tone
            } else {
                credential_dropdown_icon_tone
            },
        ))
        .width(Fill)
        .center_x(Fill)
        .center_y(Fill),
    )
    .width(Fill)
    .height(Fill)
    .padding([10, 12])
    .style(move |theme: &Theme, status| {
        ui::theme::styles::dropdown_trigger(theme, status, is_open)
    });

    if let Some(message) = on_toggle {
        affordance = affordance.on_press(message);
    }

    container(affordance).width(Fill).height(Fill).into()
}

fn credential_dropdown_icon_tone(theme: &Theme) -> iced::Color {
    let palette = ui::theme::colors::palette(theme);

    if palette.card == ui::theme::colors::DARK.card {
        palette.text
    } else {
        ui::theme::colors::rgb(0x4B, 0x55, 0x63)
    }
}

fn credential_dropdown_icon_disabled_tone(theme: &Theme) -> iced::Color {
    let palette = ui::theme::colors::palette(theme);
    let mut tone = credential_dropdown_icon_tone(theme);
    tone.a = if palette.card == ui::theme::colors::DARK.card {
        0.52
    } else {
        0.44
    };
    tone
}

fn device_detail_status(app: &ShellApp, device: &Device) -> String {
    if active_connection_device_ip(app) == Some(device.ip.as_str()) {
        return app.connection_status.clone().unwrap_or_else(|| {
            localized_string(app.app_language, "正在准备连接", "Preparing connection")
        });
    }

    match device.status {
        DeviceStatus::Untested => localized_string(
            app.app_language,
            "凭据尚未检测；填写 SSH 用户名后，扫描结束会自动检测，也可手动重试。",
            "Credentials have not been checked yet. Fill in the SSH username to auto-verify after the scan, or retry manually.",
        ),
        DeviceStatus::Ready => localized_string(
            app.app_language,
            "SSH 凭据检测成功；外部工具的免密前置会在启动连接时单独校验。",
            "SSH credentials are ready. External tools will still validate their own passwordless prerequisites when launching.",
        ),
        DeviceStatus::Denied => localized_string(
            app.app_language,
            "检测结果为错误（用户名明显错误或认证失败）；仍可直接发起快速连接。",
            "Verification failed due to an invalid username or authentication error. You can still start a quick connection directly.",
        ),
        DeviceStatus::Error => localized_string(
            app.app_language,
            "检测结果为异常（仅用户名或网络抖动时可能无法稳定判定）；仍可直接发起快速连接。",
            "Verification ended with an unstable result, often caused by username-only checks or network jitter. You can still start a quick connection directly.",
        ),
    }
}

fn active_connection_device_ip(app: &ShellApp) -> Option<&str> {
    app.pending_tool_action
        .as_ref()
        .map(|action| match action {
            PendingToolAction::Direct { context, .. } => context.device_ip.as_str(),
            PendingToolAction::DockerAttach { context, .. } => context.device_ip.as_str(),
        })
        .or_else(|| {
            app.pending_docker_context
                .as_ref()
                .map(|context| context.device_ip.as_str())
        })
}

fn divider<'a>() -> Element<'a, Message> {
    container(text(""))
        .width(1)
        .height(Fill)
        .style(|theme: &Theme| {
            let palette = ui::theme::colors::palette(theme);

            container::Style::default().background(palette.border)
        })
        .into()
}

fn horizontal_divider<'a>() -> Element<'a, Message> {
    container(text(""))
        .width(Fill)
        .height(1)
        .style(|theme: &Theme| {
            let palette = ui::theme::colors::palette(theme);

            container::Style::default().background(palette.border)
        })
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
        title: network.name.clone(),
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

fn localized_string(language: AppLanguage, chinese: &'static str, english: &'static str) -> String {
    localized(language, chinese, english).to_owned()
}
