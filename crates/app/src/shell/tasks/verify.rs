use std::collections::HashMap;

use iced::Task;
use iced::futures::SinkExt;
use ssh_core::scanner::Device;
use ssh_core::ssh::auth::VerifyCredentialPair;
use tokio::sync::mpsc;

use crate::message::Message;

pub(super) fn spawn_verify_task(
    devices: Vec<Device>,
    credentials: Vec<VerifyCredentialPair>,
    ports: HashMap<String, u16>,
    session_id: u64,
) -> Task<Message> {
    let stream = iced::stream::channel::<Message>(100, async move |mut output| {
        let (progress_tx, mut progress_rx) = mpsc::unbounded_channel();
        let worker_devices = devices.clone();
        let worker_credentials = credentials.clone();
        let worker_ports = ports.clone();
        let worker = tokio::spawn(async move {
            let targets = worker_devices
                .iter()
                .map(|device| {
                    (
                        device.ip.clone(),
                        worker_ports.get(device.ip.as_str()).copied().unwrap_or(22),
                    )
                })
                .collect::<Vec<_>>();
            ssh_core::ssh::auth::verify_devices_multi(
                &targets,
                &worker_credentials,
                ssh_core::ssh::auth::SCAN_VERIFY_CONCURRENCY,
                move |ip, status, credential| {
                    let _ = progress_tx.send((ip.to_owned(), status, credential));
                },
            )
            .await
        });

        while let Some((ip, status, credential)) = progress_rx.recv().await {
            if output
                .send(Message::VerifyResult {
                    session_id,
                    ip,
                    status,
                    credential,
                })
                .await
                .is_err()
            {
                return;
            }
        }

        let _ = worker.await;
        let _ = output.send(Message::VerifyComplete { session_id }).await;
    });

    Task::run(stream, |message| message)
}
