use ssh_core::network::{InterfaceType, NetworkInterface};
use ui::theme::AppLanguage;

/// Keywords that identify virtual adapters or tunnel/VPN interfaces which
/// usually do not contain regular LAN hosts.
const VIRTUAL_KEYWORDS: [&str; 22] = [
    "vmware",
    "vmnet",
    "virtualbox",
    "vbox",
    "hyper-v",
    "vethernet",
    "docker",
    "br-",
    "bridge",
    "loopback",
    "tailscale",
    "zerotier",
    "wireguard",
    "wintun",
    "utun",
    "tunnel",
    "clash",
    "mihomo",
    "sing-box",
    "proxy",
    "vpn",
    "meta",
];

fn fingerprint(network: &NetworkInterface) -> String {
    format!("{} {}", network.id, network.name).to_ascii_lowercase()
}

fn prefix_len(network: &NetworkInterface) -> Option<u8> {
    network
        .ip_range
        .rsplit_once('/')
        .and_then(|(_, prefix)| prefix.trim().parse::<u8>().ok())
}

fn is_benchmark_range(local_ip: &str) -> bool {
    let mut octets = local_ip.split('.').filter_map(|part| part.parse::<u8>().ok());
    matches!((octets.next(), octets.next()), (Some(198), Some(18 | 19)))
}

fn is_private_ipv4(local_ip: &str) -> bool {
    let octets: Vec<u8> = local_ip
        .split('.')
        .filter_map(|part| part.parse::<u8>().ok())
        .collect();
    if octets.len() != 4 {
        return false;
    }
    octets[0] == 10
        || (octets[0] == 172 && (16..=31).contains(&octets[1]))
        || (octets[0] == 192 && octets[1] == 168)
}

pub(crate) fn network_is_tunnel_like(network: &NetworkInterface) -> bool {
    if network.iface_type == InterfaceType::Docker {
        return true;
    }
    let fingerprint = fingerprint(network);
    if VIRTUAL_KEYWORDS
        .iter()
        .any(|keyword| fingerprint.contains(keyword))
    {
        return true;
    }
    if is_benchmark_range(&network.local_ip) {
        return true;
    }
    // Tiny point-to-point subnets (/30 and /31) are almost always tunnel links.
    prefix_len(network).is_some_and(|prefix| prefix >= 30)
}

/// Higher score means a better default candidate for LAN scanning.
pub(crate) fn network_scan_priority(network: &NetworkInterface) -> i32 {
    let mut score = match network.iface_type {
        InterfaceType::Wifi => 300,
        InterfaceType::Ethernet => 280,
        InterfaceType::Other => 120,
        InterfaceType::Docker => 40,
    };

    if network_is_tunnel_like(network) {
        score -= 220;
    }
    if is_private_ipv4(&network.local_ip) {
        score += 20;
    }
    match prefix_len(network) {
        Some(prefix) if prefix <= 24 => score += 25,
        Some(prefix) if prefix >= 30 => score -= 80,
        Some(_) => score += 5,
        None => {}
    }

    score
}

pub(crate) fn sort_networks_for_display(networks: Vec<NetworkInterface>) -> Vec<NetworkInterface> {
    let mut sorted = networks;
    sorted.sort_by(|left, right| {
        network_scan_priority(right)
            .cmp(&network_scan_priority(left))
            .then_with(|| left.id.cmp(&right.id))
    });
    sorted
}

pub(crate) fn preferred_network_id(networks: &[NetworkInterface]) -> Option<String> {
    networks
        .iter()
        .max_by(|left, right| {
            network_scan_priority(left)
                .cmp(&network_scan_priority(right))
                .then_with(|| right.id.cmp(&left.id))
        })
        .map(|network| network.id.clone())
}

/// A short one-line hint shown below the scan button in the scan card.
pub(crate) fn network_footer_text(
    network: &NetworkInterface,
    language: AppLanguage,
) -> (String, bool) {
    if network_is_tunnel_like(network) {
        let text = match language {
            AppLanguage::Chinese => String::from("虚拟/隧道网卡可能不包含局域网设备，建议切换到 Wi-Fi 或以太网"),
            AppLanguage::English => String::from(
                "Virtual/Tunnel adapter may not reach LAN devices. Prefer Wi-Fi or Ethernet.",
            ),
        };
        return (text, true);
    }

    let text = match language {
        AppLanguage::Chinese => format!("本机 {} · 网段 {}", network.local_ip, network.ip_range),
        AppLanguage::English => format!("Local {} · Subnet {}", network.local_ip, network.ip_range),
    };
    (text, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(id: &str, iface_type: InterfaceType, local_ip: &str, range: &str) -> NetworkInterface {
        NetworkInterface {
            id: id.to_owned(),
            name: id.to_owned(),
            ip_range: range.to_owned(),
            iface_type,
            local_ip: local_ip.to_owned(),
        }
    }

    #[test]
    fn physical_lan_adapter_is_preferred_over_tunnel_and_virtual_adapters() {
        let networks = vec![
            iface("GoingMerry", InterfaceType::Other, "198.18.0.1", "198.18.0.0/30"),
            iface(
                "VMware Network Adapter VMnet1",
                InterfaceType::Other,
                "192.168.133.1",
                "192.168.133.0/24",
            ),
            iface("WLAN", InterfaceType::Wifi, "192.168.12.47", "192.168.12.0/24"),
            iface("以太网", InterfaceType::Ethernet, "192.168.2.44", "192.168.2.0/24"),
        ];
        let sorted = sort_networks_for_display(networks);
        assert_eq!(sorted[0].id, "WLAN");
        assert_eq!(sorted[1].id, "以太网");
        let preferred = preferred_network_id(&sorted).unwrap();
        assert_eq!(preferred, "WLAN");
        assert!(!network_is_tunnel_like(&sorted[0]));
        assert!(network_is_tunnel_like(&sorted[2]));
        assert!(network_is_tunnel_like(&sorted[3]));
    }

    #[test]
    fn tunnel_like_detection_handles_point_to_point_and_benchmark_ranges() {
        let tunnel = iface("meta0", InterfaceType::Other, "198.18.0.1", "198.18.0.0/30");
        let tiny = iface("ppp0", InterfaceType::Other, "10.8.0.2", "10.8.0.0/30");
        assert!(network_is_tunnel_like(&tunnel));
        assert!(network_is_tunnel_like(&tiny));
        let lan = iface("eth0", InterfaceType::Ethernet, "10.0.0.5", "10.0.0.0/24");
        assert!(!network_is_tunnel_like(&lan));
    }

    #[test]
    fn footer_marks_warning_for_tunnel_and_subnet_info_for_lan() {
        let tunnel = iface("GoingMerry", InterfaceType::Other, "198.18.0.1", "198.18.0.0/30");
        let (_, warning) = network_footer_text(&tunnel, AppLanguage::Chinese);
        assert!(warning);

        let lan = iface("WLAN", InterfaceType::Wifi, "192.168.12.47", "192.168.12.0/24");
        let (text, warning) = network_footer_text(&lan, AppLanguage::Chinese);
        assert!(!warning);
        assert!(text.contains("192.168.12.47"));
        assert!(text.contains("192.168.12.0/24"));
    }
}
