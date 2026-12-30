#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod backend;
mod connect;
mod data;
mod rdp;
mod update;

use std::borrow::Cow;
use std::path::PathBuf;
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{ResizeDirection, WindowBuilder};
use tokio::sync::mpsc::unbounded_channel;
use wry::{WebContext, WebViewBuilder};

pub enum UserEvent {
    State(String),
    Progress(usize, usize),
    Capture(String),
    WindowAction(WindowAction),
    Exit,
}

/// Commands from the in-page titlebar (the window is undecorated, so the HTML
/// header drives dragging, edge resizing and the minimize/maximize/close buttons).
pub enum WindowAction {
    Drag,
    Resize(ResizeDirection),
    Minimize,
    ToggleMaximize,
    Close,
}

fn window_action_from_cmd(value: &serde_json::Value) -> Option<WindowAction> {
    let cmd = value.get("cmd").and_then(serde_json::Value::as_str)?;
    match cmd {
        "window_drag" => Some(WindowAction::Drag),
        "window_minimize" => Some(WindowAction::Minimize),
        "window_toggle_max" => Some(WindowAction::ToggleMaximize),
        "window_close" => Some(WindowAction::Close),
        "window_resize" => {
            let direction = match value.get("edge").and_then(serde_json::Value::as_str)? {
                "n" => ResizeDirection::North,
                "s" => ResizeDirection::South,
                "e" => ResizeDirection::East,
                "w" => ResizeDirection::West,
                "ne" => ResizeDirection::NorthEast,
                "nw" => ResizeDirection::NorthWest,
                "se" => ResizeDirection::SouthEast,
                "sw" => ResizeDirection::SouthWest,
                _ => return None,
            };
            Some(WindowAction::Resize(direction))
        }
        _ => None,
    }
}

const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../platform/assets/lanscanner_256.png");
const INDEX_HTML: &str = include_str!("../web/index.html");
const APP_CSS: &str = include_str!("../web/app.css");
const APP_JS: &str = include_str!("../web/app.js");

fn build_html() -> String {
    INDEX_HTML
        .replace("/*__STYLE__*/", APP_CSS)
        .replace("/*__SCRIPT__*/", APP_JS)
}

fn load_window_icon() -> Option<tao::window::Icon> {
    let image = image::load_from_memory(WINDOW_ICON_PNG).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    tao::window::Icon::from_rgba(rgba.into_raw(), width, height).ok()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut demo: Option<String> = None;
    let mut shot: Option<String> = None;
    let mut shot_delay_ms: u64 = 2200;
    let mut relaunch_delay_ms: u64 = 0;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--demo" => {
                if index + 1 < args.len() {
                    demo = Some(args[index + 1].clone());
                    index += 1;
                }
            }
            "--shot" => {
                if index + 1 < args.len() {
                    shot = Some(args[index + 1].clone());
                    index += 1;
                }
            }
            "--shot-delay" if index + 1 < args.len() => {
                shot_delay_ms = args[index + 1].parse().unwrap_or(2200);
                index += 1;
            }
            "--relaunch-delay" if index + 1 < args.len() => {
                relaunch_delay_ms = args[index + 1].parse::<u64>().unwrap_or(0).min(10_000);
                index += 1;
            }
            _ => {}
        }
        index += 1;
    }

    if relaunch_delay_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(relaunch_delay_ms));
    }

    std::thread::spawn(update::cleanup_old_binary);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let mut window_builder = WindowBuilder::new()
        .with_title("LANScanner")
        .with_window_icon(load_window_icon())
        .with_decorations(false)
        .with_transparent(true)
        .with_inner_size(LogicalSize::new(1204.0, 864.0))
        .with_min_inner_size(LogicalSize::new(1084.0, 744.0));
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        // Transparent rounded window draws its own anti-aliased shadow in CSS;
        // disable rectangular DWM undecorated shadow so no square halo appears on Win10.
        window_builder = window_builder.with_undecorated_shadow(false);
    }
    if let Some(monitor) = event_loop.primary_monitor() {
        let scale = monitor.scale_factor();
        let screen = monitor.size();
        let width = 1204.0 * scale;
        let height = 864.0 * scale;
        let x = ((f64::from(screen.width) - width) / 2.0).max(0.0) as i32;
        let y = ((f64::from(screen.height) - height) / 2.0).max(0.0) as i32;
        window_builder = window_builder.with_position(PhysicalPosition::new(x, y));
    }
    let window = window_builder.build(&event_loop).expect("create window");

    let proxy = event_loop.create_proxy();
    let (cmd_tx, cmd_rx) = unbounded_channel::<serde_json::Value>();
    let api_tx = cmd_tx.clone();
    let window_proxy = proxy.clone();
    let html = build_html();

    let webview_data_dir = resolve_webview_data_dir();
    let _ = std::fs::create_dir_all(&webview_data_dir);
    let mut web_context = WebContext::new(Some(webview_data_dir));

    let mut webview_builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_custom_protocol("ls".into(), move |_id, request| {
            let path = request.uri().path().to_owned();
            match path.as_str() {
                "/api" => {
                    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(request.body()) {
                        // Window controls are handled directly on the UI thread.
                        if let Some(action) = window_action_from_cmd(&value) {
                            let _ = window_proxy.send_event(UserEvent::WindowAction(action));
                        } else {
                            let _ = api_tx.send(value);
                        }
                    }
                    wry::http::Response::builder()
                        .header("Content-Type", "application/json")
                        .header("Access-Control-Allow-Origin", "*")
                        .body(Cow::Borrowed(&b"{\"ok\":true}"[..]))
                        .unwrap()
                }
                "/" | "/index.html" => wry::http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .header("Cache-Control", "no-store")
                    .body(Cow::Owned(html.clone().into_bytes()))
                    .unwrap(),
                _ => wry::http::Response::builder()
                    .status(404)
                    .body(Cow::Borrowed(&b"not found"[..]))
                    .unwrap(),
            }
        })
        .with_url("ls://localhost/");

    // The WebView2 renderer sandbox fails to start on some Windows setups (all
    // navigations abort with CONNECTION_ABORTED), so launch Chromium without it.
    // The app only renders bundled local HTML, never remote content.
    #[cfg(target_os = "windows")]
    {
        use wry::WebViewBuilderExtWindows;
        webview_builder = webview_builder.with_additional_browser_args(
            "--no-sandbox --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
        );
    }

    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window
            .default_vbox()
            .expect("tao Linux window should provide default GTK vbox");
        webview_builder.build_gtk(vbox).expect("create webview")
    };
    #[cfg(not(target_os = "linux"))]
    let webview = webview_builder.build(&window).expect("create webview");
    backend::spawn_backend(cmd_rx, proxy.clone(), demo);

    if let Some(path) = shot.clone() {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(shot_delay_ms));
            let _ = proxy.send_event(UserEvent::Capture(path));
        });
    }

    let mut webview = Some(webview);
    let mut was_maximized = false;
    event_loop.run(move |event, _elwt, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::State(json)) => {
                if let Some(view) = webview.as_ref() {
                    let script = format!("window.__applyState && window.__applyState({json});");
                    let _ = view.evaluate_script(&script);
                }
            }
            Event::UserEvent(UserEvent::Progress(scanned, total)) => {
                if let Some(view) = webview.as_ref() {
                    let script = format!(
                        "window.__applyProgress && window.__applyProgress({scanned},{total});"
                    );
                    let _ = view.evaluate_script(&script);
                }
            }
            Event::UserEvent(UserEvent::WindowAction(action)) => match action {
                WindowAction::Drag => {
                    let _ = window.drag_window();
                }
                WindowAction::Resize(direction) => {
                    if !window.is_maximized() {
                        let _ = window.drag_resize_window(direction);
                    }
                }
                WindowAction::Minimize => window.set_minimized(true),
                WindowAction::ToggleMaximize => {
                    let next = !window.is_maximized();
                    window.set_maximized(next);
                    was_maximized = next;
                    if let Some(view) = webview.as_ref() {
                        let _ = view.evaluate_script(&format!(
                            "window.__setMaximized && window.__setMaximized({next});"
                        ));
                    }
                }
                WindowAction::Close => {
                    webview = None;
                    *control_flow = ControlFlow::Exit;
                }
            },
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                let now_max = window.is_maximized();
                if now_max != was_maximized {
                    was_maximized = now_max;
                    if let Some(view) = webview.as_ref() {
                        let _ = view.evaluate_script(&format!(
                            "window.__setMaximized && window.__setMaximized({now_max});"
                        ));
                    }
                }
            }
            Event::UserEvent(UserEvent::Exit) => {
                webview = None;
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::Capture(path)) => {
                if let Some(view) = webview.as_ref()
                    && let Err(error) = capture_webview(view, &path)
                {
                    eprintln!("[shot] failed: {error}");
                    webview = None;
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                webview = None;
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

/// Resolves the WebView2 user-data directory under the user's Windows Documents
/// folder (`Documents\LANScanner\WebView2`) so launching the portable `.exe`
/// never pollutes its current directory with a `LANScanner.exe.WebView2` folder.
fn resolve_webview_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(docs) = windows_documents_dir() {
            return docs.join("LANScanner").join("WebView2");
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile)
                .join("Documents")
                .join("LANScanner")
                .join("WebView2");
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("lanscanner").join("webview");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("lanscanner")
                .join("webview");
        }
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "linux")))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Documents")
                .join("LANScanner")
                .join("WebView2");
        }
    }
    std::env::temp_dir().join("LANScanner").join("WebView2")
}

#[cfg(target_os = "windows")]
fn windows_documents_dir() -> Option<PathBuf> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let subkey = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
        .or_else(|_| {
            hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders")
        })
        .ok()?;
    let raw: String = subkey.get_value("Personal").ok()?;
    let mut expanded = raw.trim().to_owned();
    if expanded.is_empty() {
        return None;
    }
    for key in ["USERPROFILE", "HOMEDRIVE", "HOMEPATH", "OneDrive"] {
        let token = format!("%{key}%");
        if expanded.contains(&token)
            && let Some(val) = std::env::var_os(key)
        {
            expanded = expanded.replace(&token, &val.to_string_lossy());
        }
    }
    let path = PathBuf::from(expanded);
    path.is_absolute().then_some(path)
}

#[cfg(target_os = "windows")]
fn capture_webview(webview: &wry::WebView, path: &str) -> Result<(), String> {
    use webview2_com::CapturePreviewCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
    use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    let stream = unsafe {
        CreateStreamOnHGlobal(
            windows::Win32::Foundation::HGLOBAL(std::ptr::null_mut()),
            true,
        )
    }
    .map_err(|error| error.to_string())?;
    let stream_for_cb = stream.clone();
    let path = path.to_owned();
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
        if let Err(error) = result {
            eprintln!("[shot] capture failed: {error:?}");
            std::process::exit(1);
        }
        match read_stream(&stream_for_cb) {
            Ok(bytes) => {
                if let Err(error) = std::fs::write(&path, bytes) {
                    eprintln!("[shot] write failed: {error}");
                    std::process::exit(1);
                }
                eprintln!("[shot] saved {path}");
                std::process::exit(0);
            }
            Err(error) => {
                eprintln!("[shot] read failed: {error}");
                std::process::exit(1);
            }
        }
    }));
    unsafe {
        core.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn read_stream(stream: &windows::Win32::System::Com::IStream) -> Result<Vec<u8>, String> {
    use windows::Win32::System::Com::{STATFLAG, STREAM_SEEK_SET};
    let mut stat = windows::Win32::System::Com::STATSTG::default();
    unsafe {
        stream
            .Stat(&mut stat, STATFLAG(0))
            .map_err(|error| error.to_string())?;
    }
    let size = stat.cbSize as usize;
    if size == 0 {
        return Err(String::from("empty capture"));
    }
    unsafe {
        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|error| error.to_string())?;
    }
    let mut buffer = vec![0u8; size];
    let mut read: u32 = 0;
    unsafe {
        stream
            .Read(buffer.as_mut_ptr() as *mut _, size as u32, Some(&mut read))
            .ok()
            .map_err(|error| error.to_string())?;
    }
    buffer.truncate(read as usize);
    Ok(buffer)
}

#[cfg(not(target_os = "windows"))]
fn capture_webview(_webview: &wry::WebView, _path: &str) -> Result<(), String> {
    Err(String::from(
        "screenshot capture is only implemented on Windows",
    ))
}
