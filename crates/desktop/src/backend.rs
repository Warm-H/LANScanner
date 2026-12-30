use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::Value;
use ssh_core::credential::store::{self, AppPaths};
use ssh_core::credential::{self, Credential};
use ssh_core::docker::Container;
use ssh_core::network::NetworkInterface;
use ssh_core::scanner::{
    self, DEFAULT_SWEEP_CONCURRENCY, DEFAULT_SWEEP_TIMEOUT, Device, DeviceStatus, HostProbeFinding,
    LayeredScanDevice, NeighborEvidence, PortScanConfig, ScanEvent, SshPortProbeStatus,
    TcpProbeReport,
};
use ssh_core::ssh::auth::{SCAN_VERIFY_CONCURRENCY, VerifyCredentialPair};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_util::sync::CancellationToken;

use crate::UserEvent;
use crate::connect::{self, LaunchCtx};
use crate::data::{self, HistoryDevice, ScanComparison, ScanHistoryEntry};
use crate::update;

mod demo;
mod snapshot;
mod util;

use util::{
    iface_key, merge_probe_finding, open_external, parse_concurrency, parse_ports, split_tokens,
    subnet_host_count,
};

const MAX_VERIFY_USERNAMES: usize = 4;
const MAX_VERIFY_PASSWORDS: usize = 4;
const MAX_VERIFY_PAIRS: usize = 8;
const RUN_LOG_LIMIT: usize = 200;
const MAX_PROBE_HOSTS: u64 = 4096;
const DEFAULT_CONCURRENCY: usize = DEFAULT_SWEEP_CONCURRENCY;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Chinese,
    English,
}

impl Lang {
    pub fn t(self, zh: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Chinese => zh,
            Lang::English => en,
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "en" => Lang::English,
            _ => Lang::Chinese,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ProbeInfo {
    pub(super) port: u16,
    pub(super) latency_ms: u32,
    pub(super) banner: Option<String>,
}

#[derive(Clone, Debug)]
struct LogEntry {
    time_ms: i64,
    tone: &'static str,
    text: String,
}

#[derive(Clone, Debug)]
struct Notice {
    tone: &'static str,
    message: String,
    seq: u64,
}

struct DockerView {
    ip: String,
    containers: Vec<Container>,
    selected: Option<String>,
}

#[derive(Clone)]
struct LiveSnapshot {
    online_devices: Vec<LayeredScanDevice>,
    evidence: HashMap<String, NeighborEvidence>,
    probe_info: HashMap<String, ProbeInfo>,
    verified_creds: HashMap<String, VerifyCredentialPair>,
    has_scanned: bool,
    comparison: Option<ScanComparison>,
    scan_finished_at: Option<i64>,
    scan_duration_ms: Option<u64>,
    scan_probe_elapsed_ms: Option<u64>,
    scan_total_targets: Option<usize>,
    scan_network_name: Option<String>,
    scan_subnet: Option<String>,
    current_history_id: Option<String>,
}

pub enum Ev {
    ScanProgress(u64, usize, usize),
    ScanFinding(u64, HostProbeFinding),
    ScanBanner(u64, String, u16, String),
    ScanEvidence(u64, HashMap<String, NeighborEvidence>),
    ScanProbe(u64, TcpProbeReport, u64),
    ScanDone(u64),
    VerifyResult(u64, String, DeviceStatus, Option<VerifyCredentialPair>),
    VerifyDone(u64),
    ConnectResult(String, Result<String, String>),
    DockerLoaded(String, Result<Vec<Container>, String>),
    DockerAttached(String, Result<String, String>),
    NetworksDetected(Vec<NetworkInterface>),
    UpdateChecked(Result<update::ReleaseInfo, String>, bool),
    UpdateSource(String),
    UpdateProgress(u64, Option<u64>),
    UpdateInstalled(Result<PathBuf, String>),
}

const AUTO_UPDATE_INITIAL_DELAY: Duration = Duration::from_secs(2);
const AUTO_UPDATE_INTERVAL: Duration = Duration::from_secs(30 * 60);

/// State of the GitHub release update check / self-update flow.
#[derive(Debug, Clone)]
struct UpdateState {
    /// idle | checking | available | up_to_date | error | downloading | restarting
    status: &'static str,
    info: Option<update::ReleaseInfo>,
    /// Mirror label currently used for the download (e.g. `gh-proxy.com 加速（1/5）`).
    source: Option<String>,
    downloaded: u64,
    total: Option<u64>,
    error: Option<String>,
    /// Whether automatic update checks (on startup & periodically) are enabled.
    auto_check: bool,
    /// Prevents overlapping silent background checks.
    auto_check_in_flight: bool,
    /// Local `HH:MM:SS` timestamp of the last successful check.
    last_checked_at: Option<String>,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            status: "idle",
            info: None,
            source: None,
            downloaded: 0,
            total: None,
            error: None,
            auto_check: true,
            auto_check_in_flight: false,
            last_checked_at: None,
        }
    }
}

pub struct App {
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    ev_tx: UnboundedSender<Ev>,
    lang: Lang,
    demo: Option<String>,
    demo_mode: bool,

    networks: Vec<NetworkInterface>,
    selected_network_id: Option<String>,
    is_refreshing: bool,
    target_input: String,
    ports_input: String,
    concurrency_input: String,
    username_input: String,
    password_input: String,
    vnc_enabled: bool,
    vnc_password: String,

    credentials: Vec<Credential>,
    app_paths: AppPaths,
    notes: BTreeMap<String, String>,
    history: Vec<ScanHistoryEntry>,
    viewing_history: Option<ScanHistoryEntry>,
    live_snapshot: Option<LiveSnapshot>,
    comparison: Option<ScanComparison>,
    current_history_id: Option<String>,

    is_scanning: bool,
    is_verifying: bool,
    is_connecting: bool,
    connection_status: Option<String>,
    active_launcher: Option<(String, String)>,
    scan_progress: Option<(usize, usize)>,
    verify_progress: Option<(usize, usize)>,
    verify_enqueued: usize,
    verify_completed: usize,
    has_scanned: bool,
    online_devices: Vec<LayeredScanDevice>,
    evidence: HashMap<String, NeighborEvidence>,
    probe_info: HashMap<String, ProbeInfo>,
    verified_creds: HashMap<String, VerifyCredentialPair>,
    verify_inflight: HashSet<String>,
    verified_ips: HashSet<String>,
    scan_session: u64,
    scan_started_at: Option<i64>,
    scan_finished_at: Option<i64>,
    scan_duration_ms: Option<u64>,
    scan_probe_elapsed_ms: Option<u64>,
    scan_total_targets: Option<usize>,
    scan_network_name: Option<String>,
    scan_subnet: Option<String>,
    cancel_token: Option<CancellationToken>,
    task_handles: Vec<tokio::task::JoinHandle<()>>,
    pending_history_update: bool,

    launch_caches: std::sync::Arc<connect::LaunchCaches>,
    recent_connected: Vec<String>,
    logs: Vec<LogEntry>,
    notice: Option<Notice>,
    notice_seq: u64,
    docker: Option<DockerView>,
    update: UpdateState,

    dirty: bool,
    last_push: Instant,
}

pub fn spawn_backend(
    cmd_rx: UnboundedReceiver<Value>,
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    demo: Option<String>,
) {
    std::thread::Builder::new()
        .name("lanscanner-backend".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(
                    std::thread::available_parallelism()
                        .map(|n| n.get().clamp(4, 8))
                        .unwrap_or(6),
                )
                .build()
                .expect("tokio runtime");
            rt.block_on(async move {
                let (ev_tx, ev_rx) = unbounded_channel::<Ev>();
                let mut app = App::new(proxy, ev_tx, demo);
                app.run(cmd_rx, ev_rx).await;
            });
        })
        .expect("spawn backend thread");
}

impl App {
    fn new(
        proxy: tao::event_loop::EventLoopProxy<UserEvent>,
        ev_tx: UnboundedSender<Ev>,
        demo: Option<String>,
    ) -> Self {
        platform::network::ensure_registered();
        let config = store::load_config().unwrap_or_else(|error| {
            eprintln!("[WARN] load config failed: {error}");
            Default::default()
        });
        let credentials = credential::credentials_from_config(&config);
        let notes = data::load_notes().unwrap_or_default();
        let history = data::load_history().unwrap_or_default();
        let demo_mode = demo.is_some();
        let mut app = Self {
            proxy,
            ev_tx,
            lang: Lang::Chinese,
            demo,
            demo_mode,
            networks: Vec::new(),
            selected_network_id: None,
            is_refreshing: false,
            target_input: String::new(),
            ports_input: String::from("22"),
            concurrency_input: DEFAULT_CONCURRENCY.to_string(),
            username_input: String::new(),
            password_input: String::new(),
            vnc_enabled: false,
            vnc_password: String::new(),
            credentials,
            app_paths: config.app_paths,
            notes,
            history,
            viewing_history: None,
            live_snapshot: None,
            comparison: None,
            current_history_id: None,
            is_scanning: false,
            is_verifying: false,
            is_connecting: false,
            connection_status: None,
            active_launcher: None,
            scan_progress: None,
            verify_progress: None,
            verify_enqueued: 0,
            verify_completed: 0,
            has_scanned: false,
            online_devices: Vec::new(),
            evidence: HashMap::new(),
            probe_info: HashMap::new(),
            verified_creds: HashMap::new(),
            verify_inflight: HashSet::new(),
            verified_ips: HashSet::new(),
            scan_session: 0,
            scan_started_at: None,
            scan_finished_at: None,
            scan_duration_ms: None,
            scan_probe_elapsed_ms: None,
            scan_total_targets: None,
            scan_network_name: None,
            scan_subnet: None,
            cancel_token: None,
            task_handles: Vec::new(),
            pending_history_update: false,
            launch_caches: connect::LaunchCaches::new(),
            recent_connected: Vec::new(),
            logs: Vec::new(),
            notice: None,
            notice_seq: 0,
            docker: None,
            update: UpdateState::default(),
            dirty: true,
            last_push: Instant::now() - Duration::from_secs(1),
        };
        if app.demo_mode {
            app.seed_demo();
            if app.demo.as_deref() == Some("update") {
                app.seed_demo_update();
            }
        }
        app
    }

    async fn run(
        &mut self,
        mut cmd_rx: UnboundedReceiver<Value>,
        mut ev_rx: UnboundedReceiver<Ev>,
    ) {
        if self.demo_mode {
            self.push_state_now();
        } else {
            // Paint the shell immediately and let adapter detection finish in the
            // background: it shells out to system tools on Windows and takes long
            // enough that awaiting it here used to leave the window blank.
            self.refresh_networks();
            self.push_state_now();
            connect::prewarm_tool_paths(&self.app_paths, &self.launch_caches);
        }
        let mut ticker = tokio::time::interval(Duration::from_millis(50));
        let mut auto_update_ticker = tokio::time::interval_at(
            tokio::time::Instant::now() + AUTO_UPDATE_INITIAL_DELAY,
            AUTO_UPDATE_INTERVAL,
        );
        auto_update_ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                cmd = cmd_rx.recv() => {
                    match cmd {
                        Some(value) => self.handle_command(value).await,
                        None => break,
                    }
                }
                Some(ev) = ev_rx.recv() => self.handle_event(ev),
                _ = auto_update_ticker.tick(), if !self.demo_mode => {
                    if self.update.auto_check {
                        self.start_background_update_check();
                    }
                }
                _ = ticker.tick() => {
                    if self.dirty && self.last_push.elapsed() >= Duration::from_millis(40) {
                        self.push_state_now();
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // State helpers
    // ------------------------------------------------------------------

    fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    fn push_state_now(&mut self) {
        let state = self.build_state();
        let json = state.to_string();
        let _ = self.proxy.send_event(UserEvent::State(json));
        self.dirty = false;
        self.last_push = Instant::now();
    }

    fn push_log(&mut self, tone: &'static str, text: impl Into<String>) {
        self.logs.push(LogEntry {
            time_ms: data::now_unix_millis(),
            tone,
            text: text.into(),
        });
        if self.logs.len() > RUN_LOG_LIMIT {
            let overflow = self.logs.len() - RUN_LOG_LIMIT;
            self.logs.drain(0..overflow);
        }
        self.mark_dirty();
    }

    fn set_notice(&mut self, tone: &'static str, message: impl Into<String>) {
        self.notice_seq = self.notice_seq.wrapping_add(1);
        self.notice = Some(Notice {
            tone,
            message: message.into(),
            seq: self.notice_seq,
        });
        self.mark_dirty();
    }

    fn clear_notice(&mut self) {
        self.notice = None;
    }

    fn selected_network(&self) -> Option<&NetworkInterface> {
        let id = self.selected_network_id.as_deref()?;
        self.networks.iter().find(|network| network.id == id)
    }

    // ------------------------------------------------------------------
    // Command handling
    // ------------------------------------------------------------------

    async fn handle_command(&mut self, value: Value) {
        let Some(cmd) = value.get("cmd").and_then(Value::as_str).map(str::to_owned) else {
            return;
        };
        let arg = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };

        match cmd.as_str() {
            "ready" => self.push_state_now(),
            "check_update" => self.start_update_check(true),
            "set_auto_check_update" => {
                if let Some(enabled) = value.get("value").and_then(Value::as_bool) {
                    self.set_auto_check_update(enabled);
                }
            }
            "install_update" => self.start_update_install(),
            "refresh_networks" => {
                self.refresh_networks();
                self.push_state_now();
            }
            "select_network" => {
                let id = arg("id");
                if self.networks.iter().any(|network| network.id == id)
                    && self.selected_network_id.as_deref() != Some(id.as_str())
                {
                    self.selected_network_id = Some(id);
                    if let Some(range) = self
                        .selected_network()
                        .map(|network| network.ip_range.clone())
                    {
                        self.target_input = range;
                    }
                    self.clear_scan_results();
                }
                self.mark_dirty();
            }
            "set_target" => {
                if !self.is_busy() {
                    self.target_input = arg("value");
                    self.clear_notice();
                }
                self.mark_dirty();
            }
            "set_ports" => {
                if !self.is_busy() {
                    self.ports_input = arg("value");
                    self.clear_notice();
                }
                self.mark_dirty();
            }
            "set_concurrency" => {
                if !self.is_busy() {
                    self.concurrency_input = arg("value");
                    self.clear_notice();
                }
                self.mark_dirty();
            }
            "set_username" => {
                if !self.is_busy() {
                    self.username_input = arg("value");
                    self.sync_password_from_saved();
                }
                self.mark_dirty();
            }
            "set_password" => {
                if !self.is_busy() {
                    self.password_input = arg("value");
                }
                self.mark_dirty();
            }
            "toggle_vnc" => {
                if !self.is_busy() {
                    self.vnc_enabled = !self.vnc_enabled;
                }
                self.mark_dirty();
            }
            "set_vnc_password" => {
                if !self.is_busy() {
                    self.vnc_password = arg("value");
                }
                self.mark_dirty();
            }
            "select_user" => {
                let username = arg("username");
                if let Some(cred) = self
                    .credentials
                    .iter()
                    .find(|c| c.username == username)
                    .cloned()
                {
                    self.password_input = cred.password.clone().unwrap_or_default();
                    self.username_input = cred.username;
                }
                self.mark_dirty();
            }
            "add_credential" => {
                let username = arg("username").trim().to_owned();
                let password = arg("password");
                if username.is_empty() || self.credentials.iter().any(|c| c.username == username) {
                    self.set_notice(
                        "warning",
                        self.lang.t(
                            "用户名不能为空或已存在",
                            "Username is empty or already exists",
                        ),
                    );
                } else {
                    let password = (!password.trim().is_empty()).then_some(password);
                    match store::add_credential(&username, password.as_deref()) {
                        Ok(config) => {
                            self.apply_config(config);
                            self.set_notice(
                                "success",
                                self.lang.t("凭据已保存", "Credential saved"),
                            );
                        }
                        Err(error) => self.set_notice(
                            "error",
                            format!(
                                "{}: {error}",
                                self.lang.t("保存凭据失败", "Failed to save credential")
                            ),
                        ),
                    }
                }
                self.mark_dirty();
            }
            "update_credential_password" => {
                let username = arg("username");
                let password = arg("password");
                if password.trim().is_empty() {
                    self.set_notice(
                        "warning",
                        self.lang.t("请输入新密码", "Enter a new password"),
                    );
                } else {
                    match store::update_credential_password(&username, &password) {
                        Ok(config) => {
                            self.apply_config(config);
                            self.set_notice(
                                "success",
                                self.lang.t("密码已更新", "Password updated"),
                            );
                        }
                        Err(error) => self.set_notice(
                            "error",
                            format!(
                                "{}: {error}",
                                self.lang.t("更新密码失败", "Failed to update password")
                            ),
                        ),
                    }
                }
                self.mark_dirty();
            }
            "remove_credential" => {
                let id = arg("id");
                match store::remove_credential(&id) {
                    Ok(config) => {
                        self.apply_config(config);
                        self.set_notice("success", self.lang.t("凭据已删除", "Credential removed"));
                    }
                    Err(error) => self.set_notice(
                        "error",
                        format!(
                            "{}: {error}",
                            self.lang.t("删除凭据失败", "Failed to remove credential")
                        ),
                    ),
                }
                self.mark_dirty();
            }
            "set_note" => {
                let ip = arg("ip");
                let note = arg("note");
                if note.trim().is_empty() {
                    self.notes.remove(&ip);
                } else {
                    self.notes.insert(ip, note);
                }
                if let Err(error) = data::save_notes(&self.notes) {
                    self.set_notice("error", error);
                }
                self.mark_dirty();
            }
            "start_scan" => self.start_scan(),
            "cancel_scan" => self.cancel_scan(),
            "start_verify" => self.start_verify(),
            "view_history" => {
                let id = arg("id");
                self.view_history(&id);
            }
            "exit_history" => self.exit_history_view(),
            "delete_history" => {
                let id = arg("id");
                self.delete_history(&id);
            }
            "export_results" => self.export_results(),
            "set_lang" => {
                self.lang = Lang::from_key(&arg("lang"));
                self.mark_dirty();
            }
            "launch" => {
                let ip = arg("ip");
                let tool = arg("tool");
                self.start_launch(ip, tool);
            }
            "close_docker" => {
                self.docker = None;
                self.is_connecting = false;
                self.connection_status = None;
                self.active_launcher = None;
                self.mark_dirty();
            }
            "docker_attach" => {
                let container_id = arg("container_id");
                self.attach_container(container_id);
            }
            "open_url" => {
                let url = arg("url");
                open_external(&url);
            }
            _ => {}
        }
    }

    fn is_busy(&self) -> bool {
        self.is_scanning || self.is_verifying || self.is_connecting
    }

    fn apply_config(&mut self, config: ssh_core::credential::store::AppConfig) {
        self.app_paths = config.app_paths.clone();
        self.credentials = credential::credentials_from_config(&config);
    }

    fn sync_password_from_saved(&mut self) {
        let username = self.username_input.trim();
        if let Some(cred) = self.credentials.iter().find(|c| c.username == username)
            && self.password_input.trim().is_empty()
        {
            self.password_input = cred.password.clone().unwrap_or_default();
        }
    }

    /// Starts adapter detection in the background. The result is delivered as
    /// [`Ev::NetworksDetected`] so the command loop stays responsive while the
    /// platform enumerates interfaces.
    fn refresh_networks(&mut self) {
        if self.is_refreshing || self.is_busy() {
            return;
        }
        self.is_refreshing = true;
        self.mark_dirty();
        let ev_tx = self.ev_tx.clone();
        tokio::spawn(async move {
            let networks = ssh_core::network::detect_interfaces().await;
            let _ = ev_tx.send(Ev::NetworksDetected(networks));
        });
    }

    fn apply_detected_networks(&mut self, networks: Vec<NetworkInterface>) {
        self.is_refreshing = false;
        if self.demo_mode {
            self.mark_dirty();
            return;
        }
        self.networks = networks;
        let selection_valid = self
            .selected_network_id
            .as_deref()
            .is_some_and(|id| self.networks.iter().any(|network| network.id == id));
        if !selection_valid {
            self.selected_network_id = self
                .networks
                .iter()
                .find(|network| iface_key(network) == "wifi" || iface_key(network) == "ethernet")
                .or_else(|| self.networks.first())
                .map(|network| network.id.clone());
        }
        if let Some(range) = self
            .selected_network()
            .map(|network| network.ip_range.clone())
            && (self.target_input.trim().is_empty() || !selection_valid)
        {
            self.target_input = range;
        }
        self.mark_dirty();
    }

    fn clear_scan_results(&mut self) {
        self.online_devices.clear();
        self.evidence.clear();
        self.probe_info.clear();
        self.verified_creds.clear();
        self.has_scanned = false;
        self.scan_progress = None;
        self.verify_progress = None;
        self.comparison = None;
        self.viewing_history = None;
        self.current_history_id = None;
        self.scan_finished_at = None;
        self.scan_duration_ms = None;
        self.scan_probe_elapsed_ms = None;
        self.scan_total_targets = None;
        self.logs.clear();
    }

    // ------------------------------------------------------------------
    // Scan
    // ------------------------------------------------------------------

    fn start_scan(&mut self) {
        if self.is_busy() {
            return;
        }
        if self.viewing_history.is_some() {
            self.exit_history_view();
        }
        let Some(network) = self.selected_network().cloned() else {
            self.set_notice(
                "warning",
                self.lang.t(
                    "请先选择一个可用的网络接口",
                    "Select a network interface first",
                ),
            );
            return;
        };
        let target_text = self.target_input.trim().to_owned();
        let Ok(subnet) = target_text.parse::<ipnet::Ipv4Net>() else {
            self.set_notice(
                "warning",
                self.lang.t(
                    "目标网段格式不正确，请输入 CIDR 格式，例如 192.168.1.0/24",
                    "Invalid subnet. Use CIDR, e.g. 192.168.1.0/24",
                ),
            );
            return;
        };
        let host_count = subnet_host_count(subnet);
        if host_count == 0 || host_count > MAX_PROBE_HOSTS {
            self.set_notice(
                "warning",
                self.lang.t(
                    "目标网段过大（最多 4096 台主机），请输入 /20 或更小的网段",
                    "Subnet too large (max 4096 hosts). Use /20 or smaller",
                ),
            );
            return;
        }
        let ports = match parse_ports(self.lang, &self.ports_input) {
            Ok(ports) => ports,
            Err(message) => {
                self.set_notice("warning", message);
                return;
            }
        };
        let concurrency = match parse_concurrency(self.lang, &self.concurrency_input) {
            Ok(value) => value,
            Err(message) => {
                self.set_notice("warning", message);
                return;
            }
        };

        self.cancel_tasks();
        self.clear_notice();
        self.scan_session += 1;
        let session = self.scan_session;
        self.is_scanning = true;
        self.has_scanned = false;
        self.scan_progress = Some((0, 0));
        self.verify_progress = None;
        self.online_devices.clear();
        self.evidence.clear();
        self.probe_info.clear();
        self.verified_creds.clear();
        self.verify_inflight.clear();
        self.verified_ips.clear();
        self.verify_enqueued = 0;
        self.verify_completed = 0;
        self.comparison = None;
        self.current_history_id = None;
        self.pending_history_update = false;
        self.scan_started_at = Some(data::now_unix_millis());
        self.scan_finished_at = None;
        self.scan_duration_ms = None;
        self.scan_probe_elapsed_ms = None;
        self.scan_total_targets = None;
        self.scan_network_name = Some(network.name.clone());
        self.scan_subnet = Some(target_text.clone());
        self.logs.clear();
        let ports_text = ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let start_text = match self.lang {
            Lang::Chinese => {
                format!("开始扫描 {target_text} · 端口 {ports_text} · 并发 {concurrency}")
            }
            Lang::English => format!(
                "Scan started {target_text} · ports {ports_text} · concurrency {concurrency}"
            ),
        };
        self.push_log("info", start_text);
        self.mark_dirty();

        let ev_tx = self.ev_tx.clone();
        let token = CancellationToken::new();
        self.cancel_token = Some(token.clone());
        let local_ip = network.local_ip.clone();
        let target_subnet = target_text.clone();

        let handle = tokio::spawn(async move {
            let started = Instant::now();

            // 1. Fire non-blocking UDP ARP priming burst (< 1 ms) concurrently with
            //    stage-1 TCP probing so the OS ARP table fills during the sweep.
            let prime_handle = {
                let local_ip = local_ip.clone();
                let subnet = target_subnet.clone();
                tokio::spawn(async move {
                    platform::network::prime_subnet_neighbors(&local_ip, &subnet).await;
                })
            };

            // 2. Immediately grab any already-cached ARP evidence (< 0.5 ms on Windows)
            //    so streaming findings already have vendor/MAC identity.
            let (_, initial_evidence) =
                platform::network::snapshot_subnet_neighbors(&local_ip, &target_subnet).await;
            if !initial_evidence.is_empty() && !token.is_cancelled() {
                let _ = ev_tx.send(Ev::ScanEvidence(session, initial_evidence));
            }

            let ev_tx_stream = ev_tx.clone();
            let ev_tx_alive = ev_tx.clone();
            let local_ip_alive = local_ip.clone();
            let subnet_alive = target_subnet.clone();

            let report = scanner::scan_hosts_ports_streaming(
                PortScanConfig {
                    local_ip: local_ip.clone(),
                    subnet: target_subnet.clone(),
                    ports,
                    concurrency,
                    timeout: DEFAULT_SWEEP_TIMEOUT,
                },
                move || async move {
                    let _ = prime_handle.await;
                    let (alive_ips, evidence) = platform::network::snapshot_subnet_neighbors(
                        &local_ip_alive,
                        &subnet_alive,
                    )
                    .await;
                    if !evidence.is_empty() {
                        let _ = ev_tx_alive.send(Ev::ScanEvidence(session, evidence));
                    }
                    alive_ips
                },
                move |event| match event {
                    ScanEvent::Progress { scanned, total } => {
                        let _ = ev_tx_stream.send(Ev::ScanProgress(session, scanned, total));
                    }
                    ScanEvent::Finding(finding) => {
                        let _ = ev_tx_stream.send(Ev::ScanFinding(session, finding));
                    }
                    ScanEvent::Banner { ip, port, banner } => {
                        let _ = ev_tx_stream.send(Ev::ScanBanner(session, ip, port, banner));
                    }
                },
                token.clone(),
            )
            .await;

            if token.is_cancelled() {
                return;
            }
            let elapsed = started.elapsed().as_millis() as u64;
            // One final ultra-fast (< 0.5 ms) ARP table read captures any straggling
            // L2 responses triggered by the secondary port sweep.
            let (_, final_evidence) =
                platform::network::snapshot_subnet_neighbors(&local_ip, &target_subnet).await;
            if !final_evidence.is_empty() {
                let _ = ev_tx.send(Ev::ScanEvidence(session, final_evidence));
            }
            let _ = ev_tx.send(Ev::ScanProbe(session, report, elapsed));
            let _ = ev_tx.send(Ev::ScanDone(session));
        });
        self.task_handles.push(handle);
    }

    fn cancel_scan(&mut self) {
        if !self.is_scanning && self.scan_progress.is_none() {
            return;
        }
        self.cancel_tasks();
        self.scan_session += 1;
        self.is_scanning = false;
        self.is_verifying = false;
        self.scan_progress = None;
        self.verify_progress = None;
        self.pending_history_update = false;
        self.has_scanned = !self.online_devices.is_empty();
        let text = self
            .lang
            .t(
                "扫描已停止，已保留当前已发现的结果",
                "Scan stopped; discovered results are kept",
            )
            .to_owned();
        self.push_log("warning", text.clone());
        self.set_notice("warning", text);
    }

    fn cancel_tasks(&mut self) {
        if let Some(token) = self.cancel_token.take() {
            token.cancel();
        }
        for handle in self.task_handles.drain(..) {
            handle.abort();
        }
    }

    // ------------------------------------------------------------------
    // Verify
    // ------------------------------------------------------------------

    fn resolve_pairs(&self) -> Option<Vec<VerifyCredentialPair>> {
        let usernames = split_tokens(&self.username_input);
        if usernames.is_empty() {
            return None;
        }
        let passwords = split_tokens(&self.password_input);
        let mut pairs = Vec::new();
        if passwords.is_empty() {
            for username in usernames.into_iter().take(MAX_VERIFY_USERNAMES) {
                pairs.push(VerifyCredentialPair {
                    username,
                    password: None,
                });
            }
        } else {
            'outer: for username in usernames.into_iter().take(MAX_VERIFY_USERNAMES) {
                for password in passwords.iter().take(MAX_VERIFY_PASSWORDS) {
                    pairs.push(VerifyCredentialPair {
                        username: username.clone(),
                        password: Some(password.clone()),
                    });
                    if pairs.len() >= MAX_VERIFY_PAIRS {
                        break 'outer;
                    }
                }
            }
        }
        Some(pairs)
    }

    fn start_verify(&mut self) {
        if self.is_scanning || self.is_verifying || self.is_connecting {
            return;
        }
        let Some(pairs) = self.resolve_pairs() else {
            self.set_notice(
                "warning",
                self.lang
                    .t("请先填写 SSH 用户名", "Enter an SSH username first"),
            );
            return;
        };
        let devices: Vec<Device> = self
            .online_devices
            .iter()
            .filter(|layered| layered.ssh_port_status == SshPortProbeStatus::Open)
            .map(|layered| layered.device.clone())
            .collect();
        if devices.is_empty() {
            self.set_notice(
                "warning",
                self.lang.t(
                    "当前没有可验证的 SSH 设备，请先完成扫描",
                    "No SSH-ready devices to verify yet",
                ),
            );
            return;
        }
        for layered in &mut self.online_devices {
            layered.device.status = DeviceStatus::Untested;
        }
        self.verified_creds.clear();
        self.verify_inflight.clear();
        self.verified_ips.clear();
        self.verify_enqueued = 0;
        self.verify_completed = 0;
        self.clear_notice();
        self.pending_history_update =
            self.current_history_id.is_some() && self.viewing_history.is_none();
        let count = devices.len();
        let pair_count = pairs.len();
        let text = match self.lang {
            Lang::Chinese => format!("开始验证 {count} 台 SSH 主机（{pair_count} 组凭据）"),
            Lang::English => {
                format!("Verifying {count} SSH hosts with {pair_count} credential pair(s)")
            }
        };
        self.push_log("info", text);
        self.start_verify_with(devices, pairs, true);
    }

    fn start_verify_with(
        &mut self,
        devices: Vec<Device>,
        pairs: Vec<VerifyCredentialPair>,
        _manual: bool,
    ) {
        let mut queued = Vec::new();
        for device in devices {
            if self.verify_inflight.contains(&device.ip) || self.verified_ips.contains(&device.ip) {
                continue;
            }
            self.verify_inflight.insert(device.ip.clone());
            queued.push(device);
        }
        if queued.is_empty() {
            return;
        }
        self.verify_enqueued += queued.len();
        self.is_verifying = true;
        self.verify_progress = Some((self.verify_completed, self.verify_enqueued));
        let session = self.scan_session;
        let targets: Vec<(String, u16)> = queued
            .iter()
            .map(|device| {
                let port = self
                    .probe_info
                    .get(&device.ip)
                    .map(|info| info.port)
                    .unwrap_or(22);
                (device.ip.clone(), port)
            })
            .collect();
        self.mark_dirty();

        let ev_tx_results = self.ev_tx.clone();
        let handle = tokio::spawn(async move {
            let sender = ev_tx_results.clone();
            ssh_core::ssh::auth::verify_devices_multi(
                &targets,
                &pairs,
                SCAN_VERIFY_CONCURRENCY,
                move |ip, status, credential| {
                    let _ =
                        sender.send(Ev::VerifyResult(session, ip.to_owned(), status, credential));
                },
            )
            .await;
            let _ = ev_tx_results.send(Ev::VerifyDone(session));
        });
        self.task_handles.push(handle);
    }

    // ------------------------------------------------------------------
    // Events
    // ------------------------------------------------------------------

    fn remember_connected(&mut self, ip: &str) {
        self.recent_connected.retain(|item| item != ip);
        self.recent_connected.insert(0, ip.to_owned());
        self.recent_connected.truncate(16);
    }

    fn handle_event(&mut self, ev: Ev) {
        match ev {
            Ev::NetworksDetected(networks) => self.apply_detected_networks(networks),
            Ev::UpdateChecked(result, manual) => self.handle_update_checked(result, manual),
            Ev::UpdateSource(label) => {
                self.update.source = Some(label);
                self.update.downloaded = 0;
                self.mark_dirty();
            }
            Ev::UpdateProgress(downloaded, total) => {
                self.update.downloaded = downloaded;
                if total.is_some() {
                    self.update.total = total;
                }
                self.mark_dirty();
            }
            Ev::UpdateInstalled(result) => self.handle_update_installed(result),
            Ev::ScanProgress(session, scanned, total) => {
                if session == self.scan_session {
                    self.scan_progress = Some((scanned, total));
                    // Push lightweight progress directly without full-state JSON rebuild.
                    let _ = self.proxy.send_event(UserEvent::Progress(scanned, total));
                }
            }
            Ev::ScanFinding(session, finding) => {
                if session != self.scan_session {
                    return;
                }
                merge_probe_finding(&mut self.probe_info, &finding);
                if let Some(existing) = self
                    .online_devices
                    .iter_mut()
                    .find(|l| l.device.ip == finding.ip)
                {
                    existing.ssh_port_status = SshPortProbeStatus::Open;
                } else {
                    let evidence = self.evidence.get(finding.ip.as_str());
                    let device =
                        scanner::device_from_identity_evidence(finding.ip.clone(), evidence);
                    self.online_devices.push(LayeredScanDevice {
                        device,
                        ssh_port_status: SshPortProbeStatus::Open,
                    });
                    self.online_devices.sort_by(|left, right| {
                        scanner::compare_devices_by_ip(&left.device, &right.device)
                    });
                }
                self.mark_dirty();
            }
            Ev::ScanBanner(session, ip, port, banner) => {
                if session != self.scan_session {
                    return;
                }
                if let Some(info) = self.probe_info.get_mut(&ip)
                    && (info.port == port || info.banner.is_none())
                {
                    info.banner = Some(banner);
                    self.mark_dirty();
                }
            }
            Ev::ScanEvidence(session, evidence) => {
                if session == self.scan_session {
                    for (ip, ev) in evidence {
                        self.evidence
                            .entry(ip)
                            .and_modify(|current| {
                                if current.mac_address.is_none() {
                                    current.mac_address = ev.mac_address.clone();
                                }
                                if current.hostname.is_none() {
                                    current.hostname = ev.hostname.clone();
                                }
                                if current.mdns_name.is_none() {
                                    current.mdns_name = ev.mdns_name.clone();
                                }
                            })
                            .or_insert(ev);
                    }
                    // Refresh names on already-streamed devices as MAC/OUI evidence arrives.
                    for layered in &mut self.online_devices {
                        if let Some(ev) = self.evidence.get(layered.device.ip.as_str()) {
                            let updated = scanner::classify_device_identity(
                                layered.device.ip.as_str(),
                                Some(ev),
                            );
                            layered.device.name = updated.display_name;
                            layered.device.identity_kind = updated.kind;
                            layered.device.device_type = updated.device_type;
                        }
                    }
                    self.mark_dirty();
                }
            }
            Ev::ScanProbe(session, report, elapsed_ms) => {
                if session != self.scan_session {
                    return;
                }
                self.apply_probe_report(report, elapsed_ms);
            }
            Ev::ScanDone(session) => {
                if session != self.scan_session {
                    return;
                }
                self.is_scanning = false;
                self.scan_progress = None;
                self.scan_finished_at = Some(data::now_unix_millis());
                if let Some(started) = self.scan_started_at {
                    self.scan_duration_ms =
                        Some(data::now_unix_millis().saturating_sub(started).max(0) as u64);
                }
                self.finalize_history();
                self.mark_dirty();
            }
            Ev::VerifyResult(session, ip, status, credential) => {
                if session != self.scan_session {
                    return;
                }
                if let Some(layered) = self.online_devices.iter_mut().find(|l| l.device.ip == ip) {
                    layered.device.status = status;
                }
                if let Some(pair) = credential {
                    self.verified_creds.insert(ip.clone(), pair);
                }
                self.verify_inflight.remove(&ip);
                self.verified_ips.insert(ip.clone());
                self.verify_completed = self.verify_completed.saturating_add(1);
                self.verify_progress = Some((self.verify_completed, self.verify_enqueued));
                let tone = match status {
                    DeviceStatus::Ready => "success",
                    DeviceStatus::Denied | DeviceStatus::Error => "error",
                    DeviceStatus::Untested => "info",
                };
                let text = match (self.lang, status) {
                    (Lang::Chinese, DeviceStatus::Ready) => format!("{ip} 验证成功"),
                    (Lang::English, DeviceStatus::Ready) => format!("{ip} verified"),
                    (Lang::Chinese, DeviceStatus::Denied) => format!("{ip} 凭据验证失败"),
                    (Lang::English, DeviceStatus::Denied) => {
                        format!("{ip} credential check failed")
                    }
                    (Lang::Chinese, DeviceStatus::Error) => format!("{ip} 验证异常"),
                    (Lang::English, DeviceStatus::Error) => format!("{ip} verification error"),
                    (_, DeviceStatus::Untested) => format!("{ip} untested"),
                };
                self.push_log(tone, text);
            }
            Ev::VerifyDone(session) => {
                if session != self.scan_session {
                    return;
                }
                self.is_verifying = false;
                self.verify_progress = None;
                let verified = self
                    .online_devices
                    .iter()
                    .filter(|l| l.device.status == DeviceStatus::Ready)
                    .count();
                let total = self.verify_enqueued;
                let text = match self.lang {
                    Lang::Chinese => format!("验证完成：{verified}/{total} 台验证成功"),
                    Lang::English => format!("Verification finished: {verified}/{total} verified"),
                };
                self.push_log(if verified > 0 { "success" } else { "warning" }, text);
                if self.pending_history_update {
                    self.pending_history_update = false;
                    self.finalize_history();
                }
                self.mark_dirty();
            }
            Ev::ConnectResult(ip, result) => {
                self.is_connecting = false;
                self.connection_status = None;
                self.active_launcher = None;
                match result {
                    Ok(message) => {
                        self.remember_connected(&ip);
                        self.push_log("success", message.clone());
                        self.set_notice("success", message);
                    }
                    Err(message) => {
                        self.push_log("error", message.clone());
                        self.set_notice("error", message);
                    }
                }
                self.mark_dirty();
            }
            Ev::DockerLoaded(ip, result) => {
                self.is_connecting = false;
                self.connection_status = None;
                self.active_launcher = None;
                match result {
                    Ok(containers) => {
                        let selected = containers.first().map(|c| c.id.clone());
                        self.docker = Some(DockerView {
                            ip,
                            containers,
                            selected,
                        });
                    }
                    Err(error) => {
                        let message = format!(
                            "{}: {error}",
                            self.lang
                                .t("读取 Docker 容器失败", "Failed to list Docker containers")
                        );
                        self.push_log("error", message.clone());
                        self.set_notice("error", message);
                    }
                }
                self.mark_dirty();
            }
            Ev::DockerAttached(ip, result) => {
                self.is_connecting = false;
                self.connection_status = None;
                self.active_launcher = None;
                match result {
                    Ok(message) => {
                        self.remember_connected(&ip);
                        self.push_log("success", message.clone());
                        self.set_notice("success", message);
                        self.docker = None;
                    }
                    Err(message) => {
                        self.push_log("error", message.clone());
                        self.set_notice("error", message);
                    }
                }
                self.mark_dirty();
            }
        }
    }

    fn apply_probe_report(&mut self, report: TcpProbeReport, elapsed_ms: u64) {
        let mut probe_info: HashMap<String, ProbeInfo> = HashMap::new();
        for finding in &report.findings {
            merge_probe_finding(&mut probe_info, finding);
        }

        let target_subnet = self
            .scan_subnet
            .as_deref()
            .and_then(|text| text.parse::<ipnet::Ipv4Net>().ok());
        let mut online_ips: Vec<String> = self.evidence.keys().cloned().collect();
        online_ips.extend(report.open_hosts.iter().cloned());
        if let Some(subnet) = target_subnet {
            online_ips.retain(|ip| {
                ip.parse::<std::net::Ipv4Addr>()
                    .map(|addr| subnet.contains(&addr))
                    .unwrap_or(false)
            });
        }
        online_ips.sort();
        online_ips.dedup();

        let layered = scanner::build_layered_scan_devices_from_probe_report(
            online_ips,
            &report,
            self.evidence.clone(),
        );
        self.online_devices = layered.online_devices;
        self.probe_info = probe_info;
        let port_count = parse_ports(self.lang, &self.ports_input)
            .map(|p| p.len())
            .unwrap_or(1)
            .max(1);
        self.scan_total_targets = Some(report.candidate_hosts.len().saturating_mul(port_count));
        self.scan_probe_elapsed_ms = Some(elapsed_ms);
        self.has_scanned = true;

        let online = self.online_devices.len();
        let ssh_ready = self
            .online_devices
            .iter()
            .filter(|l| l.ssh_port_status == SshPortProbeStatus::Open)
            .count();
        let elapsed_text = data::format_duration(elapsed_ms);
        let summary = match self.lang {
            Lang::Chinese => {
                format!("扫描完成：{online} 台在线，{ssh_ready} 台 SSH 可达（用时 {elapsed_text}）")
            }
            Lang::English => format!(
                "Scan complete: {online} online, {ssh_ready} SSH-reachable ({elapsed_text})"
            ),
        };
        self.push_log("success", summary);

        // Enrich online devices with LAN hostnames (NetBIOS NBSTAT) asynchronously
        // in the background so scan completion stays instant while device cards gain
        // real hostnames within ~10-160 ms.
        if !self.demo_mode && !self.online_devices.is_empty() {
            let ips: Vec<String> = self
                .online_devices
                .iter()
                .map(|l| l.device.ip.clone())
                .collect();
            let local_ip = self
                .selected_network()
                .map(|n| n.local_ip.clone())
                .unwrap_or_default();
            let session = self.scan_session;
            let ev_tx = self.ev_tx.clone();
            tokio::spawn(async move {
                let names = platform::network::resolve_lan_hostnames(&local_ip, ips).await;
                if !names.is_empty() {
                    let _ = ev_tx.send(Ev::ScanEvidence(session, names));
                }
            });
        }

        if !self.username_input.trim().is_empty()
            && let Some(pairs) = self.resolve_pairs()
        {
            let devices: Vec<Device> = self
                .online_devices
                .iter()
                .filter(|l| l.ssh_port_status == SshPortProbeStatus::Open)
                .map(|l| l.device.clone())
                .collect();
            if !devices.is_empty() {
                self.pending_history_update = false;
                self.start_verify_with(devices, pairs, false);
            }
        }
        self.mark_dirty();
    }

    // ------------------------------------------------------------------
    // Update (GitHub Releases)
    // ------------------------------------------------------------------

    /// Checks the latest GitHub release. Manual checks surface errors and an
    /// "up to date" result; automatic startup & periodic checks stay silent
    /// unless a newer version exists.
    fn start_update_check(&mut self, manual: bool) {
        if matches!(
            self.update.status,
            "checking" | "downloading" | "restarting"
        ) {
            return;
        }
        self.update.status = "checking";
        self.update.error = None;
        self.mark_dirty();
        self.push_state_now();
        let ev_tx = self.ev_tx.clone();
        tokio::spawn(async move {
            let result = tokio::task::spawn_blocking(update::fetch_latest)
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            let _ = ev_tx.send(Ev::UpdateChecked(result, manual));
        });
    }

    /// Runs a silent background check without spinning the top-bar update icon
    /// or disrupting an already-available update prompt.
    fn start_background_update_check(&mut self) {
        if self.update.auto_check_in_flight
            || matches!(
                self.update.status,
                "checking" | "downloading" | "restarting"
            )
        {
            return;
        }
        self.update.auto_check_in_flight = true;
        let ev_tx = self.ev_tx.clone();
        tokio::spawn(async move {
            let result = tokio::task::spawn_blocking(update::fetch_latest)
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            let _ = ev_tx.send(Ev::UpdateChecked(result, false));
        });
    }

    fn set_auto_check_update(&mut self, enabled: bool) {
        if self.update.auto_check == enabled {
            return;
        }
        self.update.auto_check = enabled;
        self.mark_dirty();
        if enabled && !self.demo_mode && self.update.last_checked_at.is_none() {
            self.start_background_update_check();
        }
    }

    fn handle_update_checked(&mut self, result: Result<update::ReleaseInfo, String>, manual: bool) {
        if !manual {
            self.update.auto_check_in_flight = false;
        }
        if matches!(self.update.status, "downloading" | "restarting") {
            return;
        }
        match result {
            Ok(info) => {
                let newer = update::is_newer(&info.version, update::current_version());
                self.update.last_checked_at =
                    Some(chrono::Local::now().format("%H:%M:%S").to_string());
                self.update.info = Some(info);
                self.update.error = None;
                self.update.status = if newer {
                    "available"
                } else if manual || self.update.status == "up_to_date" {
                    "up_to_date"
                } else {
                    "idle"
                };
            }
            Err(error) => {
                if manual {
                    self.update.info = None;
                    self.update.status = "error";
                    self.update.error = Some(error);
                } else if self.update.status != "available" {
                    self.update.status = "idle";
                }
            }
        }
        self.mark_dirty();
    }

    fn start_update_install(&mut self) {
        if self.update.status != "available" {
            if !matches!(
                self.update.status,
                "downloading" | "restarting" | "checking"
            ) {
                self.set_notice(
                    "info",
                    self.lang.t("当前已是最新版本", "Already up to date"),
                );
            }
            return;
        }
        let Some(info) = self.update.info.clone() else {
            return;
        };
        let Some(asset_url) = info.asset_url.clone() else {
            self.update.status = "error";
            self.update.error = Some(
                self.lang
                    .t(
                        "该版本没有可下载的安装包，请前往发布页下载",
                        "This release has no downloadable package; open the release page instead",
                    )
                    .to_owned(),
            );
            self.mark_dirty();
            return;
        };

        self.update.status = "downloading";
        self.update.downloaded = 0;
        self.update.total = info.asset_size;
        self.update.source = None;
        self.update.error = None;
        self.mark_dirty();
        self.push_state_now();

        let ev_tx = self.ev_tx.clone();
        tokio::spawn(async move {
            let progress_tx = ev_tx.clone();
            let source_tx = ev_tx.clone();
            let result = tokio::task::spawn_blocking(move || -> Result<PathBuf, String> {
                let destination = update::staged_binary_path()?;
                update::download_with_fallback(
                    &asset_url,
                    &destination,
                    info.asset_size,
                    &|downloaded, total| {
                        let _ = progress_tx.send(Ev::UpdateProgress(downloaded, total));
                    },
                    &|label, attempt, total| {
                        let _ = source_tx
                            .send(Ev::UpdateSource(format!("{label}（{attempt}/{total}）")));
                    },
                )?;
                if let Some(expected) = info.sha256.as_deref()
                    && let Err(error) = update::verify_sha256(&destination, expected)
                {
                    let _ = std::fs::remove_file(&destination);
                    return Err(error);
                }
                update::apply_update(&destination)
            })
            .await
            .map_err(|error| error.to_string())
            .and_then(|result| result);
            let _ = ev_tx.send(Ev::UpdateInstalled(result));
        });
    }

    fn handle_update_installed(&mut self, result: Result<PathBuf, String>) {
        match result {
            Ok(exe) => {
                self.update.status = "restarting";
                self.update.error = None;
                self.mark_dirty();
                self.push_state_now();
                update::restart_app(&exe);
                let proxy = self.proxy.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(600)).await;
                    let _ = proxy.send_event(UserEvent::Exit);
                });
            }
            Err(error) => {
                self.update.status = "error";
                self.update.error = Some(error.clone());
                self.set_notice(
                    "error",
                    format!("{}: {error}", self.lang.t("更新失败", "Update failed")),
                );
                self.mark_dirty();
            }
        }
    }

    // ------------------------------------------------------------------
    // History & notes & export
    // ------------------------------------------------------------------

    fn build_history_devices(&self) -> Vec<HistoryDevice> {
        self.online_devices
            .iter()
            .map(|layered| {
                data::history_device_from_layered(
                    layered,
                    self.evidence.get(layered.device.ip.as_str()),
                )
            })
            .collect()
    }

    fn finalize_history(&mut self) {
        if self.demo_mode || self.viewing_history.is_some() {
            return;
        }
        let devices = self.build_history_devices();
        if devices.is_empty() {
            return;
        }
        let network_id = self.selected_network_id.clone().unwrap_or_default();
        let network_name = self
            .scan_network_name
            .clone()
            .or_else(|| self.selected_network().map(|n| n.name.clone()))
            .unwrap_or_default();
        let subnet = self.scan_subnet.clone().unwrap_or_default();
        let duration_ms = self.scan_duration_ms.unwrap_or(0);

        if let Some(current_id) = self.current_history_id.clone()
            && let Some(index) = self.history.iter().position(|entry| entry.id == current_id)
        {
            let scanned_at = self.history[index].scanned_at;
            let previous = self
                .history
                .iter()
                .skip(index + 1)
                .find(|other| other.network_id == network_id && other.subnet == subnet)
                .cloned();
            self.comparison = previous
                .as_ref()
                .map(|prev| data::compute_comparison(prev, &devices));
            self.history[index] = ScanHistoryEntry {
                id: current_id,
                scanned_at,
                duration_ms,
                network_id,
                network_name,
                subnet,
                devices,
            };
            let _ = data::save_history(&self.history);
            return;
        }

        let previous = self
            .history
            .iter()
            .find(|other| other.network_id == network_id && other.subnet == subnet)
            .cloned();
        self.comparison = previous
            .as_ref()
            .map(|prev| data::compute_comparison(prev, &devices));
        let id = data::make_history_id();
        let entry = ScanHistoryEntry {
            id: id.clone(),
            scanned_at: data::now_unix(),
            duration_ms,
            network_id,
            network_name,
            subnet,
            devices,
        };
        self.history.insert(0, entry);
        self.history.truncate(data::HISTORY_LIMIT);
        self.current_history_id = Some(id);
        if let Err(error) = data::save_history(&self.history) {
            self.set_notice("error", error);
        }
    }

    fn view_history(&mut self, id: &str) {
        let Some(index) = self.history.iter().position(|entry| entry.id == id) else {
            return;
        };
        let entry = self.history[index].clone();
        if self.viewing_history.is_none() && self.live_snapshot.is_none() {
            self.live_snapshot = Some(LiveSnapshot {
                online_devices: self.online_devices.clone(),
                evidence: self.evidence.clone(),
                probe_info: self.probe_info.clone(),
                verified_creds: self.verified_creds.clone(),
                has_scanned: self.has_scanned,
                comparison: self.comparison.clone(),
                scan_finished_at: self.scan_finished_at,
                scan_duration_ms: self.scan_duration_ms,
                scan_probe_elapsed_ms: self.scan_probe_elapsed_ms,
                scan_total_targets: self.scan_total_targets,
                scan_network_name: self.scan_network_name.clone(),
                scan_subnet: self.scan_subnet.clone(),
                current_history_id: self.current_history_id.clone(),
            });
        }
        let previous = self.history[index + 1..]
            .iter()
            .find(|other| other.network_id == entry.network_id && other.subnet == entry.subnet)
            .cloned();
        self.comparison = previous
            .as_ref()
            .map(|prev| data::compute_comparison(prev, &entry.devices));

        let mut online: Vec<LayeredScanDevice> = entry
            .devices
            .iter()
            .map(data::layered_from_history_device)
            .collect();
        online.sort_by(|left, right| scanner::compare_devices_by_ip(&left.device, &right.device));
        self.evidence = data::evidence_from_history(&entry);
        self.online_devices = online;
        self.probe_info.clear();
        self.verified_creds.clear();
        self.has_scanned = true;
        self.scan_finished_at = Some(entry.scanned_at);
        self.scan_duration_ms = Some(entry.duration_ms);
        self.scan_probe_elapsed_ms = None;
        self.scan_total_targets = None;
        self.scan_network_name = Some(entry.network_name.clone());
        self.scan_subnet = Some(entry.subnet.clone());
        self.viewing_history = Some(entry);
        self.mark_dirty();
    }

    fn exit_history_view(&mut self) {
        if self.viewing_history.is_none() {
            return;
        }
        self.viewing_history = None;
        if let Some(snapshot) = self.live_snapshot.take() {
            self.online_devices = snapshot.online_devices;
            self.evidence = snapshot.evidence;
            self.probe_info = snapshot.probe_info;
            self.verified_creds = snapshot.verified_creds;
            self.has_scanned = snapshot.has_scanned;
            self.comparison = snapshot.comparison;
            self.scan_finished_at = snapshot.scan_finished_at;
            self.scan_duration_ms = snapshot.scan_duration_ms;
            self.scan_probe_elapsed_ms = snapshot.scan_probe_elapsed_ms;
            self.scan_total_targets = snapshot.scan_total_targets;
            self.scan_network_name = snapshot.scan_network_name;
            self.scan_subnet = snapshot.scan_subnet;
            self.current_history_id = snapshot.current_history_id;
        } else {
            self.online_devices.clear();
            self.probe_info.clear();
            self.verified_creds.clear();
            self.has_scanned = false;
        }
        self.mark_dirty();
    }

    fn delete_history(&mut self, id: &str) {
        let Some(index) = self.history.iter().position(|entry| entry.id == id) else {
            return;
        };
        self.history.remove(index);
        if self.current_history_id.as_deref() == Some(id) {
            self.current_history_id = None;
        }
        if self
            .viewing_history
            .as_ref()
            .is_some_and(|entry| entry.id == id)
        {
            self.exit_history_view();
        }
        match data::save_history(&self.history) {
            Ok(()) => self.set_notice(
                "success",
                self.lang.t("已删除该条扫描记录", "History entry deleted"),
            ),
            Err(error) => self.set_notice("error", error),
        }
        self.mark_dirty();
    }

    fn export_results(&mut self) {
        if self.online_devices.is_empty() {
            self.set_notice(
                "warning",
                self.lang.t(
                    "当前没有可导出的设备结果，请先完成一次扫描",
                    "No results to export yet. Run a scan first",
                ),
            );
            return;
        }
        let ssh_by_ip: HashMap<String, SshPortProbeStatus> = self
            .online_devices
            .iter()
            .map(|layered| (layered.device.ip.clone(), layered.ssh_port_status))
            .collect();
        let new_ips = self
            .comparison
            .as_ref()
            .map(|comparison| comparison.new_ips.clone());
        let devices: Vec<Device> = self
            .online_devices
            .iter()
            .map(|l| l.device.clone())
            .collect();
        let csv = data::build_csv(
            &devices,
            &ssh_by_ip,
            &self.evidence,
            &self.notes,
            self.lang,
            new_ips.as_ref(),
        );
        let path = data::export_directory().join(data::export_file_name());
        match std::fs::write(&path, csv) {
            Ok(()) => {
                let message = format!(
                    "{} {}",
                    self.lang.t("已导出到", "Exported to"),
                    path.display()
                );
                self.push_log("success", message.clone());
                self.set_notice("success", message);
            }
            Err(error) => {
                let message = format!("{}: {error}", self.lang.t("导出失败", "Export failed"));
                self.push_log("error", message.clone());
                self.set_notice("error", message);
            }
        }
        self.mark_dirty();
    }

    // ------------------------------------------------------------------
    // Launch / connect
    // ------------------------------------------------------------------

    fn launch_context(&self, device_ip: &str) -> Result<LaunchCtx, String> {
        let (username, password) = if let Some(verified) = self.verified_creds.get(device_ip) {
            (verified.username.clone(), verified.password.clone())
        } else {
            let username = split_tokens(&self.username_input)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    self.lang
                        .t("请先填写 SSH 用户名", "Enter an SSH username first")
                        .to_owned()
                })?;
            let password = split_tokens(&self.password_input).into_iter().next();
            (username, password)
        };
        let (vnc_username, vnc_password) = if self.vnc_enabled {
            let vnc_user = self.vnc_password.trim();
            let _ = vnc_user;
            (
                Some(username.clone()),
                if !self.vnc_password.trim().is_empty() {
                    Some(self.vnc_password.trim().to_owned())
                } else {
                    password.clone()
                },
            )
        } else {
            (None, None)
        };
        Ok(LaunchCtx {
            device_ip: device_ip.to_owned(),
            username,
            password,
            vnc_username,
            vnc_password,
        })
    }

    fn start_launch(&mut self, ip: String, tool: String) {
        if self.is_busy() {
            return;
        }
        let ctx = match self.launch_context(&ip) {
            Ok(ctx) => ctx,
            Err(message) => {
                self.set_notice("error", message);
                return;
            }
        };
        self.clear_notice();
        self.is_connecting = true;
        self.active_launcher = Some((ip.clone(), tool.clone()));
        let ev_tx = self.ev_tx.clone();
        let app_paths = self.app_paths.clone();
        let lang = self.lang;

        if tool == "docker" {
            if let Some(containers) = self.launch_caches.cached_docker(&ip) {
                self.handle_event(Ev::DockerLoaded(ip, Ok(containers)));
                return;
            }
            self.connection_status = Some(
                self.lang
                    .t("正在读取远程 Docker 容器列表", "Loading Docker containers")
                    .to_owned(),
            );
            self.mark_dirty();
            let caches = std::sync::Arc::clone(&self.launch_caches);
            tokio::spawn(async move {
                let result = connect::list_docker_containers(&ctx, &caches).await;
                let _ = ev_tx.send(Ev::DockerLoaded(ip, result));
            });
            return;
        }

        self.connection_status = Some(match tool.as_str() {
            "shell" => self
                .lang
                .t("正在启动终端连接", "Launching shell connection")
                .to_owned(),
            "rdp" => self
                .lang
                .t("正在启动远程桌面连接", "Launching Remote Desktop")
                .to_owned(),
            "rustdesk" => self
                .lang
                .t(
                    "正在探测 RustDesk Direct IP 端口",
                    "Probing RustDesk Direct IP port",
                )
                .to_owned(),
            _ => self
                .lang
                .t("正在准备启动外部工具", "Preparing external tool")
                .to_owned(),
        });
        self.mark_dirty();
        let caches = std::sync::Arc::clone(&self.launch_caches);
        let event_ip = ctx.device_ip.clone();
        tokio::spawn(async move {
            let result = connect::launch_tool(&tool, ctx, &app_paths, lang, &caches).await;
            let _ = ev_tx.send(Ev::ConnectResult(event_ip, result));
        });
    }

    fn attach_container(&mut self, container_id: String) {
        let Some(docker) = self.docker.as_ref() else {
            return;
        };
        let Some(container) = docker
            .containers
            .iter()
            .find(|c| c.id == container_id)
            .cloned()
        else {
            return;
        };
        let ip = docker.ip.clone();
        let ctx = match self.launch_context(&ip) {
            Ok(ctx) => ctx,
            Err(message) => {
                self.set_notice("error", message);
                return;
            }
        };
        self.is_connecting = true;
        self.connection_status = Some(
            self.lang
                .t("正在连接容器", "Attaching container")
                .to_owned(),
        );
        let ev_tx = self.ev_tx.clone();
        let app_paths = self.app_paths.clone();
        let lang = self.lang;
        self.mark_dirty();
        let caches = std::sync::Arc::clone(&self.launch_caches);
        let event_ip = ip.clone();
        tokio::spawn(async move {
            let result =
                connect::attach_docker_container(&container, ctx, &app_paths, lang, &caches).await;
            let _ = ev_tx.send(Ev::DockerAttached(event_ip, result));
        });
    }
}
