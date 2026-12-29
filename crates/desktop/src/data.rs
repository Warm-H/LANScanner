//! Persistence and data helpers for scan history, device notes, repeat-scan
//! comparison and CSV export.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use crate::backend::Lang as AppLanguage;
use chrono::{Local, TimeZone};
use serde::{Deserialize, Serialize};
use ssh_core::credential::store;
use ssh_core::scanner::{
    Device, DeviceIdentityKind, DeviceStatus, DeviceType, LayeredScanDevice, NeighborEvidence,
    SshPortProbeStatus,
};

const HISTORY_FILE: &str = "scan_history.json";
const NOTES_FILE: &str = "device_notes.json";
pub const HISTORY_LIMIT: usize = 30;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct HistoryFile {
    #[serde(default)]
    entries: Vec<ScanHistoryEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct NotesFile {
    #[serde(default)]
    notes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanHistoryEntry {
    pub id: String,
    pub scanned_at: i64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub network_id: String,
    #[serde(default)]
    pub network_name: String,
    #[serde(default)]
    pub subnet: String,
    #[serde(default)]
    pub devices: Vec<HistoryDevice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryDevice {
    pub ip: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mac_address: Option<String>,
    #[serde(default)]
    pub identity_kind: String,
    #[serde(default)]
    pub device_type: String,
    #[serde(default)]
    pub ssh_status: String,
    #[serde(default)]
    pub verify_status: String,
}

impl ScanHistoryEntry {
    pub fn ssh_open_count(&self) -> usize {
        self.devices
            .iter()
            .filter(|device| device.ssh_status == SSH_OPEN)
            .count()
    }

    pub fn verified_count(&self) -> usize {
        self.devices
            .iter()
            .filter(|device| device.verify_status == VERIFY_READY)
            .count()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanComparison {
    pub previous_scanned_at: i64,
    pub new_ips: HashSet<String>,
    pub gone_devices: Vec<(String, String)>,
    pub changed_ips: HashSet<String>,
    pub ssh_opened: usize,
    pub ssh_closed: usize,
    pub verify_changed: usize,
}

impl ScanComparison {
    pub fn has_differences(&self) -> bool {
        !self.new_ips.is_empty() || !self.gone_devices.is_empty() || !self.changed_ips.is_empty()
    }
}

const SSH_OPEN: &str = "open";
const SSH_CLOSED: &str = "closed";
const SSH_UNCHECKED: &str = "unchecked";

const VERIFY_UNTESTED: &str = "untested";
const VERIFY_READY: &str = "ready";
const VERIFY_DENIED: &str = "denied";
const VERIFY_ERROR: &str = "error";

pub fn identity_kind_key(kind: DeviceIdentityKind) -> &'static str {
    match kind {
        DeviceIdentityKind::RaspberryPi => "raspberry_pi",
        DeviceIdentityKind::Jetson => "jetson",
        DeviceIdentityKind::Computer => "computer",
        DeviceIdentityKind::Unknown => "unknown",
    }
}

pub fn identity_kind_from_key(key: &str) -> DeviceIdentityKind {
    match key {
        "raspberry_pi" => DeviceIdentityKind::RaspberryPi,
        "jetson" => DeviceIdentityKind::Jetson,
        "computer" => DeviceIdentityKind::Computer,
        _ => DeviceIdentityKind::Unknown,
    }
}

pub fn device_type_key(device_type: DeviceType) -> &'static str {
    match device_type {
        DeviceType::Laptop => "laptop",
        DeviceType::Server => "server",
        DeviceType::Desktop => "desktop",
    }
}

pub fn device_type_from_key(key: &str) -> DeviceType {
    match key {
        "laptop" => DeviceType::Laptop,
        "server" => DeviceType::Server,
        _ => DeviceType::Desktop,
    }
}

pub fn ssh_status_key(status: SshPortProbeStatus) -> &'static str {
    match status {
        SshPortProbeStatus::Open => SSH_OPEN,
        SshPortProbeStatus::Closed => SSH_CLOSED,
        SshPortProbeStatus::Unchecked => SSH_UNCHECKED,
    }
}

pub fn ssh_status_from_key(key: &str) -> SshPortProbeStatus {
    match key {
        SSH_OPEN => SshPortProbeStatus::Open,
        SSH_CLOSED => SshPortProbeStatus::Closed,
        _ => SshPortProbeStatus::Unchecked,
    }
}

pub fn verify_status_key(status: DeviceStatus) -> &'static str {
    match status {
        DeviceStatus::Untested => VERIFY_UNTESTED,
        DeviceStatus::Ready => VERIFY_READY,
        DeviceStatus::Denied => VERIFY_DENIED,
        DeviceStatus::Error => VERIFY_ERROR,
    }
}

pub fn verify_status_from_key(key: &str) -> DeviceStatus {
    match key {
        VERIFY_READY => DeviceStatus::Ready,
        VERIFY_DENIED => DeviceStatus::Denied,
        VERIFY_ERROR => DeviceStatus::Error,
        _ => DeviceStatus::Untested,
    }
}

pub fn history_device_from_layered(
    layered: &LayeredScanDevice,
    evidence: Option<&NeighborEvidence>,
) -> HistoryDevice {
    let device = &layered.device;
    HistoryDevice {
        ip: device.ip.clone(),
        name: device.name.clone(),
        mac_address: evidence.and_then(|item| item.mac_address.clone()),
        identity_kind: identity_kind_key(device.identity_kind).to_owned(),
        device_type: device_type_key(device.device_type).to_owned(),
        ssh_status: ssh_status_key(layered.ssh_port_status).to_owned(),
        verify_status: verify_status_key(device.status).to_owned(),
    }
}

pub fn layered_from_history_device(item: &HistoryDevice) -> LayeredScanDevice {
    let ssh_port_status = ssh_status_from_key(&item.ssh_status);
    LayeredScanDevice {
        device: Device {
            id: item.ip.clone(),
            name: if item.name.trim().is_empty() {
                String::from("Unknown Device")
            } else {
                item.name.clone()
            },
            ip: item.ip.clone(),
            identity_kind: identity_kind_from_key(&item.identity_kind),
            device_type: device_type_from_key(&item.device_type),
            status: verify_status_from_key(&item.verify_status),
        },
        ssh_port_status,
    }
}

pub fn evidence_from_history(entry: &ScanHistoryEntry) -> HashMap<String, NeighborEvidence> {
    let mut evidence = HashMap::new();
    for item in &entry.devices {
        if item.mac_address.is_some() {
            evidence.insert(
                item.ip.clone(),
                NeighborEvidence::new(item.mac_address.clone(), None, None),
            );
        }
    }
    evidence
}

pub fn compute_comparison(
    previous: &ScanHistoryEntry,
    current_devices: &[HistoryDevice],
) -> ScanComparison {
    let previous_by_ip: HashMap<&str, &HistoryDevice> = previous
        .devices
        .iter()
        .map(|device| (device.ip.as_str(), device))
        .collect();
    let current_by_ip: HashMap<&str, &HistoryDevice> = current_devices
        .iter()
        .map(|device| (device.ip.as_str(), device))
        .collect();

    let mut comparison = ScanComparison {
        previous_scanned_at: previous.scanned_at,
        ..ScanComparison::default()
    };

    for device in current_devices {
        match previous_by_ip.get(device.ip.as_str()) {
            None => {
                comparison.new_ips.insert(device.ip.clone());
            }
            Some(old) => {
                let was_open = old.ssh_status == SSH_OPEN;
                let is_open = device.ssh_status == SSH_OPEN;
                let mut changed = false;
                if was_open != is_open {
                    changed = true;
                    if is_open {
                        comparison.ssh_opened += 1;
                    } else {
                        comparison.ssh_closed += 1;
                    }
                }
                if old.verify_status != device.verify_status {
                    changed = true;
                    comparison.verify_changed += 1;
                }
                if changed {
                    comparison.changed_ips.insert(device.ip.clone());
                }
            }
        }
    }

    for old in &previous.devices {
        if !current_by_ip.contains_key(old.ip.as_str()) {
            comparison
                .gone_devices
                .push((old.ip.clone(), old.name.clone()));
        }
    }
    comparison
        .gone_devices
        .sort_by(|left, right| compare_ip_strings(&left.0, &right.0));

    comparison
}

fn compare_ip_strings(left: &str, right: &str) -> std::cmp::Ordering {
    match (
        left.parse::<std::net::Ipv4Addr>(),
        right.parse::<std::net::Ipv4Addr>(),
    ) {
        (Ok(left), Ok(right)) => left.octets().cmp(&right.octets()),
        _ => left.cmp(right),
    }
}

pub fn now_unix() -> i64 {
    Local::now().timestamp()
}

pub fn now_unix_millis() -> i64 {
    Local::now().timestamp_millis()
}

pub fn make_history_id() -> String {
    let now = Local::now();
    format!(
        "{}-{}",
        now.timestamp_millis(),
        now.timestamp_subsec_nanos()
    )
}

pub fn format_time_full(timestamp: i64) -> String {
    Local
        .timestamp_opt(timestamp, 0)
        .single()
        .map(|time| time.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| String::from("--"))
}

pub fn format_time_hms(timestamp_ms: i64) -> String {
    Local
        .timestamp_millis_opt(timestamp_ms)
        .single()
        .map(|time| time.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| String::from("--:--:--"))
}

pub fn format_duration(duration_ms: u64) -> String {
    if duration_ms < 1000 {
        format!("{duration_ms} ms")
    } else {
        format!("{:.1} s", duration_ms as f64 / 1000.0)
    }
}

fn data_dir() -> Result<PathBuf, String> {
    store::ensure_data_dir().map_err(|error| format!("无法创建数据目录：{error}"))
}

pub fn load_history() -> Result<Vec<ScanHistoryEntry>, String> {
    let path = data_dir()?.join(HISTORY_FILE);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("读取扫描历史失败：{error}")),
    };
    let parsed: HistoryFile =
        serde_json::from_str(&raw).map_err(|error| format!("解析扫描历史失败：{error}"))?;
    Ok(parsed.entries)
}

pub fn save_history(entries: &[ScanHistoryEntry]) -> Result<(), String> {
    let path = data_dir()?.join(HISTORY_FILE);
    let payload = HistoryFile {
        entries: entries.to_vec(),
    };
    let json = serde_json::to_string_pretty(&payload)
        .map_err(|error| format!("序列化扫描历史失败：{error}"))?;
    fs::write(&path, json).map_err(|error| format!("保存扫描历史失败：{error}"))
}

pub fn load_notes() -> Result<BTreeMap<String, String>, String> {
    let path = data_dir()?.join(NOTES_FILE);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(format!("读取设备备注失败：{error}")),
    };
    let parsed: NotesFile =
        serde_json::from_str(&raw).map_err(|error| format!("解析设备备注失败：{error}"))?;
    Ok(parsed
        .notes
        .into_iter()
        .filter(|(_, note)| !note.trim().is_empty())
        .collect())
}

pub fn save_notes(notes: &BTreeMap<String, String>) -> Result<(), String> {
    let path = data_dir()?.join(NOTES_FILE);
    let payload = NotesFile {
        notes: notes.clone(),
    };
    let json = serde_json::to_string_pretty(&payload)
        .map_err(|error| format!("序列化设备备注失败：{error}"))?;
    fs::write(&path, json).map_err(|error| format!("保存设备备注失败：{error}"))
}

pub fn export_directory() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from));
    if let Some(home) = home {
        let downloads = home.join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        if home.is_dir() {
            return home;
        }
    }
    std::env::temp_dir()
}

pub fn export_file_name() -> String {
    format!("LANScanner-{}.csv", Local::now().format("%Y%m%d-%H%M%S"))
}

pub fn build_csv(
    devices: &[Device],
    ssh_by_ip: &HashMap<String, SshPortProbeStatus>,
    evidence_by_ip: &HashMap<String, NeighborEvidence>,
    notes: &BTreeMap<String, String>,
    language: AppLanguage,
    new_ips: Option<&HashSet<String>>,
) -> String {
    let headers: [&str; 8] = match language {
        AppLanguage::Chinese => [
            "IP 地址",
            "设备名称",
            "MAC 地址",
            "设备类型",
            "SSH 端口",
            "凭据验证",
            "设备备注",
            "对比标记",
        ],
        AppLanguage::English => [
            "IP Address",
            "Device Name",
            "MAC Address",
            "Device Type",
            "SSH Port",
            "Credential Check",
            "Note",
            "Diff",
        ],
    };

    let mut output = String::from("\u{feff}");
    output.push_str(
        &headers
            .iter()
            .map(|header| csv_escape(header))
            .collect::<Vec<_>>()
            .join(","),
    );
    output.push_str("\r\n");

    for device in devices {
        let mac = evidence_by_ip
            .get(device.ip.as_str())
            .and_then(|evidence| evidence.mac_address.clone())
            .unwrap_or_default();
        let note = notes
            .get(device.ip.as_str())
            .map(String::as_str)
            .unwrap_or_default();
        let diff = if new_ips.is_some_and(|set| set.contains(device.ip.as_str())) {
            match language {
                AppLanguage::Chinese => "新增",
                AppLanguage::English => "New",
            }
        } else {
            ""
        }
        .to_owned();
        let row = [
            device.ip.clone(),
            device.name.clone(),
            mac,
            identity_label(device.identity_kind, language).to_owned(),
            ssh_port_label(
                language,
                ssh_by_ip
                    .get(device.ip.as_str())
                    .copied()
                    .unwrap_or(SshPortProbeStatus::Unchecked),
            )
            .to_owned(),
            verify_label(device.status, language).to_owned(),
            note.to_owned(),
            diff,
        ];
        output.push_str(
            &row.iter()
                .map(|cell| csv_escape(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        output.push_str("\r\n");
    }

    output
}

fn identity_label(kind: DeviceIdentityKind, language: AppLanguage) -> &'static str {
    match kind {
        DeviceIdentityKind::RaspberryPi => "Raspberry Pi",
        DeviceIdentityKind::Jetson => "NVIDIA Jetson",
        DeviceIdentityKind::Computer => match language {
            AppLanguage::Chinese => "计算机",
            AppLanguage::English => "Computer",
        },
        DeviceIdentityKind::Unknown => match language {
            AppLanguage::Chinese => "未知设备",
            AppLanguage::English => "Unknown Device",
        },
    }
}

fn ssh_port_label(language: AppLanguage, status: SshPortProbeStatus) -> &'static str {
    match (status, language) {
        (SshPortProbeStatus::Open, AppLanguage::Chinese) => "22 开放",
        (SshPortProbeStatus::Open, AppLanguage::English) => "22 Open",
        (SshPortProbeStatus::Closed, AppLanguage::Chinese) => "22 未开放",
        (SshPortProbeStatus::Closed, AppLanguage::English) => "22 Closed",
        (SshPortProbeStatus::Unchecked, AppLanguage::Chinese) => "未探测",
        (SshPortProbeStatus::Unchecked, AppLanguage::English) => "Unchecked",
    }
}

fn verify_label(status: DeviceStatus, language: AppLanguage) -> &'static str {
    match (status, language) {
        (DeviceStatus::Ready, AppLanguage::Chinese) => "验证成功",
        (DeviceStatus::Ready, AppLanguage::English) => "Ready",
        (DeviceStatus::Denied, AppLanguage::Chinese) => "验证失败",
        (DeviceStatus::Denied, AppLanguage::English) => "Denied",
        (DeviceStatus::Error, AppLanguage::Chinese) => "验证异常",
        (DeviceStatus::Error, AppLanguage::English) => "Error",
        (DeviceStatus::Untested, AppLanguage::Chinese) => "未检测",
        (DeviceStatus::Untested, AppLanguage::English) => "Untested",
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(ip: &str, ssh: SshPortProbeStatus, status: DeviceStatus) -> LayeredScanDevice {
        LayeredScanDevice {
            device: Device {
                id: ip.to_owned(),
                name: format!("device-{ip}"),
                ip: ip.to_owned(),
                identity_kind: DeviceIdentityKind::Unknown,
                device_type: DeviceType::Desktop,
                status,
            },
            ssh_port_status: ssh,
        }
    }

    fn entry(id: &str, devices: Vec<LayeredScanDevice>) -> ScanHistoryEntry {
        ScanHistoryEntry {
            id: id.to_owned(),
            scanned_at: 1_700_000_000,
            duration_ms: 1200,
            network_id: String::from("wlan"),
            network_name: String::from("WiFi"),
            subnet: String::from("192.168.1.0/24"),
            devices: devices
                .iter()
                .map(|item| history_device_from_layered(item, None))
                .collect(),
        }
    }

    #[test]
    fn history_json_roundtrip_preserves_devices() {
        let entries = vec![entry(
            "a",
            vec![
                device("192.168.1.2", SshPortProbeStatus::Open, DeviceStatus::Ready),
                device(
                    "192.168.1.3",
                    SshPortProbeStatus::Closed,
                    DeviceStatus::Untested,
                ),
            ],
        )];
        let json = serde_json::to_string(&HistoryFile {
            entries: entries.clone(),
        })
        .unwrap();
        let parsed: HistoryFile = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.entries, entries);
        let restored = layered_from_history_device(&parsed.entries[0].devices[0]);
        assert_eq!(restored.ssh_port_status, SshPortProbeStatus::Open);
        assert_eq!(restored.device.status, DeviceStatus::Ready);
    }

    #[test]
    fn comparison_reports_new_gone_and_changed_devices() {
        let previous = entry(
            "old",
            vec![
                device(
                    "192.168.1.2",
                    SshPortProbeStatus::Closed,
                    DeviceStatus::Untested,
                ),
                device(
                    "192.168.1.3",
                    SshPortProbeStatus::Open,
                    DeviceStatus::Untested,
                ),
                device("192.168.1.9", SshPortProbeStatus::Open, DeviceStatus::Ready),
            ],
        );
        let current = vec![
            device("192.168.1.2", SshPortProbeStatus::Open, DeviceStatus::Ready),
            device(
                "192.168.1.3",
                SshPortProbeStatus::Closed,
                DeviceStatus::Untested,
            ),
            device(
                "192.168.1.5",
                SshPortProbeStatus::Open,
                DeviceStatus::Untested,
            ),
        ];
        let current_history: Vec<_> = current
            .iter()
            .map(|item| history_device_from_layered(item, None))
            .collect();
        let comparison = compute_comparison(&previous, &current_history);

        assert!(comparison.new_ips.contains("192.168.1.5"));
        assert!(!comparison.new_ips.contains("192.168.1.2"));
        assert_eq!(
            comparison.gone_devices,
            vec![(
                String::from("192.168.1.9"),
                String::from("device-192.168.1.9")
            )]
        );
        assert!(comparison.changed_ips.contains("192.168.1.2"));
        assert!(comparison.changed_ips.contains("192.168.1.3"));
        assert_eq!(comparison.ssh_opened, 1);
        assert_eq!(comparison.ssh_closed, 1);
        assert_eq!(comparison.verify_changed, 1);
        assert!(comparison.has_differences());
    }

    #[test]
    fn csv_export_escapes_special_characters_and_includes_bom() {
        let mut evidence = HashMap::new();
        evidence.insert(
            String::from("192.168.1.2"),
            NeighborEvidence::new(Some(String::from("AA:BB:CC:DD:EE:FF")), None, None),
        );
        let mut notes = BTreeMap::new();
        notes.insert(String::from("192.168.1.2"), String::from("desk, \"main\""));
        let devices = vec![Device {
            id: String::from("192.168.1.2"),
            name: String::from("Board \"A\""),
            ip: String::from("192.168.1.2"),
            identity_kind: DeviceIdentityKind::RaspberryPi,
            device_type: DeviceType::Server,
            status: DeviceStatus::Ready,
        }];
        let ssh_by_ip = HashMap::from([(String::from("192.168.1.2"), SshPortProbeStatus::Open)]);
        let csv = build_csv(
            &devices,
            &ssh_by_ip,
            &evidence,
            &notes,
            AppLanguage::Chinese,
            None,
        );
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("\"Board \"\"A\"\"\""));
        assert!(csv.contains("\"desk, \"\"main\"\"\""));
        assert!(csv.contains("AA:BB:CC:DD:EE:FF"));
        assert!(csv.contains("22 开放"));
    }
}
