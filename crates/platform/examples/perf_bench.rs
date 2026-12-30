use std::time::Instant;

use lanscanner_platform as platform;
use ssh_core::network;
use ssh_core::scanner::{
    DEFAULT_SWEEP_CONCURRENCY, DEFAULT_SWEEP_TIMEOUT, PortScanConfig, ScanEvent,
    scan_hosts_ports_streaming,
};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() {
    platform::network::ensure_registered();

    let t0 = Instant::now();
    let ifaces = network::detect_interfaces().await;
    let detect_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[1] Native Win32 detect_interfaces: {:.2} ms ({} adapters)",
        detect_ms,
        ifaces.len()
    );
    for iface in &ifaces {
        println!("    - {} | {} | local={}", iface.name, iface.ip_range, iface.local_ip);
    }

    let t_tools = Instant::now();
    let tools = [
        ("VS Code", platform::app_finder::find_vscode()),
        ("MobaXterm", platform::app_finder::find_mobaxterm()),
        ("VNC Viewer", platform::app_finder::find_vncviewer()),
        ("RustDesk", platform::app_finder::find_rustdesk()),
    ];
    println!(
        "[1.5] Native tool discovery (zero PowerShell): {:.2} ms",
        t_tools.elapsed().as_secs_f64() * 1000.0
    );
    for (name, found) in tools {
        println!("    - {name:<10}: {:?}", found);
    }

    let Some(target_iface) = ifaces
        .iter()
        .find(|i| {
            matches!(
                i.iface_type,
                network::InterfaceType::Wifi | network::InterfaceType::Ethernet
            )
        })
        .or_else(|| ifaces.first())
    else {
        println!("No usable interface detected.");
        return;
    };

    let t_arp = Instant::now();
    let (arp_ips, _) =
        platform::network::snapshot_subnet_neighbors(&target_iface.local_ip, &target_iface.ip_range)
            .await;
    println!(
        "[2] Native Win32 GetIpNetTable2 snapshot: {:.2} ms ({} cached neighbors in {})",
        t_arp.elapsed().as_secs_f64() * 1000.0,
        arp_ips.len(),
        target_iface.ip_range
    );

    for (label, ports) in [
        ("Single-port (22)", vec![22]),
        ("Multi-port (22,2222,80,443,3389)", vec![22, 2222, 80, 443, 3389]),
    ] {
        let local_ip = target_iface.local_ip.clone();
        let subnet = target_iface.ip_range.clone();
        let started = Instant::now();

        let prime = {
            let local_ip = local_ip.clone();
            let subnet = subnet.clone();
            tokio::spawn(async move {
                platform::network::prime_subnet_neighbors(&local_ip, &subnet).await;
            })
        };

        let first_finding_ms = std::sync::Arc::new(std::sync::Mutex::new(None::<f64>));
        let first_clone = std::sync::Arc::clone(&first_finding_ms);
        let local_ip_alive = local_ip.clone();
        let subnet_alive = subnet.clone();

        let report = scan_hosts_ports_streaming(
            PortScanConfig {
                local_ip: local_ip.clone(),
                subnet: subnet.clone(),
                ports,
                concurrency: DEFAULT_SWEEP_CONCURRENCY,
                timeout: DEFAULT_SWEEP_TIMEOUT,
            },
            move || async move {
                let _ = prime.await;
                let (ips, _) = platform::network::snapshot_subnet_neighbors(
                    &local_ip_alive,
                    &subnet_alive,
                )
                .await;
                ips
            },
            move |ev| {
                if let ScanEvent::Finding(_) = ev {
                    let mut guard = first_clone.lock().unwrap();
                    if guard.is_none() {
                        *guard = Some(started.elapsed().as_secs_f64() * 1000.0);
                    }
                }
            },
            CancellationToken::new(),
        )
        .await;

        let total_ms = started.elapsed().as_secs_f64() * 1000.0;
        let first_str = first_finding_ms
            .lock()
            .unwrap()
            .map(|ms| format!("{ms:.1} ms"))
            .unwrap_or_else(|| String::from("n/a"));

        println!(
            "[3] {label} on {}: total={total_ms:.1} ms | first_finding={first_str} | open_hosts={} | findings={}",
            subnet,
            report.open_hosts.len(),
            report.findings.len()
        );
    }
}
