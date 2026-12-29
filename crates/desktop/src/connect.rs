use std::path::PathBuf;
use std::time::Duration;

use platform::launcher;
use ssh_core::credential::store::{AppPaths, ToolKind};
use ssh_core::docker::{self, Container};
use ssh_core::ssh::auth::{self, LaunchAuthConsumer, LaunchAuthPreparation};

use crate::backend::Lang;

const RUSTDESK_DIRECT_IP_PORT: u16 = 21118;

#[derive(Clone, Debug)]
pub struct LaunchCtx {
    pub device_ip: String,
    pub username: String,
    pub password: Option<String>,
    pub vnc_username: Option<String>,
    pub vnc_password: Option<String>,
}

fn resolve_tool_path(app_paths: &AppPaths, tool: ToolKind) -> Option<PathBuf> {
    app_paths
        .path_buf_for(tool)
        .filter(|path| platform::app_finder::is_launchable_tool_path(path))
        .or_else(|| platform::app_finder::find_tool(tool))
}

fn require_tool(app_paths: &AppPaths, tool: ToolKind) -> Result<PathBuf, String> {
    resolve_tool_path(app_paths, tool)
        .ok_or_else(|| platform::app_finder::unresolved_tool_path_notice(tool))
}

async fn prepare_auth(
    ctx: &LaunchCtx,
    consumer: LaunchAuthConsumer,
) -> Result<LaunchAuthPreparation, String> {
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
        other => Ok(other),
    }
}

pub async fn launch_tool(
    tool_key: &str,
    ctx: LaunchCtx,
    app_paths: &AppPaths,
    lang: Lang,
) -> Result<String, String> {
    match tool_key {
        "shell" => {
            let preparation = prepare_auth(&ctx, LaunchAuthConsumer::Shell).await?;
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
            let path = require_tool(app_paths, ToolKind::Vscode)?;
            let preparation = prepare_auth(&ctx, LaunchAuthConsumer::VscodeLike).await?;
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
            let path = require_tool(app_paths, ToolKind::Mobaxterm)?;
            let preparation = prepare_auth(&ctx, LaunchAuthConsumer::Mobaxterm).await?;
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
            let path = require_tool(app_paths, ToolKind::VncViewer)?;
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
        "rustdesk" => {
            let path = require_tool(app_paths, ToolKind::RustDesk)?;
            probe_rustdesk_direct_ip(&ctx.device_ip).await?;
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
        Duration::from_secs(3),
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

pub async fn list_docker_containers(ctx: &LaunchCtx) -> Result<Vec<Container>, String> {
    docker::list_containers(&ctx.device_ip, &ctx.username, ctx.password.as_deref())
        .await
        .map_err(|error| error.to_string())
}

pub async fn attach_docker_container(
    container: &Container,
    ctx: LaunchCtx,
    app_paths: &AppPaths,
    lang: Lang,
) -> Result<String, String> {
    let path = require_tool(app_paths, ToolKind::Vscode)?;
    let preparation = prepare_auth(&ctx, LaunchAuthConsumer::VscodeLike).await?;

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
