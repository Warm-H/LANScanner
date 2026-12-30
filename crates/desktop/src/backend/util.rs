//! Pure helper functions for scan parsing, formatting and device ordering.

use std::collections::HashMap;

use ssh_core::network::NetworkInterface;
use ssh_core::scanner::{DeviceStatus, HostProbeFinding, LayeredScanDevice, SshPortProbeStatus};

use super::{DEFAULT_CONCURRENCY, Lang, ProbeInfo};

pub(super) fn iface_key(network: &NetworkInterface) -> &'static str {
    match network.iface_type {
        ssh_core::network::InterfaceType::Wifi => "wifi",
        ssh_core::network::InterfaceType::Ethernet => "ethernet",
        ssh_core::network::InterfaceType::Docker => "docker",
        ssh_core::network::InterfaceType::Other => "other",
    }
}

pub(super) fn status_key(status: DeviceStatus) -> &'static str {
    match status {
        DeviceStatus::Ready => "ready",
        DeviceStatus::Denied => "denied",
        DeviceStatus::Error => "error",
        DeviceStatus::Untested => "untested",
    }
}

pub(super) fn ssh_status_key(status: SshPortProbeStatus) -> &'static str {
    match status {
        SshPortProbeStatus::Open => "open",
        SshPortProbeStatus::Closed => "closed",
        SshPortProbeStatus::Unchecked => "unchecked",
    }
}

/// Ordering for the host list: recently connected devices first (newest on
/// top), then verified hosts, then other SSH-reachable hosts, then the rest.
pub(super) fn device_sort_key(
    recent_connected: &[String],
    index: usize,
    layered: &LayeredScanDevice,
) -> (u8, usize) {
    let ip = layered.device.ip.as_str();
    if let Some(position) = recent_connected.iter().position(|item| item == ip) {
        return (0, position);
    }
    match layered.device.status {
        DeviceStatus::Ready => (1, index),
        _ if layered.ssh_port_status == SshPortProbeStatus::Open => (2, index),
        _ => (3, index),
    }
}

pub(super) fn split_tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    for part in text.split([',', '，', ';', '；', '\n']) {
        let token = part.trim();
        if !token.is_empty() && !tokens.iter().any(|existing| existing == token) {
            tokens.push(token.to_owned());
        }
    }
    tokens
}

pub(super) fn subnet_host_count(subnet: ipnet::Ipv4Net) -> u64 {
    let total = 1u64 << (32 - u32::from(subnet.prefix_len()));
    if subnet.prefix_len() >= 31 {
        total
    } else {
        total.saturating_sub(2)
    }
}

pub(super) fn parse_ports(lang: Lang, text: &str) -> Result<Vec<u16>, String> {
    let mut ports = Vec::new();
    for part in text.split([',', '，', ' ', ';', '；', '\n']) {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        let Ok(port) = token.parse::<u16>() else {
            return Err(match lang {
                Lang::Chinese => format!("端口“{token}”无效，请输入 1-65535 的数字"),
                Lang::English => format!("Invalid port \"{token}\". Use 1-65535."),
            });
        };
        if port == 0 {
            return Err(lang.t("端口 0 无效", "Port 0 is invalid").to_owned());
        }
        if !ports.contains(&port) {
            ports.push(port);
        }
    }
    if ports.is_empty() {
        return Err(lang
            .t(
                "请至少填写一个 SSH 端口，例如 22",
                "Enter at least one SSH port, e.g. 22",
            )
            .to_owned());
    }
    if ports.len() > 8 {
        return Err(lang
            .t(
                "最多同时扫描 8 个端口",
                "Up to 8 ports can be scanned at once",
            )
            .to_owned());
    }
    Ok(ports)
}

pub(super) fn parse_concurrency(lang: Lang, text: &str) -> Result<usize, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_CONCURRENCY);
    }
    let Ok(value) = trimmed.parse::<usize>() else {
        return Err(lang
            .t(
                "并发数必须是 1-2048 之间的整数",
                "Concurrency must be an integer between 1 and 2048",
            )
            .to_owned());
    };
    if !(1..=2048).contains(&value) {
        return Err(lang
            .t(
                "并发数超出范围，请输入 1-2048",
                "Concurrency out of range. Enter 1-2048",
            )
            .to_owned());
    }
    Ok(value)
}

pub(super) fn merge_probe_finding(
    map: &mut HashMap<String, ProbeInfo>,
    finding: &HostProbeFinding,
) {
    let candidate = ProbeInfo {
        port: finding.port,
        latency_ms: finding.latency_ms,
        banner: finding.banner.clone(),
    };
    let priority = |info: &ProbeInfo| (u8::from(info.port != 22), info.port, info.latency_ms);
    match map.get(&finding.ip) {
        Some(existing) if priority(existing) <= priority(&candidate) => {}
        _ => {
            map.insert(finding.ip.clone(), candidate);
        }
    }
}

pub(super) fn open_external(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let mut command = std::process::Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
        platform::process::hide_console_window(&mut command);
        let _ = command.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ssh_core::scanner::Device;

    #[test]
    fn parses_ports_with_mixed_separators_and_dedupes() {
        let ports = parse_ports(Lang::Chinese, "22, 2222，22; 8022").unwrap();
        assert_eq!(ports, vec![22, 2222, 8022]);
    }

    #[test]
    fn rejects_invalid_ports() {
        assert!(parse_ports(Lang::Chinese, "abc").is_err());
        assert!(parse_ports(Lang::English, "0").is_err());
        assert!(parse_ports(Lang::Chinese, "  , ; ").is_err());
        assert!(parse_ports(Lang::English, "1,2,3,4,5,6,7,8,9").is_err());
    }

    #[test]
    fn parses_concurrency_with_default_and_bounds() {
        assert_eq!(parse_concurrency(Lang::Chinese, "").unwrap(), 512);
        assert_eq!(parse_concurrency(Lang::English, " 128 ").unwrap(), 128);
        assert_eq!(parse_concurrency(Lang::Chinese, "2048").unwrap(), 2048);
        assert!(parse_concurrency(Lang::Chinese, "0").is_err());
        assert!(parse_concurrency(Lang::English, "2049").is_err());
        assert!(parse_concurrency(Lang::Chinese, "many").is_err());
    }

    #[test]
    fn splits_and_dedupes_credential_tokens() {
        assert_eq!(
            split_tokens("root, admin，root; pi\n"),
            vec!["root", "admin", "pi"]
        );
        assert!(split_tokens("  ,; ").is_empty());
    }

    #[test]
    fn device_sort_key_prefers_connected_then_verified_then_ssh_ready() {
        let make = |ip: &str, status: DeviceStatus, ssh: SshPortProbeStatus| LayeredScanDevice {
            device: Device {
                id: ip.into(),
                name: ip.into(),
                ip: ip.into(),
                identity_kind: ssh_core::scanner::DeviceIdentityKind::Unknown,
                device_type: ssh_core::scanner::DeviceType::Desktop,
                status,
            },
            ssh_port_status: ssh,
        };
        let devices = [
            make(
                "192.168.1.10",
                DeviceStatus::Denied,
                SshPortProbeStatus::Open,
            ),
            make(
                "192.168.1.11",
                DeviceStatus::Untested,
                SshPortProbeStatus::Closed,
            ),
            make(
                "192.168.1.12",
                DeviceStatus::Ready,
                SshPortProbeStatus::Open,
            ),
            make(
                "192.168.1.13",
                DeviceStatus::Untested,
                SshPortProbeStatus::Open,
            ),
        ];
        let recent = vec![String::from("192.168.1.10")];
        let mut order: Vec<usize> = (0..devices.len()).collect();
        order.sort_by_key(|index| device_sort_key(&recent, *index, &devices[*index]));
        assert_eq!(order, vec![0, 2, 3, 1]);
    }

    #[test]
    fn subnet_host_count_excludes_network_and_broadcast() {
        assert_eq!(subnet_host_count("192.168.1.0/24".parse().unwrap()), 254);
        assert_eq!(subnet_host_count("192.168.1.0/30".parse().unwrap()), 2);
        assert_eq!(subnet_host_count("192.168.1.1/32".parse().unwrap()), 1);
    }
}
