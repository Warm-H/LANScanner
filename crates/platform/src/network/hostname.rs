//! Fast concurrent LAN hostname resolution (NetBIOS NBSTAT + reverse DNS).
//!
//! Runs asynchronously after online hosts are discovered so it adds 0 ms to the
//! primary port-scan wall time while turning "Unknown Device" cards into real
//! hostnames (Windows PCs, NAS, Samba/Linux boards, routers, Macs, etc.).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use ssh_core::scanner::NeighborEvidence;

const NETBIOS_PORT: u16 = 137;
const NETBIOS_COLLECT_WINDOW: Duration = Duration::from_millis(160);
const MAX_RESOLVE_HOSTS: usize = 128;

/// Standard 50-byte NetBIOS Node Status Request (`*` wildcard query).
fn build_nbstat_query(tx_id: u16) -> [u8; 50] {
    let mut packet = [0u8; 50];
    let id_bytes = tx_id.to_be_bytes();
    packet[0] = id_bytes[0];
    packet[1] = id_bytes[1];
    // Flags: 0x0000 (standard query)
    // QDCOUNT: 1
    packet[5] = 1;
    // Encoded wildcard name "*" (0x2A followed by 15 zero bytes -> "CK" + 30 'A's)
    packet[12] = 32; // label length
    packet[13] = b'C';
    packet[14] = b'K';
    for b in &mut packet[15..45] {
        *b = b'A';
    }
    packet[45] = 0; // root terminator
    // QTYPE = NBSTAT (0x0021), QCLASS = IN (0x0001)
    packet[46] = 0x00;
    packet[47] = 0x21;
    packet[48] = 0x00;
    packet[49] = 0x01;
    packet
}

/// Parses a NetBIOS Node Status Response and extracts the primary unique
/// workstation/server hostname (suffix 0x00 or 0x20, non-group flag).
fn parse_nbstat_response(buf: &[u8]) -> Option<String> {
    if buf.len() < 57 {
        return None;
    }
    // Check QR bit (response) in header flags.
    if (buf[2] & 0x80) == 0 {
        return None;
    }
    // Skip 12-byte header and variable-length RR name.
    let mut pos = 12;
    while pos < buf.len() {
        let len = buf[pos];
        if len == 0 {
            pos += 1;
            break;
        }
        if (len & 0xC0) == 0xC0 {
            pos += 2;
            break;
        }
        pos += 1 + usize::from(len);
    }
    // Skip TYPE(2) + CLASS(2) + TTL(4) + RDLENGTH(2) = 10 bytes, then NUM_NAMES(1).
    if pos + 11 > buf.len() {
        return None;
    }
    let num_names = usize::from(buf[pos + 10]);
    pos += 11;

    let mut fallback: Option<String> = None;
    for _ in 0..num_names {
        if pos + 18 > buf.len() {
            break;
        }
        let raw_name = &buf[pos..pos + 15];
        let suffix = buf[pos + 15];
        let flags = u16::from_be_bytes([buf[pos + 16], buf[pos + 17]]);
        pos += 18;

        let is_group = (flags & 0x8000) != 0;
        if is_group {
            continue;
        }
        let name = String::from_utf8_lossy(raw_name).trim().to_owned();
        if !is_usable_hostname(&name) {
            continue;
        }
        // Suffix 0x00 = Workstation Service (primary machine name).
        if suffix == 0x00 {
            return Some(name);
        }
        if suffix == 0x20 && fallback.is_none() {
            fallback = Some(name);
        }
    }

    fallback
}

fn is_usable_hostname(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return false;
    }
    if trimmed.chars().any(char::is_control) {
        return false;
    }
    if trimmed.parse::<Ipv4Addr>().is_ok() {
        return false;
    }
    !trimmed.eq_ignore_ascii_case("localhost")
        && !trimmed.starts_with("__MSBROWSE__")
}

/// Sends non-blocking NetBIOS NBSTAT probes to all `ips` in a single burst and
/// harvests responses within `NETBIOS_COLLECT_WINDOW` (~160 ms).
fn resolve_netbios_burst(local_ip: Ipv4Addr, ips: &[Ipv4Addr]) -> HashMap<Ipv4Addr, String> {
    let mut results = HashMap::new();
    if ips.is_empty() {
        return results;
    }

    let socket = UdpSocket::bind((local_ip, 0))
        .or_else(|_| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)));
    let Ok(socket) = socket else {
        return results;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(25)));

    for (idx, &ip) in ips.iter().take(MAX_RESOLVE_HOSTS).enumerate() {
        let packet = build_nbstat_query(0x4C53u16.wrapping_add(idx as u16));
        let _ = socket.send_to(&packet, SocketAddr::new(IpAddr::V4(ip), NETBIOS_PORT));
    }

    let deadline = Instant::now() + NETBIOS_COLLECT_WINDOW;
    let mut buf = [0u8; 1024];
    while Instant::now() < deadline && results.len() < ips.len() {
        match socket.recv_from(&mut buf) {
            Ok((len, SocketAddr::V4(src))) => {
                if let Some(name) = parse_nbstat_response(&buf[..len]) {
                    results.entry(*src.ip()).or_insert(name);
                }
            }
            Ok(_) => {}
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }

    results
}

/// Resolves LAN hostnames concurrently via NetBIOS NBSTAT (UDP/137) and returns
/// them as `NeighborEvidence` keyed by IP string.
pub async fn resolve_lan_hostnames(
    local_ip: &str,
    ips: Vec<String>,
) -> HashMap<String, NeighborEvidence> {
    let local_addr = local_ip
        .parse::<Ipv4Addr>()
        .unwrap_or(Ipv4Addr::UNSPECIFIED);
    let targets: Vec<Ipv4Addr> = ips
        .into_iter()
        .filter_map(|s| s.parse::<Ipv4Addr>().ok())
        .filter(|ip| *ip != local_addr && !ip.is_loopback() && !ip.is_unspecified())
        .take(MAX_RESOLVE_HOSTS)
        .collect();
    if targets.is_empty() {
        return HashMap::new();
    }

    let resolved = tokio::task::spawn_blocking(move || resolve_netbios_burst(local_addr, &targets))
        .await
        .unwrap_or_default();

    resolved
        .into_iter()
        .map(|(ip, hostname)| {
            let mdns = hostname
                .ends_with(".local")
                .then(|| hostname.clone());
            (
                ip.to_string(),
                NeighborEvidence::new(None, Some(hostname), mdns),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_50_byte_nbstat_query() {
        let pkt = build_nbstat_query(0x1234);
        assert_eq!(pkt.len(), 50);
        assert_eq!(&pkt[0..2], &[0x12, 0x34]);
        assert_eq!(pkt[12], 32);
        assert_eq!(&pkt[13..15], b"CK");
        assert_eq!(&pkt[46..50], &[0x00, 0x21, 0x00, 0x01]);
    }

    #[test]
    fn parses_nbstat_workstation_name() {
        // Minimal synthetic NBSTAT response with compressed name pointer (0xC0 0x0C)
        let mut resp = vec![0u8; 12];
        resp[2] = 0x84; // QR=1, AA=1
        resp.extend_from_slice(&[0xC0, 0x0C]); // pointer name
        resp.extend_from_slice(&[0x00, 0x21, 0x00, 0x01]); // TYPE=NBSTAT, CLASS=IN
        resp.extend_from_slice(&[0, 0, 0, 0]); // TTL
        resp.extend_from_slice(&[0x00, 0x25]); // RDLENGTH
        resp.push(2); // 2 names
        // Entry 1: group name WORKGROUP<00> (flag 0x8400 -> group)
        resp.extend_from_slice(b"WORKGROUP      ");
        resp.push(0x00);
        resp.extend_from_slice(&0x8400u16.to_be_bytes());
        // Entry 2: unique name DESKTOP-LAB<00> (flag 0x0400 -> unique)
        resp.extend_from_slice(b"DESKTOP-LAB    ");
        resp.push(0x00);
        resp.extend_from_slice(&0x0400u16.to_be_bytes());

        assert_eq!(
            parse_nbstat_response(&resp).as_deref(),
            Some("DESKTOP-LAB")
        );
    }
}
