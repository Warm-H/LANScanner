use iced::Task;
use iced::futures::SinkExt;
use iced::task::Handle;
use platform::network as platform_network;
use ssh_core::network::NetworkInterface;
use ssh_core::scanner::{DEFAULT_SWEEP_TIMEOUT, PortScanConfig, TcpProbeReport};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::message::Message;

pub(super) struct ScanTaskConfig {
    pub(super) network: NetworkInterface,
    pub(super) target_subnet: String,
    pub(super) ports: Vec<u16>,
    pub(super) concurrency: usize,
}

pub(super) fn spawn_scan_task(
    config: ScanTaskConfig,
    cancel_token: CancellationToken,
    session_id: u64,
) -> (Task<Message>, Handle) {
    let stream = iced::stream::channel::<Message>(100, async move |mut output| {
        let ScanTaskConfig {
            network,
            target_subnet,
            ports,
            concurrency,
        } = config;

        let neighbor_network = network.clone();
        let neighbor_handle = tokio::spawn(async move {
            platform_network::discover_online_neighbor_dataset(
                &neighbor_network.local_ip,
                &neighbor_network.ip_range,
            )
            .await
        });

        let (progress_tx, mut progress_rx) = mpsc::unbounded_channel();
        let probe_local_ip = network.local_ip.clone();
        let probe_subnet = target_subnet.clone();
        let probe_token = cancel_token.clone();
        let probe_handle = tokio::spawn(async move {
            let started = std::time::Instant::now();
            let report = ssh_core::scanner::scan_hosts_ports(
                PortScanConfig {
                    local_ip: probe_local_ip,
                    subnet: probe_subnet,
                    ports,
                    concurrency,
                    timeout: DEFAULT_SWEEP_TIMEOUT,
                },
                move |scanned, total| {
                    let _ = progress_tx.send((scanned, total));
                },
                probe_token,
            )
            .await;
            (report, started.elapsed().as_millis() as u64)
        });

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    neighbor_handle.abort();
                    probe_handle.abort();
                    return;
                }
                maybe_progress = progress_rx.recv() => {
                    match maybe_progress {
                        Some((scanned, total)) => {
                            if output
                                .send(Message::ScanProgress {
                                    session_id,
                                    scanned,
                                    total,
                                })
                                .await
                                .is_err()
                            {
                                neighbor_handle.abort();
                                probe_handle.abort();
                                return;
                            }
                        }
                        None => break,
                    }
                }
            }
        }

        if cancel_token.is_cancelled() {
            return;
        }

        let (report, elapsed_ms): (TcpProbeReport, u64) = match probe_handle.await {
            Ok(value) => value,
            Err(_) => (TcpProbeReport::default(), 0),
        };

        if cancel_token.is_cancelled() {
            return;
        }

        let (_, evidence_by_ip) = match neighbor_handle.await {
            Ok(value) => value,
            Err(_) => (Vec::new(), Default::default()),
        };

        if cancel_token.is_cancelled() {
            return;
        }

        if output
            .send(Message::ScanOnlineDatasetReady {
                session_id,
                evidence_by_ip,
            })
            .await
            .is_err()
        {
            return;
        }

        if output
            .send(Message::ScanSshProbeFinished {
                session_id,
                report,
                elapsed_ms,
            })
            .await
            .is_err()
        {
            return;
        }

        let _ = output.send(Message::ScanFinished { session_id }).await;
    });

    Task::run(stream, |message| message).abortable()
}
