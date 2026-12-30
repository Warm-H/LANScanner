//! Deterministic sample data for `--demo <scene>` screenshots.

use std::collections::HashSet;

use ssh_core::credential::Credential;
use ssh_core::network::NetworkInterface;
use ssh_core::scanner::{
    Device, DeviceStatus, LayeredScanDevice, NeighborEvidence, SshPortProbeStatus,
};
use ssh_core::ssh::auth::VerifyCredentialPair;

use crate::data::{self, HistoryDevice, ScanComparison, ScanHistoryEntry};

use super::{App, LogEntry, ProbeInfo, UpdateState};

impl App {
    pub(super) fn seed_demo(&mut self) {
        let scene = self.demo.clone().unwrap_or_default();
        let network = NetworkInterface {
            id: "wifi-0".into(),
            name: "WLAN".into(),
            ip_range: "192.168.12.0/24".into(),
            iface_type: ssh_core::network::InterfaceType::Wifi,
            local_ip: "192.168.12.47".into(),
        };
        self.networks = vec![
            network.clone(),
            NetworkInterface {
                id: "eth-1".into(),
                name: "以太网".into(),
                ip_range: "10.0.0.0/24".into(),
                iface_type: ssh_core::network::InterfaceType::Ethernet,
                local_ip: "10.0.0.8".into(),
            },
        ];
        self.selected_network_id = Some(network.id.clone());
        self.target_input = network.ip_range.clone();
        self.ports_input = "22".into();
        self.concurrency_input = "256".into();
        self.username_input = "jetson".into();
        self.password_input = "yahboom".into();
        self.vnc_enabled = true;
        self.vnc_password = "rustdesk-pass".into();
        self.credentials = vec![
            Credential {
                id: "c-jetson".into(),
                username: "jetson".into(),
                password: Some("yahboom".into()),
                is_preset: false,
                can_delete: true,
            },
            Credential {
                id: "c-root".into(),
                username: "root".into(),
                password: Some("123456".into()),
                is_preset: false,
                can_delete: true,
            },
            Credential {
                id: "c-pi".into(),
                username: "pi".into(),
                password: Some("raspberry".into()),
                is_preset: false,
                can_delete: true,
            },
        ];

        if scene == "idle" || scene == "scanning" {
            if scene == "scanning" {
                self.is_scanning = true;
                self.scan_progress = Some((102, 508));
                self.scan_total_targets = Some(508);
                self.scan_started_at = Some(data::now_unix_millis() - 1200);
                self.push_log("info", "开始扫描 192.168.12.0/24 · 端口 22 · 并发 256");
                self.push_log("info", "网络发现与端口探测并行进行中");
            }
            return;
        }

        let now = data::now_unix();
        let make_device =
            |ip: &str, name: &str, kind, dtype, status, ssh_status| LayeredScanDevice {
                device: Device {
                    id: ip.into(),
                    name: name.into(),
                    ip: ip.into(),
                    identity_kind: kind,
                    device_type: dtype,
                    status,
                },
                ssh_port_status: ssh_status,
            };
        use ssh_core::scanner::{DeviceIdentityKind as K, DeviceType as T};
        self.online_devices = vec![
            make_device(
                "192.168.12.31",
                "jetson-orin",
                K::Jetson,
                T::Server,
                DeviceStatus::Ready,
                SshPortProbeStatus::Open,
            ),
            make_device(
                "192.168.12.44",
                "ubuntu-desktop",
                K::Computer,
                T::Desktop,
                DeviceStatus::Denied,
                SshPortProbeStatus::Open,
            ),
            make_device(
                "192.168.12.58",
                "raspberrypi",
                K::RaspberryPi,
                T::Server,
                DeviceStatus::Denied,
                SshPortProbeStatus::Open,
            ),
            make_device(
                "192.168.12.77",
                "printer",
                K::Unknown,
                T::Desktop,
                DeviceStatus::Untested,
                SshPortProbeStatus::Closed,
            ),
        ];
        let banners = [
            "SSH-2.0-OpenSSH_9.6p1 Ubuntu-3ubuntu13.5",
            "SSH-2.0-OpenSSH_8.9p1 Ubuntu-3ubuntu0.10",
            "SSH-2.0-OpenSSH_9.2p1 Debian-2+deb12u2",
            "",
        ];
        let latencies = [383u32, 421, 298, 0];
        for (index, layered) in self.online_devices.clone().iter().enumerate() {
            let ip = layered.device.ip.clone();
            if layered.ssh_port_status == SshPortProbeStatus::Open {
                self.probe_info.insert(
                    ip.clone(),
                    ProbeInfo {
                        port: 22,
                        latency_ms: latencies[index],
                        banner: Some(banners[index].to_owned()),
                    },
                );
            }
            self.evidence.insert(
                ip.clone(),
                NeighborEvidence::new(
                    Some(format!("a4:5e:60:12:34:{:02x}", 10 + index)),
                    None,
                    None,
                ),
            );
        }
        self.verified_creds.insert(
            "192.168.12.31".into(),
            VerifyCredentialPair {
                username: "jetson".into(),
                password: Some("yahboom".into()),
            },
        );
        self.notes
            .insert("192.168.12.31".into(), "机器人主控（示例备注）".into());
        self.has_scanned = true;
        self.scan_total_targets = Some(508);
        self.scan_probe_elapsed_ms = Some(1834);
        self.scan_finished_at = Some(now - 120);
        self.scan_network_name = Some("WLAN".into());
        self.scan_subnet = Some("192.168.12.0/24".into());
        self.current_history_id = Some("demo-current".into());
        self.comparison = Some(ScanComparison {
            previous_scanned_at: now - 86_400,
            new_ips: HashSet::from(["192.168.12.58".to_owned()]),
            gone_devices: vec![("192.168.12.90".into(), "old-host".into())],
            changed_ips: HashSet::from(["192.168.12.44".to_owned()]),
            ssh_opened: 0,
            ssh_closed: 0,
            verify_changed: 1,
        });
        self.logs = vec![
            LogEntry {
                time_ms: (now - 5) * 1000,
                tone: "info",
                text: "开始扫描 192.168.12.0/24 · 端口 22 · 并发 256".into(),
            },
            LogEntry {
                time_ms: (now - 4) * 1000,
                tone: "info",
                text: "网络发现与端口探测并行进行中".into(),
            },
            LogEntry {
                time_ms: (now - 3) * 1000,
                tone: "success",
                text: "扫描完成：4 台在线，3 台 SSH 可达（用时 1.8 s）".into(),
            },
            LogEntry {
                time_ms: (now - 2) * 1000,
                tone: "success",
                text: "192.168.12.31 验证成功".into(),
            },
            LogEntry {
                time_ms: (now - 1) * 1000,
                tone: "error",
                text: "192.168.12.44 凭据验证失败".into(),
            },
        ];

        if scene == "verifying" {
            self.is_verifying = true;
            self.verify_progress = Some((2, 4));
            self.verify_enqueued = 4;
            self.verify_completed = 2;
        }
        if scene == "history" || scene == "credentials" {
            // keep seeded state; page chosen by frontend from demo name
        }
        self.history = vec![
            ScanHistoryEntry {
                id: "demo-current".into(),
                scanned_at: now - 120,
                duration_ms: 1834,
                network_id: "wifi-0".into(),
                network_name: "WLAN".into(),
                subnet: "192.168.12.0/24".into(),
                devices: self.build_history_devices(),
            },
            ScanHistoryEntry {
                id: "demo-prev".into(),
                scanned_at: now - 86_400,
                duration_ms: 2110,
                network_id: "wifi-0".into(),
                network_name: "WLAN".into(),
                subnet: "192.168.12.0/24".into(),
                devices: vec![
                    HistoryDevice {
                        ip: "192.168.12.31".into(),
                        name: "jetson-orin".into(),
                        mac_address: None,
                        identity_kind: "jetson".into(),
                        device_type: "server".into(),
                        ssh_status: "open".into(),
                        verify_status: "ready".into(),
                    },
                    HistoryDevice {
                        ip: "192.168.12.44".into(),
                        name: "ubuntu-desktop".into(),
                        mac_address: None,
                        identity_kind: "computer".into(),
                        device_type: "desktop".into(),
                        ssh_status: "open".into(),
                        verify_status: "ready".into(),
                    },
                    HistoryDevice {
                        ip: "192.168.12.90".into(),
                        name: "old-host".into(),
                        mac_address: None,
                        identity_kind: "unknown".into(),
                        device_type: "desktop".into(),
                        ssh_status: "open".into(),
                        verify_status: "untested".into(),
                    },
                ],
            },
            ScanHistoryEntry {
                id: "demo-old".into(),
                scanned_at: now - 172_800,
                duration_ms: 1902,
                network_id: "wifi-0".into(),
                network_name: "WLAN".into(),
                subnet: "192.168.12.0/24".into(),
                devices: vec![
                    HistoryDevice {
                        ip: "192.168.12.31".into(),
                        name: "jetson-orin".into(),
                        mac_address: None,
                        identity_kind: "jetson".into(),
                        device_type: "server".into(),
                        ssh_status: "open".into(),
                        verify_status: "untested".into(),
                    },
                    HistoryDevice {
                        ip: "192.168.12.44".into(),
                        name: "ubuntu-desktop".into(),
                        mac_address: None,
                        identity_kind: "computer".into(),
                        device_type: "desktop".into(),
                        ssh_status: "open".into(),
                        verify_status: "untested".into(),
                    },
                ],
            },
        ];
    }

    /// Sample state for `--demo update`, showing the update prompt.
    pub(super) fn seed_demo_update(&mut self) {
        self.update = UpdateState {
            status: "available",
            info: Some(crate::update::ReleaseInfo {
                tag: String::from("v0.7.1"),
                version: String::from("0.7.1"),
                name: String::from("LANScanner v0.7.1"),
                notes: String::from(
                    "## 更新内容\n\n- 内置 GitHub 加速源，检测与下载更新更快更稳\n- 无边框窗口：标题栏融入应用界面\n- 网卡刷新与连接速度优化\n- 修复若干界面细节",
                ),
                page_url: String::from("https://github.com/Warm-H/LANScanner/releases/tag/v0.7.1"),
                asset_url: Some(String::from(
                    "https://github.com/Warm-H/LANScanner/releases/download/v0.7.1/LANScanner.exe",
                )),
                asset_size: Some(5_346_304),
                sha256: None,
                source: Some(String::from("hk.gh-proxy.org 加速")),
            }),
            source: None,
            downloaded: 0,
            total: None,
            error: None,
            ..UpdateState::default()
        };
    }
}
