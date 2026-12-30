use std::collections::HashSet;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ipnet::Ipv4Net;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpSocket, TcpStream};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

pub const SSH_PORT: u16 = 22;
/// Upper bound for a full-subnet TCP sweep. Very large CIDRs are rejected by
/// the caller; the core refuses to allocate beyond this many host targets.
pub const MAX_PROBE_HOSTS: usize = 4096;
/// Higher default concurrency lets a full /24 single-port sweep launch in a
/// single wave instead of two sequential timeout rounds.
pub const DEFAULT_SWEEP_CONCURRENCY: usize = 512;
/// LAN RTT is typically 1-20 ms; 220 ms catches Wi-Fi jitter while cutting
/// dead-IP wait time dramatically compared to the legacy 380 ms + 570 ms sweep.
pub const DEFAULT_SWEEP_TIMEOUT: Duration = Duration::from_millis(220);
pub const MAX_SWEEP_CONCURRENCY: usize = 2048;
const BANNER_READ_TIMEOUT: Duration = Duration::from_millis(140);
const BANNER_MAX_BYTES: usize = 128;
const MAX_BANNER_CHARS: usize = 120;

pub const SCAN_CONCURRENCY: usize = 128;
pub const SCAN_TIMEOUT: Duration = Duration::from_millis(650);
const SCAN_CONCURRENCY_BURST: usize = 256;
const SCAN_TIMEOUT_FAST: Duration = Duration::from_millis(520);
const SCAN_HOST_BURST_THRESHOLD: usize = 160;
const SCAN_HOST_FAST_TIMEOUT_THRESHOLD: usize = 192;
const RETRY_SCAN_CONCURRENCY: usize = 64;
const RETRY_SCAN_TIMEOUT: Duration = Duration::from_millis(850);
const RETRY_SCAN_CONCURRENCY_BURST: usize = 96;
const RETRY_SCAN_TIMEOUT_FAST: Duration = Duration::from_millis(700);
const RETRY_HOST_BURST_THRESHOLD: usize = 48;
const RETRY_HOST_FAST_TIMEOUT_THRESHOLD: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TcpProbeReport {
    pub candidate_hosts: Vec<String>,
    pub open_hosts: Vec<String>,
    pub closed_hosts: Vec<String>,
    pub retry_exhausted_hosts: Vec<String>,
    /// Open `ip:port` findings with measured latency and SSH banner.
    pub findings: Vec<HostProbeFinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostProbeFinding {
    pub ip: String,
    pub port: u16,
    pub latency_ms: u32,
    pub banner: Option<String>,
}

/// Real-time streaming events emitted during a scan so the UI can display
/// discovered hosts within milliseconds rather than waiting for the full sweep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanEvent {
    Progress {
        scanned: usize,
        total: usize,
    },
    Finding(HostProbeFinding),
    Banner {
        ip: String,
        port: u16,
        banner: String,
    },
}

/// Configuration for a full-subnet, multi-port TCP sweep.
#[derive(Debug, Clone)]
pub struct PortScanConfig {
    pub local_ip: String,
    pub subnet: String,
    pub ports: Vec<u16>,
    pub concurrency: usize,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProbeOutcome {
    Open,
    /// Host actively replied with TCP RST, proving it is alive even though this
    /// specific port is closed.
    ClosedRefused,
    RetryableTimeout,
    Closed,
}

impl ProbeOutcome {
    fn is_alive_signal(self) -> bool {
        matches!(self, Self::Open | Self::ClosedRefused)
    }
}

pub async fn scan_subnet<F>(
    local_ip: &str,
    subnet: &str,
    candidate_ips: Vec<String>,
    on_progress: F,
    cancel_token: CancellationToken,
) -> Vec<String>
where
    F: Fn(usize, usize) + Send + Sync + 'static,
{
    scan_subnet_report(local_ip, subnet, candidate_ips, on_progress, cancel_token)
        .await
        .open_hosts
}

pub async fn scan_subnet_report<F>(
    local_ip: &str,
    subnet: &str,
    candidate_ips: Vec<String>,
    on_progress: F,
    cancel_token: CancellationToken,
) -> TcpProbeReport
where
    F: Fn(usize, usize) + Send + Sync + 'static,
{
    let local_ip_addr = match local_ip.parse::<Ipv4Addr>() {
        Ok(local_ip) => local_ip,
        Err(_) => return TcpProbeReport::default(),
    };

    let subnet_cidr = match subnet.parse::<Ipv4Net>() {
        Ok(subnet) => subnet,
        Err(_) => return TcpProbeReport::default(),
    };

    let candidate_hosts = normalize_probe_targets(candidate_ips, local_ip_addr, subnet_cidr);
    let total = candidate_hosts.len();

    if total == 0 {
        on_progress(0, 0);
        return TcpProbeReport::default();
    }

    let on_progress = Arc::new(on_progress);
    let scanned = Arc::new(AtomicUsize::new(0));
    let unbound_only = Arc::new(AtomicBool::new(false));
    let first_pass_targets = Arc::new(candidate_hosts.clone());

    let Some(mut first_pass_result) = run_probe_round(
        local_ip_addr,
        Arc::clone(&first_pass_targets),
        scan_worker_count(
            first_pass_targets.len(),
            scan_concurrency_limit(first_pass_targets.len()),
        ),
        scan_timeout(first_pass_targets.len()),
        false,
        total,
        Arc::clone(&scanned),
        Arc::clone(&on_progress),
        cancel_token.clone(),
        Arc::clone(&unbound_only),
    )
    .await
    else {
        return TcpProbeReport::default();
    };

    let mut open_hosts = first_pass_result.open_hosts;
    let mut retry_targets = Vec::new();

    if !first_pass_result.retry_hosts.is_empty() {
        retry_targets = std::mem::take(&mut first_pass_result.retry_hosts);
        let retry_count = retry_targets.len();
        let retry_round_targets = Arc::new(retry_targets.clone());
        let Some(mut retry_result) = run_probe_round(
            local_ip_addr,
            Arc::clone(&retry_round_targets),
            retry_worker_count(retry_round_targets.len()),
            retry_scan_timeout(retry_count),
            true,
            total,
            Arc::clone(&scanned),
            Arc::clone(&on_progress),
            cancel_token,
            unbound_only,
        )
        .await
        else {
            return TcpProbeReport::default();
        };

        open_hosts.append(&mut retry_result.open_hosts);
    }

    build_probe_report(candidate_hosts, open_hosts, retry_targets)
}

fn normalize_probe_targets(
    candidate_ips: Vec<String>,
    local_ip: Ipv4Addr,
    subnet: Ipv4Net,
) -> Vec<Ipv4Addr> {
    let mut filtered = candidate_ips
        .into_iter()
        .filter_map(|candidate| candidate.parse::<Ipv4Addr>().ok())
        .filter(|ip| {
            *ip != local_ip
                && is_valid_probe_candidate_ip(*ip)
                && is_subnet_host_address(subnet, *ip)
        })
        .collect::<Vec<_>>();
    sort_and_dedup_hosts(&mut filtered);
    filtered
}

fn is_subnet_host_address(subnet: Ipv4Net, ip: Ipv4Addr) -> bool {
    if !subnet.contains(&ip) {
        return false;
    }

    if subnet.prefix_len() < 31 {
        let network = subnet.network();
        let broadcast = subnet.broadcast();
        if ip == network || ip == broadcast {
            return false;
        }
    }

    true
}

fn is_valid_probe_candidate_ip(ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()
}

async fn probe_host(
    local_ip: Ipv4Addr,
    target_ip: Ipv4Addr,
    cancel_token: CancellationToken,
    scan_timeout: Duration,
    unbound_only: &AtomicBool,
) -> ProbeOutcome {
    if cancel_token.is_cancelled() {
        return ProbeOutcome::Closed;
    }

    tokio::select! {
        _ = cancel_token.cancelled() => ProbeOutcome::Closed,
        result = connect_once(local_ip, target_ip, scan_timeout, unbound_only) => result,
    }
}

async fn connect_once(
    local_ip: Ipv4Addr,
    target_ip: Ipv4Addr,
    scan_timeout: Duration,
    unbound_only: &AtomicBool,
) -> ProbeOutcome {
    let target = SocketAddr::new(IpAddr::V4(target_ip), SSH_PORT);

    if unbound_only.load(Ordering::Relaxed) {
        return connect_unbound(target, scan_timeout).await;
    }

    match create_bound_socket(local_ip) {
        Ok(socket) => connect_bound(socket, target, scan_timeout).await,
        Err(error) if should_retry_without_bind(&error) => {
            unbound_only.store(true, Ordering::Relaxed);
            connect_unbound(target, scan_timeout).await
        }
        Err(_) => ProbeOutcome::Closed,
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_probe_round<F>(
    local_ip: Ipv4Addr,
    targets: Arc<Vec<Ipv4Addr>>,
    worker_count: usize,
    scan_timeout: Duration,
    count_timeout_in_progress: bool,
    progress_total: usize,
    scanned: Arc<AtomicUsize>,
    on_progress: Arc<F>,
    cancel_token: CancellationToken,
    unbound_only: Arc<AtomicBool>,
) -> Option<ProbeRoundResult>
where
    F: Fn(usize, usize) + Send + Sync + 'static,
{
    if targets.is_empty() || worker_count == 0 {
        return Some(ProbeRoundResult::default());
    }

    let target_total = targets.len();
    let mut tasks = JoinSet::new();
    let next_host_index = Arc::new(AtomicUsize::new(0));

    for _ in 0..worker_count {
        if cancel_token.is_cancelled() {
            abort_and_drain(&mut tasks).await;
            return None;
        }

        let targets = Arc::clone(&targets);
        let next_host_index = Arc::clone(&next_host_index);
        let scanned = Arc::clone(&scanned);
        let on_progress = Arc::clone(&on_progress);
        let cancel_token = cancel_token.clone();
        let unbound_only = Arc::clone(&unbound_only);

        tasks.spawn(async move {
            let mut worker_results = Vec::new();

            loop {
                if cancel_token.is_cancelled() {
                    break;
                }

                let host_idx = next_host_index.fetch_add(1, Ordering::Relaxed);
                if host_idx >= target_total {
                    break;
                }

                let host = targets[host_idx];
                let outcome = probe_host(
                    local_ip,
                    host,
                    cancel_token.clone(),
                    scan_timeout,
                    &unbound_only,
                )
                .await;

                if cancel_token.is_cancelled() {
                    break;
                }

                if should_report_progress(outcome, count_timeout_in_progress) {
                    let scanned_now = scanned.fetch_add(1, Ordering::Relaxed) + 1;
                    on_progress(scanned_now, progress_total);
                }

                worker_results.push((host, outcome));
            }

            worker_results
        });
    }

    let mut round_results = Vec::new();
    while let Some(result) = tasks.join_next().await {
        if cancel_token.is_cancelled() {
            abort_and_drain(&mut tasks).await;
            return None;
        }

        if let Ok(mut worker_results) = result {
            round_results.append(&mut worker_results);
        }
    }

    let open_hosts = collect_open_hosts(&round_results);
    let retry_hosts = collect_retry_targets(&round_results);
    Some(ProbeRoundResult {
        open_hosts,
        retry_hosts,
    })
}

fn scan_worker_count(total_hosts: usize, limit: usize) -> usize {
    total_hosts.min(limit)
}

fn scan_concurrency_limit(total_hosts: usize) -> usize {
    if total_hosts >= SCAN_HOST_BURST_THRESHOLD {
        SCAN_CONCURRENCY_BURST
    } else {
        SCAN_CONCURRENCY
    }
}

fn scan_timeout(total_hosts: usize) -> Duration {
    if total_hosts >= SCAN_HOST_FAST_TIMEOUT_THRESHOLD {
        SCAN_TIMEOUT_FAST
    } else {
        SCAN_TIMEOUT
    }
}

fn retry_worker_count(retry_hosts: usize) -> usize {
    let retry_limit = if retry_hosts >= RETRY_HOST_BURST_THRESHOLD {
        RETRY_SCAN_CONCURRENCY_BURST
    } else {
        RETRY_SCAN_CONCURRENCY
    };
    scan_worker_count(retry_hosts, retry_limit)
}

fn retry_scan_timeout(retry_hosts: usize) -> Duration {
    if retry_hosts >= RETRY_HOST_FAST_TIMEOUT_THRESHOLD {
        RETRY_SCAN_TIMEOUT_FAST
    } else {
        RETRY_SCAN_TIMEOUT
    }
}

async fn abort_and_drain<T: 'static>(tasks: &mut JoinSet<T>) {
    tasks.abort_all();
    while tasks.join_next().await.is_some() {}
}

fn create_bound_socket(local_ip: Ipv4Addr) -> std::io::Result<TcpSocket> {
    let socket = TcpSocket::new_v4()?;
    socket.bind(SocketAddr::new(IpAddr::V4(local_ip), 0))?;
    Ok(socket)
}

async fn connect_bound(
    socket: TcpSocket,
    target: SocketAddr,
    scan_timeout: Duration,
) -> ProbeOutcome {
    connect_with_timeout(socket.connect(target), scan_timeout).await
}

async fn connect_unbound(target: SocketAddr, scan_timeout: Duration) -> ProbeOutcome {
    let unbound_result = async {
        let socket = TcpSocket::new_v4()?;
        socket.connect(target).await
    };

    connect_with_timeout(unbound_result, scan_timeout).await
}

async fn connect_with_timeout<F>(future: F, scan_timeout: Duration) -> ProbeOutcome
where
    F: std::future::Future<Output = std::io::Result<tokio::net::TcpStream>>,
{
    match timeout(scan_timeout, future).await {
        Ok(Ok(_)) => ProbeOutcome::Open,
        Ok(Err(error)) => classify_connect_error(&error),
        Err(_) => ProbeOutcome::RetryableTimeout,
    }
}

fn classify_connect_error(error: &std::io::Error) -> ProbeOutcome {
    match error.kind() {
        std::io::ErrorKind::TimedOut => ProbeOutcome::RetryableTimeout,
        std::io::ErrorKind::ConnectionRefused => ProbeOutcome::ClosedRefused,
        std::io::ErrorKind::NetworkUnreachable | std::io::ErrorKind::HostUnreachable => {
            ProbeOutcome::Closed
        }
        _ => ProbeOutcome::Closed,
    }
}

fn should_retry_without_bind(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::AddrNotAvailable
            | std::io::ErrorKind::AddrInUse
            | std::io::ErrorKind::InvalidInput
            | std::io::ErrorKind::PermissionDenied
    )
}

fn should_report_progress(outcome: ProbeOutcome, count_timeout_in_progress: bool) -> bool {
    !matches!(outcome, ProbeOutcome::RetryableTimeout) || count_timeout_in_progress
}

fn collect_open_hosts(results: &[(Ipv4Addr, ProbeOutcome)]) -> Vec<Ipv4Addr> {
    results
        .iter()
        .filter_map(|(ip, outcome)| matches!(outcome, ProbeOutcome::Open).then_some(*ip))
        .collect()
}

fn collect_retry_targets(results: &[(Ipv4Addr, ProbeOutcome)]) -> Vec<Ipv4Addr> {
    results
        .iter()
        .filter_map(|(ip, outcome)| {
            matches!(outcome, ProbeOutcome::RetryableTimeout).then_some(*ip)
        })
        .collect()
}

fn build_probe_report(
    mut candidate_hosts: Vec<Ipv4Addr>,
    mut open_hosts: Vec<Ipv4Addr>,
    mut retry_hosts: Vec<Ipv4Addr>,
) -> TcpProbeReport {
    sort_and_dedup_hosts(&mut candidate_hosts);
    sort_and_dedup_hosts(&mut open_hosts);
    sort_and_dedup_hosts(&mut retry_hosts);

    let open_set = open_hosts.iter().copied().collect::<HashSet<_>>();

    let closed_hosts = candidate_hosts
        .iter()
        .filter(|ip| !open_set.contains(ip))
        .copied()
        .collect::<Vec<_>>();
    let retry_exhausted_hosts = retry_hosts
        .into_iter()
        .filter(|ip| !open_set.contains(ip))
        .collect::<Vec<_>>();

    TcpProbeReport {
        candidate_hosts: hosts_to_strings(candidate_hosts),
        open_hosts: hosts_to_strings(open_hosts),
        closed_hosts: hosts_to_strings(closed_hosts),
        retry_exhausted_hosts: hosts_to_strings(retry_exhausted_hosts),
        findings: Vec::new(),
    }
}

fn hosts_to_strings(hosts: Vec<Ipv4Addr>) -> Vec<String> {
    hosts.into_iter().map(|ip| ip.to_string()).collect()
}

fn sort_and_dedup_hosts(hosts: &mut Vec<Ipv4Addr>) {
    hosts.sort_unstable();
    hosts.dedup();
}

#[derive(Default)]
struct ProbeRoundResult {
    open_hosts: Vec<Ipv4Addr>,
    retry_hosts: Vec<Ipv4Addr>,
}

/// Expands a target IPv4 subnet into concrete host addresses, excluding the
/// network/broadcast addresses and the local host itself.
fn expand_probe_hosts(subnet: Ipv4Net, local_ip: Ipv4Addr) -> Vec<Ipv4Addr> {
    let start = u32::from(subnet.network());
    let end = u32::from(subnet.broadcast());
    let (first, last) = if subnet.prefix_len() >= 31 {
        (start, end)
    } else {
        (start.saturating_add(1), end.saturating_sub(1))
    };
    if last < first {
        return Vec::new();
    }
    let count = u64::from(last) - u64::from(first) + 1;
    if count > MAX_PROBE_HOSTS as u64 + 1 {
        return Vec::new();
    }

    (first..=last)
        .map(Ipv4Addr::from)
        .filter(|ip| *ip != local_ip && is_valid_probe_candidate_ip(*ip))
        .collect()
}

/// Normalizes a caller supplied port list: drops port 0, removes duplicates
/// while keeping the original order, and falls back to SSH (22) when empty.
pub fn normalize_probe_ports(ports: &[u16]) -> Vec<u16> {
    let mut normalized = Vec::new();
    for port in ports {
        if *port != 0 && !normalized.contains(port) {
            normalized.push(*port);
        }
    }
    if normalized.is_empty() {
        normalized.push(SSH_PORT);
    }
    normalized
}

/// Compatibility wrapper around [`scan_hosts_ports_streaming`] for callers that
/// only need progress callbacks and do not supply an ARP alive-host oracle.
pub async fn scan_hosts_ports<F>(
    config: PortScanConfig,
    on_progress: F,
    cancel_token: CancellationToken,
) -> TcpProbeReport
where
    F: Fn(usize, usize) + Send + Sync + 'static,
{
    let on_progress = Arc::new(on_progress);
    scan_hosts_ports_streaming(
        config,
        || async { Vec::<Ipv4Addr>::new() },
        move |event| {
            if let ScanEvent::Progress { scanned, total } = event {
                on_progress(scanned, total);
            }
        },
        cancel_token,
    )
    .await
}

/// High-speed, two-stage streaming multi-port TCP scanner.
///
/// Key speed optimizations over the legacy full-blind-sweep + blind-retry engine:
/// 1. **Streaming findings**: open ports are emitted via `ScanEvent::Finding`
///    the instant TCP handshake completes (~1-20 ms on LAN).
/// 2. **Non-blocking banner reads**: SSH banner extraction runs on detached
///    background tasks instead of occupying scan workers for 200+ ms on
///    non-SSH ports.
/// 3. **ARP-guided targeted retry**: instead of retrying 230+ dead/non-existent
///    IPs for another 570 ms, only hosts confirmed alive by the L2 ARP table
///    (that happened to time out on pass 1, e.g. Wi-Fi SYN loss) are retried.
/// 4. **Multi-port alive-host pruning**: on directly attached LANs, secondary
///    ports (`ports[1..]`) are only probed on hosts confirmed alive by ARP or
///    pass-1 responses, cutting multi-port scan time by 5x-15x.
pub async fn scan_hosts_ports_streaming<FAlive, FutAlive, FEvent>(
    config: PortScanConfig,
    fetch_alive_hosts: FAlive,
    on_event: FEvent,
    cancel_token: CancellationToken,
) -> TcpProbeReport
where
    FAlive: FnOnce() -> FutAlive,
    FutAlive: Future<Output = Vec<Ipv4Addr>>,
    FEvent: Fn(ScanEvent) + Send + Sync + 'static,
{
    let Ok(local_ip) = config.local_ip.parse::<Ipv4Addr>() else {
        return TcpProbeReport::default();
    };
    let Ok(subnet) = config.subnet.parse::<Ipv4Net>() else {
        return TcpProbeReport::default();
    };

    let ports = normalize_probe_ports(&config.ports);
    let hosts = expand_probe_hosts(subnet, local_ip);
    if hosts.is_empty() {
        on_event(ScanEvent::Progress {
            scanned: 0,
            total: 0,
        });
        return TcpProbeReport::default();
    }

    let is_local_l2_subnet = subnet.contains(&local_ip);
    let total_nominal = hosts.len().saturating_mul(ports.len());
    let concurrency = config
        .concurrency
        .clamp(1, MAX_SWEEP_CONCURRENCY);
    let scan_timeout = config.timeout.max(Duration::from_millis(80));

    let on_event = Arc::new(on_event);
    let scanned = Arc::new(AtomicUsize::new(0));
    let unbound_only = Arc::new(AtomicBool::new(!is_local_l2_subnet));
    let progress_step = (total_nominal / 80).clamp(1, 32);

    // Track banner tasks separately so reading banners never stalls scan workers.
    let mut banner_tasks: JoinSet<(Ipv4Addr, u16, Option<String>)> = JoinSet::new();

    if is_local_l2_subnet {
        // Stage 1: Probe primary port across all hosts in the subnet.
        let primary_port = ports[0];
        let stage1_targets = Arc::new(
            hosts
                .iter()
                .map(|ip| (*ip, primary_port))
                .collect::<Vec<_>>(),
        );
        let stage1_workers = concurrency.min(stage1_targets.len());
        let Some((stage1_outcomes, stage1_streams)) = run_target_batch_streaming(
            local_ip,
            Arc::clone(&stage1_targets),
            stage1_workers,
            scan_timeout,
            true,
            total_nominal,
            progress_step,
            Arc::clone(&scanned),
            Arc::clone(&on_event),
            cancel_token.clone(),
            Arc::clone(&unbound_only),
        )
        .await
        else {
            return TcpProbeReport::default();
        };

        spawn_banner_readers(
            stage1_streams,
            &mut banner_tasks,
            Arc::clone(&on_event),
            cancel_token.clone(),
        );

        // Stage 1.5: Harvest OS ARP/neighbor cache (< 1 ms on Windows via GetIpNetTable2).
        let arp_alive: HashSet<Ipv4Addr> = fetch_alive_hosts()
            .await
            .into_iter()
            .filter(|ip| *ip != local_ip && is_subnet_host_address(subnet, *ip))
            .collect();

        // Collect every confirmed alive host (ARP hit OR TCP Open/RST in stage 1).
        let mut confirmed_alive: HashSet<Ipv4Addr> = arp_alive.clone();
        for ((ip, _), outcome) in stage1_targets.iter().zip(stage1_outcomes.iter()) {
            if outcome.outcome.is_alive_signal() {
                confirmed_alive.insert(*ip);
            }
        }

        // Stage 2: Combine targeted primary-port retries (ONLY ARP-confirmed
        // alive hosts that timed out in stage 1) AND secondary-port probes
        // (ONLY confirmed-alive hosts) into ONE single concurrent wave!
        // This cuts multi-port wall-clock time nearly in half.
        let retry_indices: Vec<usize> = stage1_outcomes
            .iter()
            .enumerate()
            .filter_map(|(idx, outcome)| {
                let (ip, _) = stage1_targets[idx];
                (matches!(outcome.outcome, ProbeOutcome::RetryableTimeout)
                    && arp_alive.contains(&ip))
                .then_some(idx)
            })
            .collect();

        let secondary_targets: Vec<(Ipv4Addr, u16)> = if ports.len() > 1 {
            let secondary_hosts: Vec<Ipv4Addr> = if !confirmed_alive.is_empty() {
                let mut alive_vec: Vec<Ipv4Addr> = confirmed_alive.into_iter().collect();
                alive_vec.sort_unstable();
                alive_vec
            } else {
                hosts.clone()
            };

            let mut list =
                Vec::with_capacity(secondary_hosts.len().saturating_mul(ports.len() - 1));
            for ip in &secondary_hosts {
                for &port in &ports[1..] {
                    list.push((*ip, port));
                }
            }
            list
        } else {
            Vec::new()
        };

        let mut all_targets: Vec<(Ipv4Addr, u16)> = (*stage1_targets).clone();
        let mut all_outcomes: Vec<TargetOutcome> = stage1_outcomes;

        let retry_count = retry_indices.len();
        let mut wave2_targets =
            Vec::with_capacity(retry_count.saturating_add(secondary_targets.len()));
        for &idx in &retry_indices {
            wave2_targets.push(stage1_targets[idx]);
        }
        wave2_targets.extend_from_slice(&secondary_targets);

        if !wave2_targets.is_empty() && !cancel_token.is_cancelled() {
            let wave2_targets = Arc::new(wave2_targets);
            let wave2_workers = concurrency.min(wave2_targets.len());
            let wave2_timeout = scan_timeout.max(Duration::from_millis(220));
            if let Some((wave2_outcomes, wave2_streams)) = run_target_batch_streaming(
                local_ip,
                Arc::clone(&wave2_targets),
                wave2_workers,
                wave2_timeout,
                false,
                total_nominal,
                progress_step,
                Arc::clone(&scanned),
                Arc::clone(&on_event),
                cancel_token.clone(),
                Arc::clone(&unbound_only),
            )
            .await
            {
                spawn_banner_readers(
                    wave2_streams,
                    &mut banner_tasks,
                    Arc::clone(&on_event),
                    cancel_token.clone(),
                );
                let mut iter = wave2_outcomes.into_iter();
                for idx in retry_indices {
                    if let Some(outcome) = iter.next() {
                        all_outcomes[idx] = outcome;
                    }
                }
                all_targets.extend_from_slice(&secondary_targets);
                all_outcomes.extend(iter);
            }
        }

        on_event(ScanEvent::Progress {
            scanned: total_nominal,
            total: total_nominal,
        });

        let banners = collect_banners(banner_tasks, &cancel_token).await;
        apply_banners(&all_targets, &mut all_outcomes, &banners);
        return build_port_scan_report(hosts, &all_targets, &all_outcomes);
    }

    // Routed / remote subnet mode (non-local L2): probe all (host, port) pairs
    // concurrently without blind full-subnet retries that double dead-IP time.
    let mut targets = Vec::with_capacity(total_nominal);
    for ip in &hosts {
        for &port in &ports {
            targets.push((*ip, port));
        }
    }
    let targets = Arc::new(targets);
    let workers = concurrency.min(targets.len());
    let Some((mut outcomes, streams)) = run_target_batch_streaming(
        local_ip,
        Arc::clone(&targets),
        workers,
        scan_timeout.max(Duration::from_millis(320)),
        true,
        total_nominal,
        progress_step,
        Arc::clone(&scanned),
        Arc::clone(&on_event),
        cancel_token.clone(),
        Arc::clone(&unbound_only),
    )
    .await
    else {
        return TcpProbeReport::default();
    };

    spawn_banner_readers(
        streams,
        &mut banner_tasks,
        Arc::clone(&on_event),
        cancel_token.clone(),
    );

    on_event(ScanEvent::Progress {
        scanned: total_nominal,
        total: total_nominal,
    });

    let banners = collect_banners(banner_tasks, &cancel_token).await;
    apply_banners(&targets, &mut outcomes, &banners);
    build_port_scan_report(hosts, &targets, &outcomes)
}

#[derive(Debug, Clone)]
struct TargetOutcome {
    outcome: ProbeOutcome,
    latency_ms: u32,
    banner: Option<String>,
}

impl Default for TargetOutcome {
    fn default() -> Self {
        Self {
            outcome: ProbeOutcome::Closed,
            latency_ms: 0,
            banner: None,
        }
    }
}

struct OpenStream {
    ip: Ipv4Addr,
    port: u16,
    stream: TcpStream,
}

#[allow(clippy::too_many_arguments)]
async fn run_target_batch_streaming<FEvent>(
    local_ip: Ipv4Addr,
    targets: Arc<Vec<(Ipv4Addr, u16)>>,
    worker_count: usize,
    scan_timeout: Duration,
    report_progress: bool,
    progress_total: usize,
    progress_step: usize,
    scanned: Arc<AtomicUsize>,
    on_event: Arc<FEvent>,
    cancel_token: CancellationToken,
    unbound_only: Arc<AtomicBool>,
) -> Option<(Vec<TargetOutcome>, Vec<OpenStream>)>
where
    FEvent: Fn(ScanEvent) + Send + Sync + 'static,
{
    let total = targets.len();
    if total == 0 {
        return Some((Vec::new(), Vec::new()));
    }
    let worker_count = worker_count.clamp(1, total);
    let next_index = Arc::new(AtomicUsize::new(0));
    let mut tasks = JoinSet::new();

    for _ in 0..worker_count {
        if cancel_token.is_cancelled() {
            abort_and_drain(&mut tasks).await;
            return None;
        }

        let targets = Arc::clone(&targets);
        let next_index = Arc::clone(&next_index);
        let scanned = Arc::clone(&scanned);
        let on_event = Arc::clone(&on_event);
        let cancel_token = cancel_token.clone();
        let unbound_only = Arc::clone(&unbound_only);

        tasks.spawn(async move {
            let mut local_results = Vec::new();
            let mut open_streams = Vec::new();

            loop {
                if cancel_token.is_cancelled() {
                    break;
                }
                let index = next_index.fetch_add(1, Ordering::Relaxed);
                if index >= total {
                    break;
                }
                let (ip, port) = targets[index];
                let target = SocketAddr::new(IpAddr::V4(ip), port);
                let started = Instant::now();

                let connect_result = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => break,
                    res = connect_stream_once(local_ip, target, scan_timeout, unbound_only.as_ref()) => res,
                };

                let outcome = match connect_result {
                    Ok(stream) => {
                        let _ = stream.set_nodelay(true);
                        let latency_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
                        on_event(ScanEvent::Finding(HostProbeFinding {
                            ip: ip.to_string(),
                            port,
                            latency_ms,
                            banner: None,
                        }));
                        open_streams.push(OpenStream { ip, port, stream });
                        TargetOutcome {
                            outcome: ProbeOutcome::Open,
                            latency_ms,
                            banner: None,
                        }
                    }
                    Err(probe_outcome) => TargetOutcome {
                        outcome: probe_outcome,
                        latency_ms: 0,
                        banner: None,
                    },
                };

                if cancel_token.is_cancelled() {
                    break;
                }

                if report_progress {
                    let done = scanned.fetch_add(1, Ordering::Relaxed) + 1;
                    if done % progress_step == 0 || done >= progress_total {
                        on_event(ScanEvent::Progress {
                            scanned: done.min(progress_total),
                            total: progress_total,
                        });
                    }
                }

                local_results.push((index, outcome));
            }

            (local_results, open_streams)
        });
    }

    let mut outcomes = vec![TargetOutcome::default(); total];
    let mut all_streams = Vec::new();
    while let Some(result) = tasks.join_next().await {
        if cancel_token.is_cancelled() {
            abort_and_drain(&mut tasks).await;
            return None;
        }
        if let Ok((local_results, mut open_streams)) = result {
            for (index, outcome) in local_results {
                if index < outcomes.len() {
                    outcomes[index] = outcome;
                }
            }
            all_streams.append(&mut open_streams);
        }
    }

    Some((outcomes, all_streams))
}

/// Well-known non-SSH ports where servers wait for client data first and never
/// send an SSH greeting banner; skipping banner wait avoids a wasted timeout tail.
fn is_unlikely_ssh_banner_port(port: u16) -> bool {
    matches!(
        port,
        80 | 443 | 135 | 139 | 445 | 3306 | 3389 | 5432 | 5900 | 5901 | 6379 | 8080 | 8443 | 21118
    )
}

fn spawn_banner_readers<FEvent>(
    streams: Vec<OpenStream>,
    banner_tasks: &mut JoinSet<(Ipv4Addr, u16, Option<String>)>,
    on_event: Arc<FEvent>,
    cancel_token: CancellationToken,
) where
    FEvent: Fn(ScanEvent) + Send + Sync + 'static,
{
    for OpenStream { ip, port, stream } in streams {
        if is_unlikely_ssh_banner_port(port) {
            drop(stream);
            continue;
        }
        let on_event = Arc::clone(&on_event);
        let cancel_token = cancel_token.clone();
        banner_tasks.spawn(async move {
            let banner = tokio::select! {
                _ = cancel_token.cancelled() => None,
                res = read_ssh_banner(stream) => res,
            };
            if let Some(ref banner_text) = banner {
                on_event(ScanEvent::Banner {
                    ip: ip.to_string(),
                    port,
                    banner: banner_text.clone(),
                });
            }
            (ip, port, banner)
        });
    }
}

async fn collect_banners(
    mut banner_tasks: JoinSet<(Ipv4Addr, u16, Option<String>)>,
    cancel_token: &CancellationToken,
) -> Vec<(Ipv4Addr, u16, String)> {
    let mut collected = Vec::new();
    if banner_tasks.is_empty() {
        return collected;
    }

    let deadline = timeout(BANNER_READ_TIMEOUT + Duration::from_millis(40), async {
        while let Some(result) = banner_tasks.join_next().await {
            if cancel_token.is_cancelled() {
                banner_tasks.abort_all();
                break;
            }
            if let Ok((ip, port, Some(banner))) = result {
                collected.push((ip, port, banner));
            }
        }
    });
    let _ = deadline.await;
    collected
}

fn apply_banners(
    targets: &[(Ipv4Addr, u16)],
    outcomes: &mut [TargetOutcome],
    banners: &[(Ipv4Addr, u16, String)],
) {
    if banners.is_empty() {
        return;
    }
    for (banner_ip, banner_port, banner_text) in banners {
        for ((ip, port), outcome) in targets.iter().zip(outcomes.iter_mut()) {
            if ip == banner_ip && port == banner_port && matches!(outcome.outcome, ProbeOutcome::Open)
            {
                outcome.banner = Some(banner_text.clone());
                break;
            }
        }
    }
}

async fn connect_stream_once(
    local_ip: Ipv4Addr,
    target: SocketAddr,
    scan_timeout: Duration,
    unbound_only: &AtomicBool,
) -> Result<TcpStream, ProbeOutcome> {
    if unbound_only.load(Ordering::Relaxed) {
        return connect_stream_unbound(target, scan_timeout).await;
    }

    match create_bound_socket(local_ip) {
        Ok(socket) => connect_stream_with_timeout(socket.connect(target), scan_timeout).await,
        Err(error) if should_retry_without_bind(&error) => {
            unbound_only.store(true, Ordering::Relaxed);
            connect_stream_unbound(target, scan_timeout).await
        }
        Err(_) => Err(ProbeOutcome::Closed),
    }
}

async fn connect_stream_unbound(
    target: SocketAddr,
    scan_timeout: Duration,
) -> Result<TcpStream, ProbeOutcome> {
    let attempt = async {
        let socket = TcpSocket::new_v4()?;
        socket.connect(target).await
    };
    connect_stream_with_timeout(attempt, scan_timeout).await
}

async fn connect_stream_with_timeout<F>(
    future: F,
    scan_timeout: Duration,
) -> Result<TcpStream, ProbeOutcome>
where
    F: std::future::Future<Output = std::io::Result<TcpStream>>,
{
    match timeout(scan_timeout, future).await {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(error)) => Err(classify_connect_error(&error)),
        Err(_) => Err(ProbeOutcome::RetryableTimeout),
    }
}

async fn read_ssh_banner(mut stream: TcpStream) -> Option<String> {
    let mut buffer = [0u8; BANNER_MAX_BYTES];
    let read = timeout(BANNER_READ_TIMEOUT, stream.read(&mut buffer))
        .await
        .ok()?
        .ok()?;
    if read == 0 {
        return None;
    }
    let line = buffer[..read]
        .split(|byte| *byte == b'\r' || *byte == b'\n')
        .next()
        .unwrap_or(&[]);
    let text = String::from_utf8_lossy(line).trim().to_owned();
    if !text.starts_with("SSH-") {
        return None;
    }
    Some(text.chars().take(MAX_BANNER_CHARS).collect())
}

fn build_port_scan_report(
    hosts: Vec<Ipv4Addr>,
    targets: &[(Ipv4Addr, u16)],
    outcomes: &[TargetOutcome],
) -> TcpProbeReport {
    let mut open_hosts = HashSet::new();
    let mut retry_hosts = HashSet::new();
    let mut findings = Vec::new();

    for ((ip, port), outcome) in targets.iter().zip(outcomes.iter()) {
        match outcome.outcome {
            ProbeOutcome::Open => {
                open_hosts.insert(*ip);
                findings.push(HostProbeFinding {
                    ip: ip.to_string(),
                    port: *port,
                    latency_ms: outcome.latency_ms,
                    banner: outcome.banner.clone(),
                });
            }
            ProbeOutcome::RetryableTimeout => {
                retry_hosts.insert(*ip);
            }
            ProbeOutcome::Closed | ProbeOutcome::ClosedRefused => {}
        }
    }

    let mut open_list = open_hosts.into_iter().collect::<Vec<_>>();
    sort_and_dedup_hosts(&mut open_list);
    let open_set = open_list.iter().copied().collect::<HashSet<_>>();

    let closed_list = hosts
        .iter()
        .copied()
        .filter(|ip| !open_set.contains(ip))
        .collect::<Vec<_>>();

    let mut retry_exhausted_list = retry_hosts
        .into_iter()
        .filter(|ip| !open_set.contains(ip))
        .collect::<Vec<_>>();
    sort_and_dedup_hosts(&mut retry_exhausted_list);

    findings.sort_by_key(|finding| {
        (
            finding
                .ip
                .parse::<Ipv4Addr>()
                .unwrap_or(Ipv4Addr::UNSPECIFIED),
            finding.port,
        )
    });

    TcpProbeReport {
        candidate_hosts: hosts_to_strings(hosts),
        open_hosts: hosts_to_strings(open_list),
        closed_hosts: hosts_to_strings(closed_list),
        retry_exhausted_hosts: hosts_to_strings(retry_exhausted_list),
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_count_is_capped_by_concurrency() {
        assert_eq!(scan_worker_count(0, SCAN_CONCURRENCY), 0);
        assert_eq!(scan_worker_count(1, SCAN_CONCURRENCY), 1);
        assert_eq!(
            scan_worker_count(SCAN_CONCURRENCY, SCAN_CONCURRENCY),
            SCAN_CONCURRENCY
        );
        assert_eq!(
            scan_worker_count(SCAN_CONCURRENCY + 10, SCAN_CONCURRENCY),
            SCAN_CONCURRENCY
        );
    }

    #[test]
    fn probe_targets_only_use_caller_provided_candidates() {
        let subnet = "192.168.31.0/24".parse::<Ipv4Net>().unwrap();
        let local_ip = "192.168.31.8".parse::<Ipv4Addr>().unwrap();
        let targets = normalize_probe_targets(
            vec![
                String::from("10.0.0.5"),
                String::from("192.168.31.8"),
                String::from("192.168.31.40"),
                String::from("192.168.31.12"),
                String::from("192.168.31.12"),
                String::from("169.254.2.9"),
                String::from("not-an-ip"),
            ],
            local_ip,
            subnet,
        );
        assert_eq!(
            targets,
            vec![
                "192.168.31.12".parse::<Ipv4Addr>().unwrap(),
                "192.168.31.40".parse::<Ipv4Addr>().unwrap(),
            ]
        );
    }

    #[test]
    fn classify_connect_error_distinguishes_refused_as_alive_signal() {
        let timeout_error = std::io::Error::from(std::io::ErrorKind::TimedOut);
        let refused_error = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        let network_error = std::io::Error::from(std::io::ErrorKind::NetworkUnreachable);
        let host_error = std::io::Error::from(std::io::ErrorKind::HostUnreachable);

        assert_eq!(
            classify_connect_error(&timeout_error),
            ProbeOutcome::RetryableTimeout
        );
        assert_eq!(
            classify_connect_error(&refused_error),
            ProbeOutcome::ClosedRefused
        );
        assert!(classify_connect_error(&refused_error).is_alive_signal());
        assert_eq!(classify_connect_error(&network_error), ProbeOutcome::Closed);
        assert_eq!(classify_connect_error(&host_error), ProbeOutcome::Closed);
    }

    #[test]
    fn expand_probe_hosts_skips_network_broadcast_and_local_ip() {
        let subnet = "192.168.31.0/30".parse::<Ipv4Net>().unwrap();
        let local_ip = "192.168.31.1".parse::<Ipv4Addr>().unwrap();
        let hosts = expand_probe_hosts(subnet, local_ip);
        assert_eq!(hosts, vec!["192.168.31.2".parse::<Ipv4Addr>().unwrap()]);
    }

    #[test]
    fn normalize_ports_drops_zero_and_duplicates_preserving_order() {
        assert_eq!(normalize_probe_ports(&[2222, 0, 22, 2222]), vec![2222, 22]);
        assert_eq!(normalize_probe_ports(&[]), vec![SSH_PORT]);
    }

    #[test]
    fn port_scan_report_collects_open_findings_and_retry_hosts() {
        let hosts = vec![
            "192.168.31.12".parse::<Ipv4Addr>().unwrap(),
            "192.168.31.44".parse::<Ipv4Addr>().unwrap(),
        ];
        let targets = vec![
            ("192.168.31.12".parse::<Ipv4Addr>().unwrap(), 22),
            ("192.168.31.44".parse::<Ipv4Addr>().unwrap(), 22),
            ("192.168.31.44".parse::<Ipv4Addr>().unwrap(), 2222),
        ];
        let outcomes = vec![
            TargetOutcome {
                outcome: ProbeOutcome::RetryableTimeout,
                latency_ms: 0,
                banner: None,
            },
            TargetOutcome {
                outcome: ProbeOutcome::Open,
                latency_ms: 12,
                banner: Some(String::from("SSH-2.0-OpenSSH_9.6")),
            },
            TargetOutcome {
                outcome: ProbeOutcome::Open,
                latency_ms: 7,
                banner: None,
            },
        ];

        let report = build_port_scan_report(hosts, &targets, &outcomes);

        assert_eq!(
            report.candidate_hosts,
            vec!["192.168.31.12", "192.168.31.44"]
        );
        assert_eq!(report.open_hosts, vec!["192.168.31.44"]);
        assert_eq!(report.closed_hosts, vec!["192.168.31.12"]);
        assert_eq!(report.retry_exhausted_hosts, vec!["192.168.31.12"]);
        assert_eq!(report.findings.len(), 2);
        assert_eq!(report.findings[0].port, 22);
        assert_eq!(report.findings[0].latency_ms, 12);
        assert_eq!(
            report.findings[0].banner.as_deref(),
            Some("SSH-2.0-OpenSSH_9.6")
        );
        assert_eq!(report.findings[1].port, 2222);
    }
}
