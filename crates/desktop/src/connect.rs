use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use platform::launcher;
use ssh_core::credential::store::{AppPaths, ToolKind};
use ssh_core::docker::{self, Container};
use ssh_core::ssh::auth::{self, LaunchAuthConsumer, LaunchAuthPreparation};

use crate::backend::Lang;

const RUSTDESK_DIRECT_IP_PORT: u16 = 21118;
const RUSTDESK_PROBE_TIMEOUT: Duration = Duration::from_millis(1000);
const AUTH_CACHE_TTL: Duration = Duration::from_secs(120);
const DOCKER_CACHE_TTL: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub struct LaunchCtx {
    pub device_ip: String,
    pub username: String,
    pub password: Option<String>,
    pub vnc_username: Option<String>,
    pub vnc_password: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct AuthCacheKey {
    ip: String,
    username: String,
    password: Option<String>,
    consumer: &'static str,
}

struct CachedAuth {
    at: Instant,
    preparation: LaunchAuthPreparation,
}

struct CachedContainers {
    at: Instant,
    containers: Vec<Container>,
}

/// Short-lived caches that make repeated quick-connect launches feel instant:
/// tool paths from the app finder, successful SSH launch-auth preparations and
/// the last remote Docker container list per host.
#[derive(Default)]
pub struct LaunchCaches {
    auth: Mutex<HashMap<AuthCacheKey, CachedAuth>>,
    tool_paths: Mutex<HashMap<&'static str, PathBuf>>,
    docker: Mutex<HashMap<String, CachedContainers>>,
}

impl LaunchCaches {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn cached_auth(&self, key: &AuthCacheKey) -> Option<LaunchAuthPreparation> {
        let entries = self.auth.lock().ok()?;
        let entry = entries.get(key)?;
        (entry.at.elapsed() < AUTH_CACHE_TTL).then(|| entry.preparation.clone())
    }

    fn remember_auth_at(&self, key: AuthCacheKey, preparation: LaunchAuthPreparation, at: Instant) {
        if let Ok(mut entries) = self.auth.lock() {
            entries.insert(key, CachedAuth { at, preparation });
        }
    }

    fn remember_auth(&self, key: AuthCacheKey, preparation: LaunchAuthPreparation) {
        self.remember_auth_at(key, preparation, Instant::now());
    }

    fn cached_tool_path(&self, tool: ToolKind) -> Option<PathBuf> {
        self.tool_paths.lock().ok()?.get(tool_key(tool)).cloned()
    }

    fn remember_tool_path(&self, tool: ToolKind, path: &Path) {
        if let Ok(mut paths) = self.tool_paths.lock() {
            paths.insert(tool_key(tool), path.to_path_buf());
        }
    }

    pub fn cached_docker(&self, ip: &str) -> Option<Vec<Container>> {
        let entries = self.docker.lock().ok()?;
        let entry = entries.get(ip)?;
        (entry.at.elapsed() < DOCKER_CACHE_TTL).then(|| entry.containers.clone())
    }

    fn remember_docker(&self, ip: &str, containers: &[Container]) {
        if let Ok(mut entries) = self.docker.lock() {
            entries.insert(
                ip.to_owned(),
                CachedContainers {
                    at: Instant::now(),
                    containers: containers.to_vec(),
                },
            );
        }
    }
}

fn tool_key(tool: ToolKind) -> &'static str {
    match tool {
        ToolKind::Vscode => "vscode",
        ToolKind::Mobaxterm => "mobaxterm",
        ToolKind::VncViewer => "vncviewer",
        ToolKind::RustDesk => "rustdesk",
    }
}

fn consumer_key(consumer: LaunchAuthConsumer) -> &'static str {
    match consumer {
        LaunchAuthConsumer::VscodeLike => "vscode-like",
        LaunchAuthConsumer::Mobaxterm => "mobaxterm",
        LaunchAuthConsumer::Shell => "shell",
    }
}

fn find_tool_path(app_paths: &AppPaths, tool: ToolKind) -> Option<PathBuf> {
    app_paths
        .path_buf_for(tool)
        .filter(|path| platform::app_finder::is_launchable_tool_path(path))
        .or_else(|| platform::app_finder::find_tool(tool))
}

async fn resolve_tool_path(
    app_paths: &AppPaths,
    tool: ToolKind,
    caches: &Arc<LaunchCaches>,
) -> Result<PathBuf, String> {
    if let Some(path) = caches.cached_tool_path(tool) {
        return Ok(path);
    }
    let app_paths = app_paths.clone();
    let caches = Arc::clone(caches);
    let result = tokio::task::spawn_blocking(move || {
        find_tool_path(&app_paths, tool)
            .ok_or_else(|| platform::app_finder::unresolved_tool_path_notice(tool))
    })
    .await
    .map_err(|error| error.to_string())?;
    let path = result?;
    caches.remember_tool_path(tool, &path);
    Ok(path)
}

async fn prepare_auth(
    ctx: &LaunchCtx,
    consumer: LaunchAuthConsumer,
    caches: &Arc<LaunchCaches>,
) -> Result<LaunchAuthPreparation, String> {
    let key = AuthCacheKey {
        ip: ctx.device_ip.clone(),
        username: ctx.username.clone(),
        password: ctx.password.clone(),
        consumer: consumer_key(consumer),
    };
    if let Some(preparation) = caches.cached_auth(&key) {
        return Ok(preparation);
    }

    let preparation = auth::prepare_launch_auth_for_consumer(
        &ctx.device_ip,
        &ctx.username,
        ctx.password.as_deref(),
        consumer,
        auth::LAUNCH_AUTH_TIMEOUT,
    )
    .await;
    match preparation {
        LaunchAuthPreparation::HardFailure { reason } => Err(reason),
        other => {
            caches.remember_auth(key, other.clone());
            Ok(other)
        }
    }
}

/// Resolves local launcher paths in the background once so the first click on a
/// launcher does not pay for the app finder scan.
pub fn prewarm_tool_paths(app_paths: &AppPaths, caches: &Arc<LaunchCaches>) {
    let app_paths = app_paths.clone();
    let caches = Arc::clone(caches);
    tokio::task::spawn_blocking(move || {
        for tool in [
            ToolKind::Vscode,
            ToolKind::Mobaxterm,
            ToolKind::VncViewer,
            ToolKind::RustDesk,
        ] {
            if caches.cached_tool_path(tool).is_some() {
                continue;
            }
            if let Some(path) = find_tool_path(&app_paths, tool) {
                caches.remember_tool_path(tool, &path);
            }
        }
    });
}

/// Resolves the launcher executable and prepares SSH auth concurrently so the
/// slow first-time tool lookup (app finder) overlaps with the SSH probe.
async fn resolve_path_and_auth(
    tool: ToolKind,
    ctx: &LaunchCtx,
    consumer: LaunchAuthConsumer,
    app_paths: &AppPaths,
    caches: &Arc<LaunchCaches>,
) -> Result<(PathBuf, LaunchAuthPreparation), String> {
    let (path, preparation) = tokio::join!(
        resolve_tool_path(app_paths, tool, caches),
        prepare_auth(ctx, consumer, caches)
    );
    Ok((path?, preparation?))
}

pub async fn launch_tool(
    tool_key: &str,
    ctx: LaunchCtx,
    app_paths: &AppPaths,
    lang: Lang,
    caches: &Arc<LaunchCaches>,
) -> Result<String, String> {
    match tool_key {
        "shell" => {
            let preparation = prepare_auth(&ctx, LaunchAuthConsumer::Shell, caches).await?;
            launcher::launch_shell_ssh(&ctx.device_ip, &ctx.username, &preparation).map_err(
                |error| {
                    format!(
                        "{}: {error}",
                        lang.t("终端连接启动失败", "Failed to launch shell")
                    )
                },
            )?;
            Ok(lang
                .t("已打开终端连接", "Shell connection launched")
                .to_owned())
        }
        "vscode" => {
            let (path, preparation) = resolve_path_and_auth(
                ToolKind::Vscode,
                &ctx,
                LaunchAuthConsumer::VscodeLike,
                app_paths,
                caches,
            )
            .await?;
            launcher::launch_vscode_ssh(&path, &ctx.device_ip, &ctx.username, &preparation)
                .map_err(|error| {
                    format!(
                        "{}: {error}",
                        lang.t("启动 VS Code 失败", "Failed to launch VS Code")
                    )
                })?;
            Ok(lang.t("已启动 VS Code", "VS Code launched").to_owned())
        }
        "mobaxterm" => {
            let (path, preparation) = resolve_path_and_auth(
                ToolKind::Mobaxterm,
                &ctx,
                LaunchAuthConsumer::Mobaxterm,
                app_paths,
                caches,
            )
            .await?;
            launcher::launch_mobaxterm_ssh(
                &path,
                &ctx.device_ip,
                &ctx.username,
                ctx.password.as_deref(),
                &preparation,
            )
            .map_err(|error| {
                format!(
                    "{}: {error}",
                    lang.t("启动 MobaXterm 失败", "Failed to launch MobaXterm")
                )
            })?;
            Ok(lang.t("已启动 MobaXterm", "MobaXterm launched").to_owned())
        }
        "vnc" => {
            let path = resolve_tool_path(app_paths, ToolKind::VncViewer, caches).await?;
            let outcome = launcher::launch_vncviewer(
                &path,
                &ctx.device_ip,
                ctx.vnc_username.as_deref(),
                ctx.vnc_password.as_deref(),
            )
            .map_err(|error| {
                format!(
                    "{}: {error}",
                    lang.t("启动 VNC Viewer 失败", "Failed to launch VNC Viewer")
                )
            })?;
            if let Some(warning) = outcome.warning {
                Ok(format!(
                    "{} · {warning}",
                    lang.t("已启动 VNC Viewer", "VNC Viewer launched")
                ))
            } else {
                Ok(lang
                    .t("已启动 VNC Viewer", "VNC Viewer launched")
                    .to_owned())
            }
        }
        "rdp" => {
            // mstsc takes the address plus an optional .rdp file with the
            // username and DPAPI-protected password, so no SSH auth is needed.
            let outcome = crate::rdp::launch_rdp(
                &ctx.device_ip,
                Some(ctx.username.as_str()),
                ctx.password.as_deref(),
            )
            .map_err(|error| {
                format!(
                    "{}: {error}",
                    lang.t("启动远程桌面失败", "Failed to launch Remote Desktop")
                )
            })?;
            if outcome.password_embedded {
                Ok(lang
                    .t("已启动远程桌面连接", "Remote Desktop connection launched")
                    .to_owned())
            } else {
                Ok(lang
                    .t(
                        "已启动远程桌面，请在窗口中输入密码",
                        "Remote Desktop launched; enter the password in the window",
                    )
                    .to_owned())
            }
        }
        "rustdesk" => {
            let (path, probe) = tokio::join!(
                resolve_tool_path(app_paths, ToolKind::RustDesk, caches),
                probe_rustdesk_direct_ip(&ctx.device_ip)
            );
            probe?;
            let path = path?;
            launcher::launch_rustdesk(&path, &ctx.device_ip, ctx.vnc_password.as_deref()).map_err(
                |error| {
                    format!(
                        "{}: {error}",
                        lang.t("启动 RustDesk 失败", "Failed to launch RustDesk")
                    )
                },
            )?;
            if ctx.vnc_password.is_some() {
                Ok(lang
                    .t(
                        "已启动 RustDesk，已尝试带入连接密码",
                        "RustDesk launched with password",
                    )
                    .to_owned())
            } else {
                Ok(lang
                    .t(
                        "已启动 RustDesk，请在客户端中手动输入密码",
                        "RustDesk launched; enter the password manually",
                    )
                    .to_owned())
            }
        }
        other => Err(format!("unknown tool: {other}")),
    }
}

async fn probe_rustdesk_direct_ip(device_ip: &str) -> Result<(), String> {
    let endpoint = format!("{device_ip}:{RUSTDESK_DIRECT_IP_PORT}");
    let connect = tokio::time::timeout(
        RUSTDESK_PROBE_TIMEOUT,
        tokio::net::TcpStream::connect(endpoint.as_str()),
    )
    .await;
    match connect {
        Ok(Ok(stream)) => {
            drop(stream);
            Ok(())
        }
        Ok(Err(error)) => Err(format!(
            "RustDesk Direct IP 端口 {RUSTDESK_DIRECT_IP_PORT} 不可达（{error}）。请确认目标已运行 RustDesk 并启用 Direct IP。"
        )),
        Err(_) => Err(format!(
            "RustDesk Direct IP 端口 {RUSTDESK_DIRECT_IP_PORT} 探测超时。请确认目标已运行 RustDesk 并启用 Direct IP。"
        )),
    }
}

pub async fn list_docker_containers(
    ctx: &LaunchCtx,
    caches: &Arc<LaunchCaches>,
) -> Result<Vec<Container>, String> {
    if let Some(containers) = caches.cached_docker(&ctx.device_ip) {
        return Ok(containers);
    }
    let containers =
        docker::list_containers(&ctx.device_ip, &ctx.username, ctx.password.as_deref())
            .await
            .map_err(|error| error.to_string())?;
    caches.remember_docker(&ctx.device_ip, &containers);
    Ok(containers)
}

pub async fn attach_docker_container(
    container: &Container,
    ctx: LaunchCtx,
    app_paths: &AppPaths,
    lang: Lang,
    caches: &Arc<LaunchCaches>,
) -> Result<String, String> {
    let (path, preparation) = resolve_path_and_auth(
        ToolKind::Vscode,
        &ctx,
        LaunchAuthConsumer::VscodeLike,
        app_paths,
        caches,
    )
    .await?;

    if !container.is_running {
        docker::restart_container(
            &ctx.device_ip,
            &ctx.username,
            ctx.password.as_deref(),
            &container.id,
        )
        .await
        .map_err(|error| {
            format!(
                "{}: {error}",
                lang.t("启动 Docker 容器失败", "Failed to start container")
            )
        })?;
    }

    let host_target = preparation.host_target(&ctx.device_ip, &ctx.username);
    let uri = docker::prepare_devcontainer_uri(
        &host_target,
        &ctx.device_ip,
        &ctx.username,
        ctx.password.as_deref(),
        &container.id,
        &container.name,
    )
    .await
    .map_err(|error| {
        format!(
            "{}: {error}",
            lang.t("准备 Docker attach 失败", "Failed to prepare docker attach")
        )
    })?;

    launcher::launch_vscode_devcontainer(&path, &ctx.device_ip, &ctx.username, &uri, &preparation)
        .map_err(|error| {
            format!(
                "{}: {error}",
                lang.t(
                    "启动 VS Code Docker attach 失败",
                    "Failed to launch VS Code docker attach"
                )
            )
        })?;

    Ok(format!(
        "{} ({})",
        lang.t(
            "已启动 VS Code Docker attach",
            "VS Code docker attach launched"
        ),
        container.name
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> AuthCacheKey {
        AuthCacheKey {
            ip: "192.168.1.2".into(),
            username: "root".into(),
            password: Some("pw".into()),
            consumer: "shell",
        }
    }

    #[test]
    fn auth_cache_hits_within_ttl_and_expires_afterwards() {
        let caches = LaunchCaches::default();
        let preparation = LaunchAuthPreparation::PasswordFallback {
            reason: String::from("no key"),
        };
        caches.remember_auth_at(key(), preparation.clone(), Instant::now());
        assert_eq!(caches.cached_auth(&key()), Some(preparation));

        let expired = LaunchCaches::default();
        expired.remember_auth_at(
            key(),
            LaunchAuthPreparation::PasswordFallback {
                reason: String::from("no key"),
            },
            Instant::now() - AUTH_CACHE_TTL - Duration::from_secs(1),
        );
        assert!(expired.cached_auth(&key()).is_none());
    }

    #[test]
    fn auth_cache_is_scoped_by_consumer_and_credentials() {
        let caches = LaunchCaches::default();
        caches.remember_auth_at(
            key(),
            LaunchAuthPreparation::PasswordFallback {
                reason: String::from("no key"),
            },
            Instant::now(),
        );
        let mut other_consumer = key();
        other_consumer.consumer = "mobaxterm";
        let mut other_password = key();
        other_password.password = Some("different".into());
        assert!(caches.cached_auth(&other_consumer).is_none());
        assert!(caches.cached_auth(&other_password).is_none());
    }

    #[test]
    fn docker_cache_expires_and_is_per_host() {
        let caches = LaunchCaches::default();
        let container = Container {
            id: "abc".into(),
            name: "web".into(),
            image: "nginx".into(),
            status: "Up".into(),
            is_running: true,
        };
        caches.remember_docker("192.168.1.2", std::slice::from_ref(&container));
        assert_eq!(
            caches.cached_docker("192.168.1.2").map(|c| c.len()),
            Some(1)
        );
        assert!(caches.cached_docker("192.168.1.3").is_none());
    }
}
