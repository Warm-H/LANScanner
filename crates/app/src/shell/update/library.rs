use std::collections::HashMap;

use iced::Task;
use ssh_core::scanner::{compare_devices_by_ip, SshPortProbeStatus};
use ui::theme::AppLanguage;

use crate::message::Message;
use crate::workspace_data;

use super::super::ShellApp;
use super::super::state::{ActiveModal, Notice, NoticeTone};
use super::scan as scan_update;

pub(super) fn handle_open_history_modal(app: &mut ShellApp) -> Task<Message> {
    if app.is_scanning || app.is_verifying || app.is_connecting {
        return Task::none();
    }
    app.close_overlays();
    app.active_modal = Some(ActiveModal::ScanHistory);
    Task::none()
}

pub(super) fn handle_close_history_modal(app: &mut ShellApp) -> Task<Message> {
    if matches!(app.active_modal, Some(ActiveModal::ScanHistory)) {
        app.active_modal = None;
    }
    Task::none()
}

pub(super) fn handle_view_history_entry(app: &mut ShellApp, entry_id: String) -> Task<Message> {
    let Some(index) = app.history.iter().position(|entry| entry.id == entry_id) else {
        return Task::none();
    };
    let entry = app.history[index].clone();

    // Keep the live results around so the user can jump back at any time.
    if app.viewing_history.is_none() && app.live_snapshot.is_none() {
        app.live_snapshot = Some(scan_update::capture_live_snapshot(app));
    }

    let previous = app.history[index + 1..]
        .iter()
        .find(|other| other.network_id == entry.network_id && other.subnet == entry.subnet)
        .cloned();
    let comparison = previous
        .as_ref()
        .map(|previous| workspace_data::compute_comparison(previous, &entry.devices));

    let mut online_devices = entry
        .devices
        .iter()
        .map(workspace_data::layered_from_history_device)
        .collect::<Vec<_>>();
    online_devices.sort_by(|left, right| compare_devices_by_ip(&left.device, &right.device));

    app.online_evidence_by_ip = workspace_data::evidence_from_history(&entry);
    app.online_devices = online_devices;
    app.has_scanned = true;
    app.scan_result_filter = super::super::ScanResultFilter::AllOnline;
    app.selected_device_id = None;
    app.search_query.clear();
    app.comparison = comparison;
    app.scan_finished_at = Some(entry.scanned_at);
    app.scan_duration_ms = Some(entry.duration_ms);
    app.scan_network_name = Some(entry.network_name.clone());
    app.scan_subnet = Some(entry.subnet.clone());
    app.viewing_history = Some(entry);
    app.active_modal = None;
    scan_update::rebuild_visible_devices_from_online(app);

    Task::none()
}

pub(super) fn handle_exit_history_view(app: &mut ShellApp) -> Task<Message> {
    scan_update::exit_history_view(app);
    Task::none()
}

pub(super) fn handle_delete_history_entry(app: &mut ShellApp, entry_id: String) -> Task<Message> {
    let Some(index) = app.history.iter().position(|entry| entry.id == entry_id) else {
        return Task::none();
    };
    app.history.remove(index);
    let viewing_deleted = app
        .viewing_history
        .as_ref()
        .is_some_and(|entry| entry.id == entry_id);
    if viewing_deleted {
        scan_update::exit_history_view(app);
    }
    if let Err(error) = workspace_data::save_history(&app.history) {
        app.set_notice(Notice {
            tone: NoticeTone::Error,
            message: error,
        });
    } else {
        app.set_notice(Notice {
            tone: NoticeTone::Success,
            message: match app.app_language {
                AppLanguage::Chinese => String::from("已删除该条扫描记录"),
                AppLanguage::English => String::from("Scan history entry deleted"),
            },
        });
    }
    Task::none()
}

pub(super) fn handle_export_results(app: &mut ShellApp) -> Task<Message> {
    if app.devices.is_empty() {
        app.set_notice(Notice {
            tone: NoticeTone::Warning,
            message: localize(
                app.app_language,
                "当前没有可导出的设备结果，请先完成一次扫描。",
                "There are no device results to export yet. Run a scan first.",
            ),
        });
        return Task::none();
    }

    let ssh_by_ip = app
        .online_devices
        .iter()
        .map(|layered| (layered.device.ip.clone(), layered.ssh_port_status))
        .collect::<HashMap<String, SshPortProbeStatus>>();
    let new_ips = app
        .comparison
        .as_ref()
        .map(|comparison| comparison.new_ips.clone());
    let csv = workspace_data::build_csv(
        &app.devices,
        &ssh_by_ip,
        &app.online_evidence_by_ip,
        &app.device_notes,
        app.app_language,
        new_ips.as_ref(),
    );

    let path = workspace_data::export_directory().join(workspace_data::export_file_name());
    match std::fs::write(&path, csv) {
        Ok(()) => {
            let count = app.devices.len();
            app.set_notice(Notice {
                tone: NoticeTone::Success,
                message: match app.app_language {
                    AppLanguage::Chinese => {
                        format!("已导出 {count} 台设备到 {}", path.display())
                    }
                    AppLanguage::English => {
                        format!("Exported {count} devices to {}", path.display())
                    }
                },
            });
        }
        Err(error) => {
            app.set_notice(Notice {
                tone: NoticeTone::Error,
                message: match app.app_language {
                    AppLanguage::Chinese => format!("导出失败：{error}"),
                    AppLanguage::English => format!("Export failed: {error}"),
                },
            });
        }
    }
    Task::none()
}

pub(super) fn handle_set_search_query(app: &mut ShellApp, query: String) -> Task<Message> {
    if app.search_query != query {
        app.search_query = query;
        scan_update::rebuild_visible_devices_from_online(app);
    }
    Task::none()
}

pub(super) fn handle_clear_search(app: &mut ShellApp) -> Task<Message> {
    if !app.search_query.is_empty() {
        app.search_query.clear();
        scan_update::rebuild_visible_devices_from_online(app);
    }
    Task::none()
}

pub(super) fn handle_set_device_note(app: &mut ShellApp, ip: String, note: String) -> Task<Message> {
    let trimmed = note.trim();
    if trimmed.is_empty() {
        if app.device_notes.remove(&ip).is_none() {
            return Task::none();
        }
    } else if app.device_notes.get(&ip).map(String::as_str) != Some(trimmed) {
        app.device_notes.insert(ip, trimmed.to_owned());
    } else {
        return Task::none();
    }

    if let Err(error) = workspace_data::save_notes(&app.device_notes) {
        app.set_notice(Notice {
            tone: NoticeTone::Error,
            message: error,
        });
    }
    scan_update::rebuild_visible_devices_from_online(app);
    Task::none()
}

pub(super) fn handle_copy_device_ip(app: &mut ShellApp, ip: String) -> Task<Message> {
    app.set_notice(Notice {
        tone: NoticeTone::Success,
        message: match app.app_language {
            AppLanguage::Chinese => format!("已复制 IP：{ip}"),
            AppLanguage::English => format!("Copied IP: {ip}"),
        },
    });
    iced::clipboard::write(ip)
}

fn localize(language: AppLanguage, chinese: &'static str, english: &'static str) -> String {
    match language {
        AppLanguage::Chinese => chinese.to_owned(),
        AppLanguage::English => english.to_owned(),
    }
}
