use std::time::{Duration, Instant};

use lanscanner_core::scanner::{PortScanConfig, scan_hosts_ports};
use tokio_util::sync::CancellationToken;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let subnet = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| String::from("192.168.12.0/24"));
    let local_ip = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| String::from("192.168.12.47"));
    let ports = args
        .get(3)
        .cloned()
        .unwrap_or_else(|| String::from("22,2222"))
        .split(',')
        .filter_map(|value| value.trim().parse::<u16>().ok())
        .collect::<Vec<_>>();
    let concurrency = args
        .get(4)
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(256);
    let timeout_ms = args
        .get(5)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(380);
    let repeats = args
        .get(6)
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(3);

    for run in 1..=repeats {
        let config = PortScanConfig {
            local_ip: local_ip.clone(),
            subnet: subnet.clone(),
            ports: ports.clone(),
            concurrency,
            timeout: Duration::from_millis(timeout_ms),
        };
        let started = Instant::now();
        let report = scan_hosts_ports(config, |_, _| {}, CancellationToken::new()).await;
        let elapsed = started.elapsed();
        println!(
            "run {run}: {} ms · candidates {} · open hosts {} · findings {} · retry {}",
            elapsed.as_millis(),
            report.candidate_hosts.len(),
            report.open_hosts.len(),
            report.findings.len(),
            report.retry_exhausted_hosts.len()
        );
        for finding in &report.findings {
            println!(
                "  {}:{} {} ms banner={}",
                finding.ip,
                finding.port,
                finding.latency_ms,
                finding.banner.as_deref().unwrap_or("-")
            );
        }
    }
}
