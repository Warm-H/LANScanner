#![allow(unsafe_code)]

//! Native Win32 networking backend (zero PowerShell child processes).
//!
//! Replaces legacy `powershell Get-NetIPAddress` / `netsh wlan` / `Get-NetNeighbor`
//! invocations (~1500-4000 ms) with direct IP Helper & Native Wi-Fi API calls
//! (~1-3 ms total).

use std::collections::HashMap;
use std::ffi::c_void;
use std::net::Ipv4Addr;

use ssh_core::network::{InterfaceType, NetworkInterface};
use ssh_core::scanner::NeighborEvidence;
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS, HANDLE, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, GetIpNetTable2, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
    IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH, MIB_IPNET_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, wlan_interface_state_connected,
    wlan_interface_state_disconnected, wlan_intf_opcode_current_connection,
};
use windows::Win32::Networking::WinSock::{
    AF_INET, NL_NEIGHBOR_STATE, NlnsIncomplete, NlnsUnreachable, SOCKADDR_IN,
};

use super::{NeighborEvidenceRow, WifiAvailability, WifiObservation};

/// Enumerates active IPv4 network adapters using Win32 `GetAdaptersAddresses`
/// combined with `WlanEnumInterfaces`/`WlanQueryInterface` for Wi-Fi SSIDs.
pub(super) fn detect_windows_interfaces_native() -> Vec<NetworkInterface> {
    let wifi_by_guid = collect_wifi_observations_by_guid();
    let mut buf_len: u32 = 32 * 1024;
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;

    let mut buffer = vec![0u8; buf_len as usize];
    for _ in 0..4 {
        let ret = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET.0),
                flags,
                None,
                Some(buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
                &mut buf_len,
            )
        };
        if ret == ERROR_SUCCESS.0 {
            break;
        }
        if ret == ERROR_BUFFER_OVERFLOW.0 {
            buffer.resize(buf_len as usize, 0);
            continue;
        }
        return Vec::new();
    }

    let mut interfaces = Vec::new();
    let mut ptr = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();

    while !ptr.is_null() {
        let adapter = unsafe { &*ptr };
        ptr = adapter.Next;

        if adapter.OperStatus != IfOperStatusUp {
            continue;
        }
        if adapter.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
            continue;
        }

        let friendly = unsafe { pwstr_to_string(adapter.FriendlyName.0) }.unwrap_or_default();
        let description = unsafe { pwstr_to_string(adapter.Description.0) }.unwrap_or_default();
        let adapter_guid = unsafe { pstr_to_string(adapter.AdapterName.0) }
            .unwrap_or_default()
            .to_ascii_uppercase();

        let iface_type = classify_adapter(adapter.IfType, &friendly, &description);

        let wifi_obs = wifi_by_guid.get(&adapter_guid);
        let preferred_name = match iface_type {
            InterfaceType::Wifi => match wifi_obs {
                Some(WifiObservation {
                    availability: WifiAvailability::ExplicitlyUnavailable,
                    ..
                }) => continue,
                Some(WifiObservation {
                    ssid: Some(ssid), ..
                }) => Some(ssid.as_str()),
                _ => None,
            },
            _ => None,
        };

        let mut unicast_ptr = adapter.FirstUnicastAddress;
        while !unicast_ptr.is_null() {
            let unicast = unsafe { &*unicast_ptr };
            unicast_ptr = unicast.Next;

            let sa_ptr = unicast.Address.lpSockaddr;
            if sa_ptr.is_null() {
                continue;
            }
            let sa_family = unsafe { (*sa_ptr).sa_family };
            if sa_family != AF_INET {
                continue;
            }
            let sin = unsafe { &*(sa_ptr.cast::<SOCKADDR_IN>()) };
            let octets = unsafe { sin.sin_addr.S_un.S_un_b };
            let ip = Ipv4Addr::new(octets.s_b1, octets.s_b2, octets.s_b3, octets.s_b4);
            let prefix = unicast.OnLinkPrefixLength;

            let raw_id = if !friendly.is_empty() {
                friendly.as_str()
            } else if !description.is_empty() {
                description.as_str()
            } else {
                adapter_guid.as_str()
            };

            if let Some(iface) = super::build_interface(
                raw_id,
                raw_id,
                &ip.to_string(),
                prefix,
                iface_type,
                preferred_name,
            ) {
                interfaces.push(iface);
            }
        }
    }

    super::dedupe_interfaces(interfaces)
}

/// Reads the OS IPv4 ARP / neighbor cache directly via `GetIpNetTable2`.
/// Typically completes in < 0.5 ms (vs ~800-1500 ms for `powershell Get-NetNeighbor`).
pub(super) fn collect_windows_neighbor_rows_native() -> Vec<NeighborEvidenceRow> {
    let mut table_ptr: *mut MIB_IPNET_TABLE2 = std::ptr::null_mut();
    let status = unsafe { GetIpNetTable2(AF_INET, &mut table_ptr) };
    if status != NO_ERROR || table_ptr.is_null() {
        return Vec::new();
    }

    let mut rows = Vec::new();
    unsafe {
        let count = (*table_ptr).NumEntries as usize;
        let first_row = (*table_ptr).Table.as_ptr();
        let slice = std::slice::from_raw_parts(first_row, count);

        for row in slice {
            if !is_usable_neighbor_state(row.State) {
                continue;
            }
            let sin = row.Address.Ipv4;
            let octets = sin.sin_addr.S_un.S_un_b;
            let ip = Ipv4Addr::new(octets.s_b1, octets.s_b2, octets.s_b3, octets.s_b4);
            if ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_broadcast()
            {
                continue;
            }

            let mac_len = row.PhysicalAddressLength as usize;
            if mac_len != 6 {
                continue;
            }
            let mac = &row.PhysicalAddress[..6];
            if mac == [0, 0, 0, 0, 0, 0] || mac == [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF] {
                continue;
            }
            // Skip multicast MAC addresses (LSB of first octet == 1).
            if (mac[0] & 0x01) != 0 {
                continue;
            }

            let mac_str = format!(
                "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
            );
            rows.push(NeighborEvidenceRow {
                ip: ip.to_string(),
                evidence: NeighborEvidence::new(Some(mac_str), None, None),
            });
        }

        FreeMibTable(table_ptr.cast::<c_void>());
    }

    rows
}

#[allow(non_upper_case_globals)]
fn is_usable_neighbor_state(state: NL_NEIGHBOR_STATE) -> bool {
    state != NlnsUnreachable && state != NlnsIncomplete
}

fn classify_adapter(if_type: u32, friendly: &str, description: &str) -> InterfaceType {
    let combined = format!("{} {}", friendly, description).to_ascii_lowercase();
    if combined.contains("docker")
        || combined.contains("vethernet")
        || combined.contains("wsl")
        || combined.contains("hyper-v")
        || combined.contains("br-")
    {
        return InterfaceType::Docker;
    }
    if combined.contains("vmware")
        || combined.contains("virtualbox")
        || combined.contains("tap-")
        || combined.contains("wintun")
        || combined.contains("tailscale")
        || combined.contains("zerotier")
        || combined.contains("mihomo")
        || combined.contains("clash")
        || combined.contains("flclash")
    {
        return InterfaceType::Other;
    }
    if if_type == IF_TYPE_IEEE80211 {
        return InterfaceType::Wifi;
    }
    if if_type == IF_TYPE_ETHERNET_CSMACD {
        return InterfaceType::Ethernet;
    }
    super::classify_interface(friendly)
}

fn collect_wifi_observations_by_guid() -> HashMap<String, WifiObservation> {
    let mut map = HashMap::new();
    let mut negotiated_version: u32 = 0;
    let mut handle = HANDLE::default();

    let open_res = unsafe { WlanOpenHandle(2, None, &mut negotiated_version, &mut handle) };
    if open_res != ERROR_SUCCESS.0 {
        return map;
    }

    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    let enum_res = unsafe { WlanEnumInterfaces(handle, None, &mut list_ptr) };
    if enum_res == ERROR_SUCCESS.0 && !list_ptr.is_null() {
        unsafe {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let first = (*list_ptr).InterfaceInfo.as_ptr();
            let infos = std::slice::from_raw_parts(first, count);

            for info in infos {
                let guid_str = format_guid(&info.InterfaceGuid);
                if info.isState == wlan_interface_state_disconnected {
                    map.insert(
                        guid_str,
                        WifiObservation {
                            availability: WifiAvailability::ExplicitlyUnavailable,
                            ssid: None,
                        },
                    );
                    continue;
                }

                if info.isState == wlan_interface_state_connected {
                    let ssid = query_wlan_ssid(handle, &info.InterfaceGuid);
                    map.insert(
                        guid_str,
                        WifiObservation {
                            availability: WifiAvailability::Connected,
                            ssid,
                        },
                    );
                }
            }

            WlanFreeMemory(list_ptr.cast::<c_void>());
        }
    }

    unsafe {
        let _ = WlanCloseHandle(handle, None);
    }
    map
}

unsafe fn query_wlan_ssid(
    handle: HANDLE,
    guid: &windows::core::GUID,
) -> Option<String> {
    let mut data_size: u32 = 0;
    let mut data_ptr: *mut c_void = std::ptr::null_mut();

    let res = unsafe {
        WlanQueryInterface(
            handle,
            guid,
            wlan_intf_opcode_current_connection,
            None,
            &mut data_size,
            &mut data_ptr,
            None,
        )
    };
    if res != ERROR_SUCCESS.0 || data_ptr.is_null() {
        return None;
    }

    let ssid = unsafe {
        let attrs = &*(data_ptr.cast::<WLAN_CONNECTION_ATTRIBUTES>());
        let raw_ssid = &attrs.wlanAssociationAttributes.dot11Ssid;
        let len = (raw_ssid.uSSIDLength as usize).min(raw_ssid.ucSSID.len());
        let bytes = &raw_ssid.ucSSID[..len];
        let text = String::from_utf8_lossy(bytes).trim().to_owned();
        WlanFreeMemory(data_ptr);
        text
    };

    if super::is_valid_ssid(&ssid) {
        Some(super::normalize_wifi_name(&ssid))
    } else {
        None
    }
}

fn format_guid(guid: &windows::core::GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4[0],
        guid.data4[1],
        guid.data4[2],
        guid.data4[3],
        guid.data4[4],
        guid.data4[5],
        guid.data4[6],
        guid.data4[7],
    )
}

unsafe fn pwstr_to_string(ptr: *const u16) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 1024 {
            break;
        }
    }
    if len == 0 {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    Some(String::from_utf16_lossy(slice))
}

unsafe fn pstr_to_string(ptr: *const u8) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 256 {
            break;
        }
    }
    if len == 0 {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    Some(String::from_utf8_lossy(slice).into_owned())
}
