//! GitHub Releases based update checker and self-updater.
//!
//! Checking queries `releases/latest` through verified fast GitHub acceleration
//! mirrors in parallel (with a rate-limit-free `releases.atom` fallback and
//! direct GitHub fallback). Installing downloads the release executable via the
//! fastest working mirror, validates PE header / size / SHA-256, swaps it into
//! place and restarts the app.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

const REPO_OWNER_NAME: &str = "Warm-H/LANScanner";
const RELEASE_API_URL: &str = "https://api.github.com/repos/Warm-H/LANScanner/releases/latest";
const RELEASE_ATOM_URL: &str = "https://github.com/Warm-H/LANScanner/releases.atom";
const RELEASE_PAGE_FALLBACK: &str = "https://github.com/Warm-H/LANScanner/releases/latest";
#[cfg(target_os = "windows")]
const RELEASE_ASSET_NAME: &str = "LANScanner.exe";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const RELEASE_ASSET_NAME: &str = "LANScanner-linux-arm64";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const RELEASE_ASSET_NAME: &str = "LANScanner-linux-x86_64";
#[cfg(not(any(
    target_os = "windows",
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const RELEASE_ASSET_NAME: &str = "LANScanner";
const USER_AGENT: &str = concat!("LANScanner/", env!("CARGO_PKG_VERSION"));
const CHECK_TIMEOUT: Duration = Duration::from_secs(7);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// Verified fast mirrors that support proxying `api.github.com` JSON requests.
const API_MIRRORS: &[(&str, &str)] = &[
    ("hk.gh-proxy.org", "https://hk.gh-proxy.org/"),
    ("gh-proxy.org", "https://gh-proxy.org/"),
    ("v6.gh-proxy.org", "https://v6.gh-proxy.org/"),
    ("gh-proxy.com", "https://gh-proxy.com/"),
    ("hk.gh-proxy.com", "https://hk.gh-proxy.com/"),
];

/// Mirrors that support `releases.atom` (immune to `api.github.com` 60/hr IP
/// rate limits on shared proxy exit nodes).
const ATOM_MIRRORS: &[(&str, &str)] = &[
    ("gh-proxy.org", "https://gh-proxy.org/"),
    ("hk.gh-proxy.org", "https://hk.gh-proxy.org/"),
];

/// Verified fast mirrors for binary asset downloads, ordered by latency.
const DOWNLOAD_MIRRORS: &[(&str, &str)] = &[
    ("hk.gh-proxy.org", "https://hk.gh-proxy.org/"),
    ("v6.gh-proxy.org", "https://v6.gh-proxy.org/"),
    ("gh-proxy.org", "https://gh-proxy.org/"),
    ("gh.ddlc.top", "https://gh.ddlc.top/"),
    ("hk.gh-proxy.com", "https://hk.gh-proxy.com/"),
    ("gh-proxy.com", "https://gh-proxy.com/"),
    ("git.yylx.win", "https://git.yylx.win/"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckKind {
    ApiJson,
    AtomFeed,
}

/// Candidate URLs for checking the latest release: API mirrors first, then
/// rate-limit-free Atom feed mirrors, and finally GitHub direct as fallback.
#[cfg(test)]
fn release_api_candidates() -> Vec<(String, String)> {
    let mut candidates: Vec<(String, String)> = API_MIRRORS
        .iter()
        .map(|(label, prefix)| (format!("{label} 加速"), format!("{prefix}{RELEASE_API_URL}")))
        .collect();
    candidates.push((String::from("GitHub 直连"), RELEASE_API_URL.to_owned()));
    candidates
}

fn release_check_candidates() -> Vec<(String, String, CheckKind)> {
    let mut candidates: Vec<(String, String, CheckKind)> = API_MIRRORS
        .iter()
        .map(|(label, prefix)| {
            (
                format!("{label} 加速"),
                format!("{prefix}{RELEASE_API_URL}"),
                CheckKind::ApiJson,
            )
        })
        .collect();
    for (label, prefix) in ATOM_MIRRORS {
        candidates.push((
            format!("{label} 加速 (Atom)"),
            format!("{prefix}{RELEASE_ATOM_URL}"),
            CheckKind::AtomFeed,
        ));
    }
    candidates.push((
        String::from("GitHub 直连"),
        RELEASE_API_URL.to_owned(),
        CheckKind::ApiJson,
    ));
    candidates
}

/// Candidate URLs for downloading a release asset, mirrors first.
pub fn download_candidates(original_url: &str) -> Vec<(String, String)> {
    let mut candidates: Vec<(String, String)> = DOWNLOAD_MIRRORS
        .iter()
        .map(|(label, prefix)| (format!("{label} 加速"), format!("{prefix}{original_url}")))
        .collect();
    candidates.push((String::from("GitHub 直连"), original_url.to_owned()));
    candidates
}

/// Version of the running executable (from `CARGO_PKG_VERSION`).
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Parsed information about a GitHub release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Raw git tag, e.g. `v0.7.0`.
    pub tag: String,
    /// Version without the leading `v`, e.g. `0.7.0`.
    pub version: String,
    pub name: String,
    pub notes: String,
    pub page_url: String,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    pub sha256: Option<String>,
    /// Label of the mirror/source that answered the check request.
    pub source: Option<String>,
}

/// Parses the JSON returned by GitHub's "latest release" endpoint.
pub fn parse_release(body: &str) -> Result<ReleaseInfo, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|error| format!("解析更新信息失败: {error}"))?;
    let tag = value
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| String::from("GitHub 返回的版本信息缺少 tag_name"))?
        .to_owned();
    let version = tag.trim_start_matches(['v', 'V']).to_owned();
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&tag)
        .to_owned();
    let notes = value
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let page_url = value
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or(RELEASE_PAGE_FALLBACK)
        .to_owned();

    let asset = value
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|assets| {
            assets
                .iter()
                .find(|asset| asset.get("name").and_then(Value::as_str) == Some(RELEASE_ASSET_NAME))
        });
    let asset_url = asset
        .and_then(|asset| asset.get("browser_download_url"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let asset_size = asset
        .and_then(|asset| asset.get("size"))
        .and_then(Value::as_u64);
    let sha256 = asset
        .and_then(|asset| asset.get("digest"))
        .and_then(Value::as_str)
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .map(str::to_owned);

    Ok(ReleaseInfo {
        tag,
        version,
        name,
        notes,
        page_url,
        asset_url,
        asset_size,
        sha256,
        source: None,
    })
}

/// Parses the first `<entry>` from GitHub's `releases.atom` feed.
/// Used as a rate-limit-free fallback when shared mirror IPs hit GitHub API 403.
pub fn parse_release_atom(body: &str) -> Result<ReleaseInfo, String> {
    let entry_start = body
        .find("<entry>")
        .ok_or_else(|| String::from("Atom feed 缺少 <entry> 节点"))?;
    let entry_slice = &body[entry_start..];
    let entry_end = entry_slice
        .find("</entry>")
        .ok_or_else(|| String::from("Atom feed 缺少 </entry> 节点"))?;
    let entry = &entry_slice[..entry_end];

    let tag_marker = "/releases/tag/";
    let tag_pos = entry
        .find(tag_marker)
        .ok_or_else(|| String::from("Atom feed 缺少 release tag 链接"))?;
    let after_marker = &entry[tag_pos + tag_marker.len()..];
    let tag_end = after_marker
        .find(['"', '\'', '<', ' ', '?'])
        .unwrap_or(after_marker.len());
    let tag = after_marker[..tag_end].trim().to_owned();
    if tag.is_empty() {
        return Err(String::from("Atom feed 中的 tag 为空"));
    }

    let version = tag.trim_start_matches(['v', 'V']).to_owned();
    let title = extract_xml_tag(entry, "title")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tag.clone());
    let page_url = format!("https://github.com/{REPO_OWNER_NAME}/releases/tag/{tag}");
    let asset_url = format!(
        "https://github.com/{REPO_OWNER_NAME}/releases/download/{tag}/{RELEASE_ASSET_NAME}"
    );

    Ok(ReleaseInfo {
        tag,
        version,
        name: title,
        notes: String::new(),
        page_url,
        asset_url: Some(asset_url),
        asset_size: None,
        sha256: None,
        source: None,
    })
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let rest = &xml[start..];
    let end = rest.find(&close)?;
    Some(rest[..end].trim().to_owned())
}

fn version_parts(version: &str) -> Option<Vec<u64>> {
    let core = version.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next().unwrap_or(core);
    let parts: Vec<u64> = core
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    (!parts.is_empty()).then_some(parts)
}

/// Returns true when `candidate` is a strictly newer semantic version than
/// `current`. Non-numeric versions never count as newer.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some(mut candidate_parts), Some(mut current_parts)) =
        (version_parts(candidate), version_parts(current))
    else {
        return false;
    };
    let length = candidate_parts.len().max(current_parts.len());
    candidate_parts.resize(length, 0);
    current_parts.resize(length, 0);
    candidate_parts > current_parts
}

fn fetch_release_from(url: &str, kind: CheckKind, label: &str) -> Result<ReleaseInfo, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout(CHECK_TIMEOUT)
        .build();
    let mut request = agent.get(url).set("User-Agent", USER_AGENT);
    if kind == CheckKind::ApiJson {
        request = request.set("Accept", "application/vnd.github+json");
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(code, _) => {
            format!("HTTP {code}（可能触发访问频率限制）")
        }
        other => format!("{other}"),
    })?;
    let body = response
        .into_string()
        .map_err(|error| format!("读取响应失败: {error}"))?;
    let mut info = match kind {
        CheckKind::ApiJson => parse_release(&body)?,
        CheckKind::AtomFeed => parse_release_atom(&body)?,
    };
    info.source = Some(label.to_owned());
    Ok(info)
}

/// Queries the latest release through all built-in acceleration mirrors (API +
/// Atom feed) and GitHub direct in parallel, preferring the fastest valid API
/// answer and falling back to Atom if API mirrors are rate-limited.
pub fn fetch_latest() -> Result<ReleaseInfo, String> {
    let candidates = release_check_candidates();
    let total = candidates.len();
    let (sender, receiver) = std::sync::mpsc::channel();

    for (label, url, kind) in candidates {
        let sender = sender.clone();
        std::thread::spawn(move || {
            let result = fetch_release_from(&url, kind, &label)
                .map(|info| (kind, info))
                .map_err(|error| format!("{label}: {error}"));
            let _ = sender.send(result);
        });
    }
    drop(sender);

    let mut errors = Vec::new();
    let mut atom_fallback: Option<ReleaseInfo> = None;

    for _ in 0..total {
        match receiver.recv() {
            Ok(Ok((CheckKind::ApiJson, info))) => return Ok(info),
            Ok(Ok((CheckKind::AtomFeed, info))) => {
                if atom_fallback.is_none() {
                    atom_fallback = Some(info);
                }
            }
            Ok(Err(error)) => errors.push(error),
            Err(_) => break,
        }
    }

    if let Some(info) = atom_fallback {
        return Ok(info);
    }

    if errors.is_empty() {
        Err(String::from("无法连接 GitHub（直连与加速源均失败）"))
    } else {
        Err(format!(
            "无法连接 GitHub（直连与加速源均失败）: {}",
            errors.join("；")
        ))
    }
}

/// Downloads `url` into `destination`, reporting progress through `progress`.
fn download_to_file(
    url: &str,
    destination: &Path,
    expected_size: Option<u64>,
    progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(15))
        .timeout(DOWNLOAD_TIMEOUT)
        .build();
    let response = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| format!("下载更新包失败: {error}"))?;
    if let Some(content_type) = response.header("Content-Type")
        && content_type.to_ascii_lowercase().contains("text/html")
    {
        return Err(String::from("加速源返回了 HTML 错误页面而非安装包"));
    }
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        .or(expected_size);
    let mut reader = response.into_reader();
    let mut file =
        File::create(destination).map_err(|error| format!("创建更新文件失败: {error}"))?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;
    let mut header_bytes = [0u8; 4];
    let mut header_filled = 0usize;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("下载更新包失败: {error}"))?;
        if read == 0 {
            break;
        }
        if header_filled < 4 {
            let take = (4 - header_filled).min(read);
            header_bytes[header_filled..header_filled + take].copy_from_slice(&buffer[..take]);
            header_filled += take;
            #[cfg(windows)]
            if header_filled >= 2 && &header_bytes[..2] != b"MZ" {
                return Err(String::from("下载的文件不是有效的 Windows 可执行程序"));
            }
            #[cfg(target_os = "linux")]
            if header_filled == 4 && &header_bytes != b"\x7fELF" {
                return Err(String::from("下载的文件不是有效的 Linux 可执行程序"));
            }
        }
        file.write_all(&buffer[..read])
            .map_err(|error| format!("写入更新文件失败: {error}"))?;
        downloaded += read as u64;
        if downloaded - last_reported >= 128 * 1024 || Some(downloaded) == total {
            last_reported = downloaded;
            progress(downloaded, total);
        }
    }
    if downloaded < 1024 {
        return Err(format!("下载的文件过小（{downloaded} 字节），可能无效"));
    }
    file.flush()
        .map_err(|error| format!("写入更新文件失败: {error}"))?;
    progress(downloaded, total);
    Ok(())
}

/// Downloads `original_url` trying every built-in mirror first and GitHub
/// direct last. `on_attempt` is called before each attempt with the mirror
/// label and 1-based attempt counter; `progress` reports bytes downloaded.
/// Returns the label of the source that succeeded.
pub fn download_with_fallback(
    original_url: &str,
    destination: &Path,
    expected_size: Option<u64>,
    progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
    on_attempt: &(dyn Fn(&str, usize, usize) + Send + Sync),
) -> Result<String, String> {
    let candidates = download_candidates(original_url);
    let total = candidates.len();
    let mut errors = Vec::new();

    for (index, (label, url)) in candidates.iter().enumerate() {
        on_attempt(label, index + 1, total);
        let _ = fs::remove_file(destination);
        match download_to_file(url, destination, expected_size, progress) {
            Ok(()) => {
                if let Some(expected) = expected_size {
                    let actual = fs::metadata(destination)
                        .map(|meta| meta.len())
                        .unwrap_or(0);
                    if actual != expected {
                        errors.push(format!("{label}: 文件大小不符（{actual}/{expected} 字节）"));
                        continue;
                    }
                }
                return Ok(label.clone());
            }
            Err(error) => errors.push(format!("{label}: {error}")),
        }
    }

    let _ = fs::remove_file(destination);
    Err(format!("所有下载源均失败 — {}", errors.join("；")))
}

/// Compares the SHA-256 of `path` with `expected` (hex, case-insensitive).
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    let mut file = File::open(path).map_err(|error| format!("读取更新包失败: {error}"))?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("读取更新包失败: {error}"))?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    let digest = context.finish();
    let actual: String = digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(String::from("更新包校验失败（SHA-256 不匹配），已放弃安装"))
    }
}

/// Strips the Windows extended-length verbatim prefix (`\\?\` / `\\?\UNC\`)
/// returned by `Path::canonicalize`, which `cmd` / `ShellExecute` and some
/// Windows APIs reject as an invalid network path.
fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(raw) = path.to_str() {
            if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
                return PathBuf::from(format!(r"\\{rest}"));
            }
            if let Some(rest) = raw.strip_prefix(r"\\?\") {
                return PathBuf::from(rest);
            }
        }
    }
    path
}

fn current_exe_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| format!("无法定位当前程序路径: {error}"))?;
    Ok(strip_verbatim_prefix(exe.canonicalize().unwrap_or(exe)))
}

fn sibling_path(exe: &Path, suffix: &str) -> PathBuf {
    let name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("LANScanner.exe");
    exe.with_file_name(format!("{name}{suffix}"))
}

/// Path where the downloaded executable is staged before replacing the
/// current binary. It sits next to the executable so the final rename stays on
/// the same volume.
pub fn staged_binary_path() -> Result<PathBuf, String> {
    Ok(sibling_path(&current_exe_path()?, ".new"))
}

/// Swaps the staged executable into place and returns the executable path.
///
/// Windows allows renaming a running executable, so the current binary is
/// moved to `<exe>.old`, the staged file is renamed into its place and the
/// `.old` copy is cleaned up the next time the app starts.
pub fn apply_update(staged_binary: &Path) -> Result<PathBuf, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(staged_binary, perms)
            .map_err(|error| format!("设置可执行权限失败: {error}"))?;
    }
    let exe = current_exe_path()?;
    let old = sibling_path(&exe, ".old");
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old)
        .map_err(|error| format!("替换程序失败（当前目录可能没有写入权限）: {error}"))?;
    if let Err(error) = fs::rename(staged_binary, &exe) {
        let _ = fs::rename(&old, &exe);
        return Err(format!("替换程序失败: {error}"));
    }
    Ok(exe)
}

/// Schedules the freshly installed executable to start shortly after this
/// process exits. Waiting avoids two instances competing for the WebView2 user
/// data folder while the old window is still alive.
///
/// Spawns the new binary directly with `--relaunch-delay` instead of going
/// through `cmd /C start`, avoiding `\\?\` verbatim-path failures and shell
/// metacharacter issues (spaces, parentheses like `LANScanner (1).exe`, `&`,
/// `%`, non-ASCII directory names).
pub fn restart_app(exe: &Path) {
    let clean_exe = strip_verbatim_prefix(exe.to_path_buf());
    let mut command = std::process::Command::new(&clean_exe);
    command.arg("--relaunch-delay").arg("1500");
    #[cfg(not(windows))]
    platform::process::hide_console_window(&mut command);
    let _ = command.spawn();
}

/// Removes the `<exe>.old` backup left behind by a previous self-update.
pub fn cleanup_old_binary() {
    let Ok(exe) = current_exe_path() else {
        return;
    };
    let old = sibling_path(&exe, ".old");
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..12 {
            if fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RELEASE: &str = r##"{
        "tag_name": "v0.7.0",
        "name": "LANScanner v0.7.0",
        "body": "Changes\n- Something new",
        "html_url": "https://github.com/Warm-H/LANScanner/releases/tag/v0.7.0",
        "assets": [
            {"name": "notes.txt", "size": 12, "browser_download_url": "https://example.com/notes.txt"},
            {"name": "LANScanner.exe", "size": 5346304, "digest": "sha256:ABCDEF", "browser_download_url": "https://example.com/LANScanner.exe"},
            {"name": "LANScanner-linux-arm64", "size": 5346304, "digest": "sha256:ABCDEF", "browser_download_url": "https://example.com/LANScanner-linux-arm64"},
            {"name": "LANScanner-linux-x86_64", "size": 5346304, "digest": "sha256:ABCDEF", "browser_download_url": "https://example.com/LANScanner-linux-x86_64"}
        ]
    }"##;

    const SAMPLE_ATOM: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
    <feed xmlns="http://www.w3.org/2005/Atom">
      <entry>
        <title>LANScanner v0.7.0</title>
        <link rel="alternate" type="text/html" href="https://github.com/Warm-H/LANScanner/releases/tag/v0.7.0"/>
      </entry>
    </feed>"##;

    #[test]
    fn parses_release_and_picks_exe_asset() {
        let info = parse_release(SAMPLE_RELEASE).expect("release should parse");
        assert_eq!(info.tag, "v0.7.0");
        assert_eq!(info.version, "0.7.0");
        assert_eq!(info.name, "LANScanner v0.7.0");
        assert!(info.notes.contains("Something new"));
        assert_eq!(
            info.page_url,
            "https://github.com/Warm-H/LANScanner/releases/tag/v0.7.0"
        );
        let expected_url = format!("https://example.com/{RELEASE_ASSET_NAME}");
        assert_eq!(info.asset_url.as_deref(), Some(expected_url.as_str()));
        assert_eq!(info.asset_size, Some(5_346_304));
        assert_eq!(info.sha256.as_deref(), Some("ABCDEF"));
    }

    #[test]
    fn parses_release_atom_fallback() {
        let info = parse_release_atom(SAMPLE_ATOM).expect("atom should parse");
        assert_eq!(info.tag, "v0.7.0");
        assert_eq!(info.version, "0.7.0");
        assert_eq!(info.name, "LANScanner v0.7.0");
        let expected_url =
            format!("https://github.com/Warm-H/LANScanner/releases/download/v0.7.0/{RELEASE_ASSET_NAME}");
        assert_eq!(info.asset_url.as_deref(), Some(expected_url.as_str()));
    }

    #[test]
    fn parses_release_without_assets() {
        let info = parse_release(r#"{"tag_name": "0.7.0", "body": null}"#).expect("parse");
        assert_eq!(info.version, "0.7.0");
        assert_eq!(info.name, "0.7.0");
        assert_eq!(info.asset_url, None);
        assert_eq!(info.sha256, None);
        assert!(info.page_url.starts_with("https://github.com/"));
    }

    #[test]
    fn rejects_release_without_tag() {
        assert!(parse_release(r#"{"name": "no tag"}"#).is_err());
        assert!(parse_release("not json").is_err());
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.7.0", "0.6.1"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.6.1", "0.6.1"));
        assert!(!is_newer("0.6.0", "0.6.1"));
        assert!(!is_newer("latest", "0.6.1"));
    }

    #[test]
    fn download_candidates_try_mirrors_before_direct() {
        let url = "https://github.com/Warm-H/LANScanner/releases/download/v0.7.0/LANScanner.exe";
        let candidates = download_candidates(url);
        assert_eq!(candidates.len(), DOWNLOAD_MIRRORS.len() + 1);
        assert!(candidates[0].1.ends_with(url));
        assert!(candidates[0].0.contains("加速"));
        let (last_label, last_url) = candidates.last().unwrap();
        assert_eq!(last_label, "GitHub 直连");
        assert_eq!(last_url, url);
    }

    #[test]
    fn api_candidates_end_with_github_direct() {
        let candidates = release_api_candidates();
        let (label, url) = candidates.last().unwrap();
        assert_eq!(label, "GitHub 直连");
        assert_eq!(url, RELEASE_API_URL);
        assert!(candidates.len() > 1);
    }

    /// Manual network test: `cargo test -p lanscanner-desktop github_latest -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn github_latest_release_is_reachable() {
        let info = fetch_latest().expect("should reach GitHub or a built-in mirror");
        println!(
            "Fetched release {} via {:?}",
            info.tag, info.source
        );
        assert!(!info.version.is_empty());
        assert!(info.page_url.starts_with("https://github.com/"));
    }

    #[test]
    fn verifies_sha256() {
        let path =
            std::env::temp_dir().join(format!("lanscanner-update-test-{}.bin", std::process::id()));
        fs::write(&path, b"hello update").expect("write");
        let expected = {
            let mut context = ring::digest::Context::new(&ring::digest::SHA256);
            context.update(b"hello update");
            context
                .finish()
                .as_ref()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        assert!(verify_sha256(&path, &expected).is_ok());
        assert!(verify_sha256(&path, &expected.to_uppercase()).is_ok());
        assert!(verify_sha256(&path, "deadbeef").is_err());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn staged_path_sits_next_to_current_exe() {
        let staged = staged_binary_path().expect("staged path");
        assert_eq!(staged.extension().and_then(|ext| ext.to_str()), Some("new"));
        let exe = current_exe_path().expect("exe path");
        assert_eq!(sibling_path(&exe, ".new"), staged);
        #[cfg(windows)]
        assert!(!exe.to_string_lossy().starts_with(r"\\?\"));
    }

    #[cfg(windows)]
    #[test]
    fn strips_windows_verbatim_prefixes() {
        assert_eq!(
            strip_verbatim_prefix(PathBuf::from(
                r"\\?\C:\Users\Yabo\Desktop\LANScanner (1).exe"
            )),
            PathBuf::from(r"C:\Users\Yabo\Desktop\LANScanner (1).exe")
        );
        assert_eq!(
            strip_verbatim_prefix(PathBuf::from(r"\\?\UNC\server\share\LANScanner.exe")),
            PathBuf::from(r"\\server\share\LANScanner.exe")
        );
        assert_eq!(
            strip_verbatim_prefix(PathBuf::from(r"C:\Apps\LANScanner.exe")),
            PathBuf::from(r"C:\Apps\LANScanner.exe")
        );
    }
}
