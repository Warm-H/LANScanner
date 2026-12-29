use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use iced::{Size, Task, window};
use ssh_core::credential;
use ssh_core::network;
use ssh_core::scanner::{LayeredScanDevice, SshPortProbeStatus};
use ui::theme::ThemeMode;

use crate::message::Message;
use crate::visual_check::{
    VisualCheckConfig, VisualModalPreset, VisualScene, VisualScenePreset, scene_preset,
};

use crate::workspace_data::{self, HistoryDevice, ScanHistoryEntry};

use super::super::state::{HostProbeInfo, RunLogTone};
use super::super::{
    ActiveModal, AppPage, DockerModalState, Notice, NoticeTone, ScanResultFilter, ShellApp,
    VisualCheckRuntime, VisualCheckStage,
};

const VISUAL_CHECK_WINDOW_WIDTH: f32 = 1180.0;
const VISUAL_CHECK_WINDOW_HEIGHT: f32 = 840.0;
const VISUAL_CHECK_HELP_WINDOW_HEIGHT: f32 = 1120.0;
const VISUAL_CHECK_SETTLING_FRAMES: u8 = 2;
const VISUAL_CHECK_HELP_SETTLING_FRAMES: u8 = 4;
const VISUAL_CHECK_RESIZE_FALLBACK_FRAMES: u8 = 3;
const VISUAL_CHECK_HELP_RESIZE_FALLBACK_FRAMES: u8 = 6;

pub(super) fn initialize_visual_check(app: &mut ShellApp, config: VisualCheckConfig) {
    let mut scenes = config.scenes.into_iter();
    let Some(first_scene) = scenes.next() else {
        return;
    };

    app.visual_check = Some(VisualCheckRuntime {
        output_dir: config.output_dir,
        current_scene: first_scene,
        pending_scenes: scenes.collect::<VecDeque<_>>(),
        stage: VisualCheckStage::WaitingForWindow,
    });
    apply_visual_scene(app, first_scene);
}

pub(super) fn handle_window_ready(app: &mut ShellApp) -> Task<Message> {
    let Some(scene) = app
        .visual_check
        .as_ref()
        .map(|runtime| runtime.current_scene)
    else {
        return Task::none();
    };
    if app.window_id.is_some() {
        prepare_visual_check_scene(app, None, scene)
    } else {
        Task::none()
    }
}

pub(super) fn handle_tick(app: &mut ShellApp) -> Task<Message> {
    let Some(runtime) = app.visual_check.as_mut() else {
        return Task::none();
    };

    match runtime.stage {
        VisualCheckStage::WaitingForWindow => Task::none(),
        VisualCheckStage::WaitingForResize(remaining) => {
            if remaining > 1 {
                runtime.stage = VisualCheckStage::WaitingForResize(remaining - 1);
            } else {
                runtime.stage = VisualCheckStage::Settling(visual_check_scene_settling_frames(
                    runtime.current_scene,
                ));
            }
            Task::none()
        }
        VisualCheckStage::Settling(remaining) => {
            if remaining > 1 {
                runtime.stage = VisualCheckStage::Settling(remaining - 1);
                Task::none()
            } else {
                runtime.stage = VisualCheckStage::Capturing;
                Task::done(Message::VisualCheckCapture)
            }
        }
        VisualCheckStage::Capturing => Task::none(),
    }
}

pub(super) fn capture_scene(app: &mut ShellApp) -> Task<Message> {
    let Some(window_id) = app.window_id else {
        return Task::done(Message::VisualCheckFailed(String::from(
            "window is not ready",
        )));
    };

    window::screenshot(window_id).map(Message::VisualCheckCaptured)
}

pub(super) fn save_screenshot(
    app: &ShellApp,
    screenshot: &window::Screenshot,
) -> Result<PathBuf, String> {
    let Some(runtime) = app.visual_check.as_ref() else {
        return Err(String::from("visual check runtime is not initialized"));
    };

    std::fs::create_dir_all(&runtime.output_dir)
        .map_err(|error| format!("failed to create output directory: {error}"))?;
    let output_path = runtime.output_dir.join(runtime.current_scene.file_name());
    write_screenshot_png(screenshot, &output_path)?;

    Ok(output_path)
}

pub(super) fn advance_or_exit(app: &mut ShellApp) -> Task<Message> {
    let next_scene = if let Some(runtime) = app.visual_check.as_mut() {
        runtime
            .pending_scenes
            .pop_front()
            .map(|next| (runtime.current_scene, next))
    } else {
        None
    };

    if let Some((previous_scene, scene)) = next_scene {
        if let Some(runtime) = app.visual_check.as_mut() {
            runtime.current_scene = scene;
        }
        apply_visual_scene(app, scene);
        prepare_visual_check_scene(app, Some(previous_scene), scene)
    } else {
        close_window(app)
    }
}

pub(super) fn close_window(app: &ShellApp) -> Task<Message> {
    app.window_id.map_or_else(Task::none, window::close)
}

pub(super) fn visual_check_scene_settling_frames(scene: VisualScene) -> u8 {
    if visual_check_scene_is_help(scene) {
        VISUAL_CHECK_HELP_SETTLING_FRAMES
    } else {
        VISUAL_CHECK_SETTLING_FRAMES
    }
}

fn visual_check_scene_is_help(scene: VisualScene) -> bool {
    matches!(scene, VisualScene::HelpModal | VisualScene::HelpModalDark)
}

fn visual_check_scene_window_size(scene: VisualScene) -> Size {
    if visual_check_scene_is_help(scene) {
        Size::new(VISUAL_CHECK_WINDOW_WIDTH, VISUAL_CHECK_HELP_WINDOW_HEIGHT)
    } else {
        Size::new(VISUAL_CHECK_WINDOW_WIDTH, VISUAL_CHECK_WINDOW_HEIGHT)
    }
}

fn visual_check_scene_resize_fallback_frames(scene: VisualScene) -> u8 {
    if visual_check_scene_is_help(scene) {
        VISUAL_CHECK_HELP_RESIZE_FALLBACK_FRAMES
    } else {
        VISUAL_CHECK_RESIZE_FALLBACK_FRAMES
    }
}

fn visual_check_scene_needs_resize(
    previous_scene: Option<VisualScene>,
    next_scene: VisualScene,
) -> bool {
    previous_scene.is_none_or(|previous| {
        visual_check_scene_is_help(previous) != visual_check_scene_is_help(next_scene)
    }) && visual_check_scene_is_help(next_scene)
        || previous_scene.is_some_and(|previous| {
            visual_check_scene_is_help(previous) && !visual_check_scene_is_help(next_scene)
        })
}

fn prepare_visual_check_scene(
    app: &mut ShellApp,
    previous_scene: Option<VisualScene>,
    scene: VisualScene,
) -> Task<Message> {
    let needs_resize =
        app.window_id.is_some() && visual_check_scene_needs_resize(previous_scene, scene);

    if let Some(runtime) = app.visual_check.as_mut() {
        runtime.stage = if needs_resize {
            VisualCheckStage::WaitingForResize(visual_check_scene_resize_fallback_frames(scene))
        } else {
            VisualCheckStage::Settling(visual_check_scene_settling_frames(scene))
        };
    }

    if needs_resize {
        resize_window_for_scene(app, scene)
    } else {
        Task::none()
    }
}

fn resize_window_for_scene(app: &ShellApp, scene: VisualScene) -> Task<Message> {
    app.window_id.map_or_else(Task::none, |window_id| {
        window::resize(window_id, visual_check_scene_window_size(scene))
    })
}

fn apply_visual_scene(app: &mut ShellApp, scene: VisualScene) {
    let preset = scene_preset(scene, &app.credentials);
    apply_visual_scene_preset(app, preset);
}

fn apply_visual_scene_preset(app: &mut ShellApp, preset: VisualScenePreset) {
    app.close_overlays();
    app.cancel_scan_runtime();

    app.networks = preset.networks;
    app.networks_signature = network::signature(&app.networks);
    app.app_language = preset.language;
    app.theme_mode = if preset.dark_mode {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    app.selected_network_id = preset
        .selected_network_id
        .filter(|network_id| app.networks.iter().any(|network| network.id == *network_id))
        .or_else(|| app.networks.first().map(|network| network.id.clone()));
    app.is_refreshing_networks = preset.is_refreshing_networks;
    app.is_scanning = preset.is_scanning;
    app.has_scanned = preset.has_scanned;
    app.scan_progress = preset.scan_progress;
    app.verify_progress = preset.verify_progress;
    app.scan_session_id = app.scan_session_id.wrapping_add(1);
    app.scan_auto_verify_enabled = false;
    app.scan_cancel_token = None;
    app.scan_task_handle = None;
    app.verify_inflight_ips.clear();
    app.verified_ips.clear();
    app.verify_enqueued_count = 0;
    app.verify_completed_count = 0;
    app.online_evidence_by_ip.clear();
    app.search_query.clear();
    app.comparison = None;
    app.viewing_history = None;
    app.live_snapshot = None;
    app.current_history_entry_id = None;
    app.pending_history_finalize = false;
    app.scan_started_at = None;
    app.scan_finished_at = None;
    app.scan_duration_ms = None;
    app.scan_network_name = None;
    app.scan_subnet = None;
    app.history = Vec::new();
    app.device_notes.clear();
    app.scan_probe_elapsed_ms = None;
    app.scan_total_targets = None;
    app.probe_info_by_ip.clear();
    app.verified_credentials_by_ip.clear();
    app.run_logs.clear();
    app.log_panel_open = true;
    app.scan_ports_input = String::from("22");
    app.scan_concurrency_input = String::from("256");
    let target_input = app
        .selected_network()
        .map(|network| network.ip_range.clone())
        .unwrap_or_default();
    app.scan_target_input = target_input;
    // Sample devices represent a finished scan, so treat their SSH port as open.
    let visual_ssh_status = if preset.has_scanned {
        SshPortProbeStatus::Open
    } else {
        SshPortProbeStatus::Unchecked
    };
    app.online_devices = preset
        .devices
        .iter()
        .cloned()
        .map(|device| LayeredScanDevice {
            device,
            ssh_port_status: visual_ssh_status,
        })
        .collect();
    app.scan_result_filter = ScanResultFilter::AllOnline;
    app.rebuild_visible_devices_from_online();
    app.selected_device_id = preset
        .selected_device_id
        .filter(|device_id| app.devices.iter().any(|device| device.id == *device_id));

    app.ssh_username = preset.ssh_username;
    app.selected_username = app
        .normalized_ssh_username()
        .filter(|username| credential::find_by_username(&app.credentials, username).is_some())
        .or_else(|| {
            preset.selected_username.filter(|username| {
                credential::find_by_username(&app.credentials, username).is_some()
            })
        });

    if let Some(username) = app.selected_username.as_ref()
        && app.ssh_username.trim().is_empty()
    {
        app.ssh_username = username.clone();
    }
    app.password = preset.password;
    app.vnc_enabled = preset.vnc_enabled;
    app.vnc_user = preset.vnc_user;
    app.vnc_password = preset.vnc_password;
    app.scan_result_filter = app.preferred_scan_result_filter();
    app.rebuild_visible_devices_from_online();

    if preset.has_scanned && !preset.is_scanning {
        seed_visual_check_context(app);
    }

    app.is_verifying = preset.is_verifying;
    app.is_connecting = false;
    app.pending_tool_action = None;
    app.pending_docker_context = None;
    app.active_quick_connect = None;
    app.connection_status = preset.connection_status;
    app.notice = preset.notice.map(|message| Notice {
        tone: NoticeTone::Warning,
        message,
    });
    app.network_dropdown_open = false;
    app.user_dropdown_open = false;
    app.active_page = AppPage::Scan;
    app.active_modal = match preset.modal {
        VisualModalPreset::None => {
            if app.selected_device_id.is_some() && preset.has_scanned && !preset.is_scanning {
                Some(ActiveModal::DeviceDetail)
            } else {
                None
            }
        }
        VisualModalPreset::Help {
            show_rustdesk_section,
        } => {
            app.help_modal_show_rustdesk = show_rustdesk_section;
            Some(ActiveModal::HelpGuide)
        }
        VisualModalPreset::Credential => {
            app.active_page = AppPage::Credentials;
            None
        }
        VisualModalPreset::Docker {
            containers,
            selected_container_id,
        } => Some(ActiveModal::DockerSelect(DockerModalState {
            selected_container_id: selected_container_id
                .filter(|container_id| containers.iter().any(|item| item.id == *container_id))
                .or_else(|| containers.first().map(|container| container.id.clone())),
            containers,
        })),
        VisualModalPreset::History => {
            app.active_page = AppPage::History;
            None
        }
    };
    app.editing_credential_username = preset
        .editing_credential_username
        .filter(|username| credential::find_by_username(&app.credentials, username).is_some());
    app.new_credential_username = preset.new_credential_username;
    app.new_credential_password = preset.new_credential_password;
    app.network_dropdown_open = preset.network_dropdown_open
        && app.active_page == AppPage::Scan
        && app.active_modal.is_none()
        && !app.networks.is_empty();
    app.user_dropdown_open = preset.user_dropdown_open
        && app.active_page == AppPage::Scan
        && app.active_modal.is_none()
        && !app.credentials.is_empty();
    app.spinner_phase = 0;
}

/// Seeds deterministic comparison data and sample history so visual checks can
/// exercise the diff badges, meta line and history modal without a live scan.
fn seed_visual_check_context(app: &mut ShellApp) {
    let now = workspace_data::now_unix();
    let network = app.selected_network().cloned();
    let network_id = network
        .as_ref()
        .map(|item| item.id.clone())
        .unwrap_or_default();
    let network_name = network
        .as_ref()
        .map(|item| item.name.clone())
        .unwrap_or_default();
    let subnet = network
        .as_ref()
        .map(|item| item.ip_range.clone())
        .unwrap_or_default();

    let current_devices = app
        .online_devices
        .iter()
        .map(|layered| workspace_data::history_device_from_layered(layered, None))
        .collect::<Vec<_>>();
    if current_devices.is_empty() {
        return;
    }

    let mut previous_devices = current_devices.clone();
    if previous_devices.len() > 1 {
        previous_devices.remove(previous_devices.len() - 1);
    }
    if let Some(first) = previous_devices.first_mut() {
        first.ssh_status = String::from("closed");
        first.verify_status = String::from("untested");
    }
    previous_devices.push(HistoryDevice {
        ip: String::from("192.168.31.99"),
        name: String::from("NAS (offline)"),
        mac_address: Some(String::from("00:11:32:AA:BB:CC")),
        identity_kind: String::from("computer"),
        device_type: String::from("server"),
        ssh_status: String::from("closed"),
        verify_status: String::from("untested"),
    });

    let previous_entry = ScanHistoryEntry {
        id: String::from("visual-previous"),
        scanned_at: now - 3600,
        duration_ms: 2140,
        network_id: network_id.clone(),
        network_name: network_name.clone(),
        subnet: subnet.clone(),
        devices: previous_devices.clone(),
    };
    let current_entry = ScanHistoryEntry {
        id: String::from("visual-current"),
        scanned_at: now,
        duration_ms: 1840,
        network_id: network_id.clone(),
        network_name: network_name.clone(),
        subnet: subnet.clone(),
        devices: current_devices.clone(),
    };
    let mut older_devices = previous_devices.clone();
    if older_devices.len() > 2 {
        older_devices.truncate(older_devices.len() - 1);
    }
    let older_entry = ScanHistoryEntry {
        id: String::from("visual-older"),
        scanned_at: now - 86_400,
        duration_ms: 2530,
        network_id,
        network_name,
        subnet: subnet.clone(),
        devices: older_devices,
    };

    app.comparison = Some(workspace_data::compute_comparison(
        &previous_entry,
        &current_devices,
    ));
    app.scan_finished_at = Some(now);
    app.scan_duration_ms = Some(1840);
    app.scan_network_name = network.as_ref().map(|item| item.name.clone());
    app.scan_subnet = network.as_ref().map(|item| item.ip_range.clone());
    app.current_history_entry_id = Some(current_entry.id.clone());
    app.history = vec![current_entry, previous_entry, older_entry];
    app.scan_probe_elapsed_ms = Some(1840);
    app.scan_total_targets = Some(508);
    if !subnet.is_empty() {
        app.scan_target_input = subnet.clone();
    }

    let banners = [
        "SSH-2.0-OpenSSH_9.6p1 Ubuntu-3ubuntu13.19",
        "SSH-2.0-OpenSSH_8.9p1 Ubuntu-3ubuntu0.10",
        "SSH-2.0-dropbear_2022.83",
        "SSH-2.0-OpenSSH_9.3",
    ];
    let device_ips = app
        .online_devices
        .iter()
        .map(|layered| layered.device.ip.clone())
        .collect::<Vec<_>>();
    for (index, ip) in device_ips.into_iter().enumerate() {
        app.probe_info_by_ip.insert(
            ip,
            HostProbeInfo {
                port: 22,
                latency_ms: 10 + (index as u32) * 7,
                banner: banners
                    .get(index % banners.len())
                    .map(|text| (*text).to_string()),
            },
        );
    }

    let now_ms = workspace_data::now_unix_millis();
    let log_texts = match app.app_language {
        ui::theme::AppLanguage::Chinese => vec![
            (
                RunLogTone::Info,
                format!("开始扫描 {subnet} · 端口 22 · 并发 256"),
            ),
            (
                RunLogTone::Info,
                String::from("网络发现与端口探测并行进行中"),
            ),
            (
                RunLogTone::Success,
                format!("发现 {} 台在线设备", app.online_devices.len()),
            ),
            (
                RunLogTone::Success,
                String::from("扫描完成：SSH 端口 22 可达"),
            ),
        ],
        ui::theme::AppLanguage::English => vec![
            (
                RunLogTone::Info,
                format!("Scan started {subnet} · ports 22 · concurrency 256"),
            ),
            (
                RunLogTone::Info,
                String::from("Neighbor discovery and port probe running in parallel"),
            ),
            (
                RunLogTone::Success,
                format!("{} online devices found", app.online_devices.len()),
            ),
            (
                RunLogTone::Success,
                String::from("Scan finished: SSH port 22 reachable"),
            ),
        ],
    };
    let log_count = log_texts.len();
    for (index, (tone, text)) in log_texts.into_iter().enumerate() {
        app.run_logs.push(super::super::state::RunLogEntry {
            time_ms: now_ms - ((log_count - index) as i64) * 420,
            tone,
            text,
        });
    }

    let verified_username = if app.ssh_username.trim().is_empty() {
        String::from("jetson")
    } else {
        app.ssh_username.clone()
    };
    let verified_password = if app.password.trim().is_empty() {
        Some(String::from("yahboom"))
    } else {
        Some(app.password.clone())
    };
    for layered in &app.online_devices {
        if layered.device.status == ssh_core::scanner::DeviceStatus::Ready {
            app.verified_credentials_by_ip.insert(
                layered.device.ip.clone(),
                ssh_core::ssh::auth::VerifyCredentialPair {
                    username: verified_username.clone(),
                    password: verified_password.clone(),
                },
            );
        }
    }

    if let Some(first) = app.online_devices.first() {
        app.device_notes.insert(
            first.device.ip.clone(),
            match app.app_language {
                ui::theme::AppLanguage::Chinese => String::from("客厅树莓派（示例备注）"),
                ui::theme::AppLanguage::English => {
                    String::from("Living-room Raspberry Pi (demo note)")
                }
            },
        );
    }
}

fn write_screenshot_png(screenshot: &window::Screenshot, output_path: &Path) -> Result<(), String> {
    let width = screenshot.size.width;
    let height = screenshot.size.height;
    let expected_len = width as usize * height as usize * 4;
    let bytes = screenshot.rgba.to_vec();

    if bytes.len() != expected_len {
        return Err(format!(
            "invalid screenshot data length: expected {expected_len}, got {}",
            bytes.len()
        ));
    }

    let image = image::RgbaImage::from_raw(width, height, bytes)
        .ok_or_else(|| String::from("failed to construct RGBA image from screenshot bytes"))?;
    image
        .save(output_path)
        .map_err(|error| format!("failed to write PNG {}: {error}", output_path.display()))
}
