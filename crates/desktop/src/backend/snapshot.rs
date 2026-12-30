//! JSON snapshot of the backend state that is pushed to the web frontend.

use serde_json::{Value, json};

use ssh_core::scanner::{LayeredScanDevice, SshPortProbeStatus};

use crate::data;
use crate::update;

use super::util::{device_sort_key, iface_key, ssh_status_key, status_key};
use super::{App, Lang};

impl App {
    pub(super) fn build_state(&self) -> Value {
        let update_info = self.update.info.as_ref();
        let update_state = json!({
            "status": self.update.status,
            "current": update::current_version(),
            "latest": update_info.map(|info| info.version.clone()),
            "tag": update_info.map(|info| info.tag.clone()),
            "name": update_info.map(|info| info.name.clone()),
            "notes": update_info.map(|info| info.notes.clone()),
            "page_url": update_info.map(|info| info.page_url.clone()),
            "has_asset": update_info.is_some_and(|info| info.asset_url.is_some()),
            "check_source": update_info.and_then(|info| info.source.clone()),
            "source": self.update.source,
            "downloaded": self.update.downloaded,
            "total": self.update.total,
            "error": self.update.error,
            "auto_check": self.update.auto_check,
            "last_checked_at": self.update.last_checked_at,
        });
        let networks: Vec<Value> = self
            .networks
            .iter()
            .map(|network| {
                json!({
                    "id": network.id,
                    "name": network.name,
                    "ip_range": network.ip_range,
                    "local_ip": network.local_ip,
                    "iface": iface_key(network),
                })
            })
            .collect();

        let credentials: Vec<Value> = self
            .credentials
            .iter()
            .map(|credential| {
                json!({
                    "id": credential.id,
                    "username": credential.username,
                    "has_password": credential.password.as_deref().is_some_and(|p| !p.trim().is_empty()),
                    "password": credential.password,
                    "can_delete": credential.can_delete,
                })
            })
            .collect();

        let mut ordered_devices: Vec<(usize, &LayeredScanDevice)> =
            self.online_devices.iter().enumerate().collect();
        ordered_devices.sort_by_key(|(index, layered)| {
            device_sort_key(&self.recent_connected, *index, layered)
        });
        let devices: Vec<Value> = ordered_devices
            .into_iter()
            .map(|(_, layered)| {
                let device = &layered.device;
                let ip = device.ip.as_str();
                let probe = self.probe_info.get(ip);
                let verified = self.verified_creds.get(ip);
                let ssh_open =
                    probe.is_some() || layered.ssh_port_status == SshPortProbeStatus::Open;
                let port = probe.map(|info| info.port).or_else(|| {
                    (layered.ssh_port_status == SshPortProbeStatus::Open).then_some(22)
                });
                json!({
                    "ip": device.ip,
                    "name": device.name,
                    "kind": data::identity_kind_key(device.identity_kind),
                    "type": data::device_type_key(device.device_type),
                    "status": status_key(device.status),
                    "ssh_open": ssh_open,
                    "ssh_status": ssh_status_key(layered.ssh_port_status),
                    "port": port,
                    "latency": probe.map(|info| info.latency_ms),
                    "banner": probe.and_then(|info| info.banner.clone()),
                    "verified_username": verified.map(|pair| pair.username.clone()),
                    "verified_password": verified.and_then(|pair| pair.password.clone()),
                    "note": self.notes.get(ip).cloned().unwrap_or_default(),
                    "mac": self.evidence.get(ip).and_then(|e| e.mac_address.clone()),
                    "diff": self.diff_key(ip),
                })
            })
            .collect();

        let history: Vec<Value> = self
            .history
            .iter()
            .map(|entry| {
                json!({
                    "id": entry.id,
                    "time_text": data::format_time_full(entry.scanned_at),
                    "scanned_at": entry.scanned_at,
                    "network_name": entry.network_name,
                    "subnet": entry.subnet,
                    "device_count": entry.devices.len(),
                    "ssh_count": entry.ssh_open_count(),
                    "verified_count": entry.verified_count(),
                    "duration_text": data::format_duration(entry.duration_ms),
                    "is_current": self.current_history_id.as_deref() == Some(entry.id.as_str()),
                    "is_viewing": self
                        .viewing_history
                        .as_ref()
                        .is_some_and(|viewing| viewing.id == entry.id),
                })
            })
            .collect();

        let logs: Vec<Value> = self
            .logs
            .iter()
            .map(|entry| {
                json!({
                    "time": data::format_time_hms(entry.time_ms),
                    "tone": entry.tone,
                    "text": entry.text,
                })
            })
            .collect();

        let avg_latency = if self.probe_info.is_empty() {
            None
        } else {
            let total: u64 = self
                .probe_info
                .values()
                .map(|info| u64::from(info.latency_ms))
                .sum();
            Some((total / self.probe_info.len() as u64) as u32)
        };

        let docker = self.docker.as_ref().map(|view| {
            json!({
                "ip": view.ip,
                "selected": view.selected,
                "containers": view.containers.iter().map(|c| json!({
                    "id": c.id,
                    "name": c.name,
                    "image": c.image,
                    "status": c.status,
                    "is_running": c.is_running,
                })).collect::<Vec<_>>(),
            })
        });

        json!({
            "demo": self.demo,
            "lang": match self.lang { Lang::Chinese => "zh", Lang::English => "en" },
            "networks": networks,
            "selected_network": self.selected_network_id,
            "is_refreshing": self.is_refreshing,
            "target": self.target_input,
            "ports": self.ports_input,
            "concurrency": self.concurrency_input,
            "username": self.username_input,
            "password": self.password_input,
            "vnc_enabled": self.vnc_enabled,
            "vnc_password": self.vnc_password,
            "credentials": credentials,
            "notes_ready": true,
            "is_scanning": self.is_scanning,
            "is_verifying": self.is_verifying,
            "is_connecting": self.is_connecting,
            "connection_status": self.connection_status,
            "active_launcher": self.active_launcher.as_ref().map(|(ip, key)| json!({"ip": ip, "key": key})),
            "scan_progress": self.scan_progress.map(|(s, t)| json!([s, t])),
            "verify_progress": self.verify_progress.map(|(s, t)| json!([s, t])),
            "has_scanned": self.has_scanned,
            "devices": devices,
            "online_count": self.online_devices.len(),
            "avg_latency": avg_latency,
            "elapsed_ms": self.scan_probe_elapsed_ms.or(self.scan_duration_ms),
            "total_targets": self.scan_total_targets,
            "comparison": self.comparison.as_ref().map(|c| json!({
                "new": c.new_ips.len(),
                "gone": c.gone_devices.len(),
                "changed": c.changed_ips.len(),
                "has_diff": c.has_differences(),
            })),
            "history": history,
            "viewing_history": self.viewing_history.as_ref().map(|entry| json!({
                "id": entry.id,
                "title": format!("{} · {} · {}", entry.network_name, entry.subnet, data::format_time_full(entry.scanned_at)),
                "device_count": entry.devices.len(),
            })),
            "logs": logs,
            "notice": self.notice.as_ref().map(|n| json!({"tone": n.tone, "message": n.message, "seq": n.seq})),
            "docker": docker,
            "update": update_state,
        })
    }

    pub(super) fn diff_key(&self, ip: &str) -> Option<&'static str> {
        let comparison = self.comparison.as_ref()?;
        if comparison.new_ips.contains(ip) {
            Some("new")
        } else if comparison.changed_ips.contains(ip) {
            Some("changed")
        } else {
            None
        }
    }
}
