use std::env;
#[cfg(windows)]
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use winreg::{RegKey, enums::HKEY_CURRENT_USER, enums::HKEY_LOCAL_MACHINE};

/// Fast native tool lookup (zero PowerShell child processes).
///
/// Search order:
/// 1. `PATH`
/// 2. Windows Registry `App Paths`
/// 3. Known common install paths
/// 4. Windows Registry `Uninstall` keys (`DisplayIcon` / `InstallLocation`)
/// 5. Multi-drive shallow scan (`C:`..`G:` root & `Program Files*` / portable dirs)
/// 6. Start Menu & Desktop `.lnk` shortcuts (parsed natively in pure Rust)
pub(super) fn find_tool_with(
    path_candidates: &[&str],
    registry_candidates: &[&str],
    shortcut_candidates: &[&str],
    common_paths: &[&str],
) -> Option<PathBuf> {
    search_path(path_candidates)
        .or_else(|| search_registry_app_paths(registry_candidates))
        .or_else(|| search_common_paths(common_paths))
        .or_else(|| search_registry_uninstall(shortcut_candidates, path_candidates))
        .or_else(|| search_windows_drives(shortcut_candidates, path_candidates))
        .or_else(|| search_windows_shortcuts_native(shortcut_candidates, path_candidates))
}

pub(super) fn is_launchable_tool_path(path: &Path) -> bool {
    path.is_file() || is_macos_app_bundle(path)
}

fn search_path(candidates: &[&str]) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let path_exts = windows_path_exts();

    for directory in env::split_paths(&path) {
        for candidate in candidates {
            let joined = directory.join(candidate);
            if is_launchable_tool_path(&joined) {
                return Some(joined);
            }

            if Path::new(candidate).extension().is_none() {
                for extension in &path_exts {
                    let joined = directory.join(format!("{candidate}{extension}"));
                    if is_launchable_tool_path(&joined) {
                        return Some(joined);
                    }
                }
            }
        }
    }

    None
}

#[cfg(windows)]
fn search_registry_app_paths(candidates: &[&str]) -> Option<PathBuf> {
    for root in [
        RegKey::predef(HKEY_CURRENT_USER),
        RegKey::predef(HKEY_LOCAL_MACHINE),
    ] {
        for candidate in candidates {
            let key_path =
                format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{candidate}");
            let Ok(key) = root.open_subkey(&key_path) else {
                continue;
            };
            let Ok(value) = key.get_value::<String, _>("") else {
                continue;
            };

            let path = PathBuf::from(value.trim().trim_matches('"'));
            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

#[cfg(not(windows))]
fn search_registry_app_paths(_candidates: &[&str]) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn search_registry_uninstall(name_hints: &[&str], exe_candidates: &[&str]) -> Option<PathBuf> {
    if name_hints.is_empty() {
        return None;
    }
    let lowered_hints: Vec<String> = name_hints
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let exe_names: Vec<&str> = exe_candidates
        .iter()
        .copied()
        .filter(|name| name.to_ascii_lowercase().ends_with(".exe"))
        .collect();

    let roots = [
        (
            RegKey::predef(HKEY_CURRENT_USER),
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    for (root, subkey_path) in roots {
        let Ok(uninstall_key) = root.open_subkey(subkey_path) else {
            continue;
        };
        for subkey_name in uninstall_key.enum_keys().flatten() {
            let Ok(entry) = uninstall_key.open_subkey(&subkey_name) else {
                continue;
            };
            let Ok(display_name) = entry.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let display_lower = display_name.to_ascii_lowercase();
            if !lowered_hints
                .iter()
                .any(|hint| display_lower.contains(hint.as_str()))
            {
                continue;
            }

            if let Ok(display_icon) = entry.get_value::<String, _>("DisplayIcon") {
                let cleaned = clean_registry_exe_path(&display_icon);
                let path = PathBuf::from(&cleaned);
                if is_valid_tool_exe(&path) {
                    return Some(path);
                }
            }

            if let Ok(install_dir) = entry.get_value::<String, _>("InstallLocation") {
                let dir = PathBuf::from(install_dir.trim().trim_matches('"'));
                if dir.is_dir() {
                    for exe in &exe_names {
                        let candidate = dir.join(exe);
                        if is_valid_tool_exe(&candidate) {
                            return Some(candidate);
                        }
                    }
                    if let Some(found) = find_exe_in_dir(&dir, &lowered_hints, &exe_names, 1) {
                        return Some(found);
                    }
                }
            }
        }
    }

    None
}

#[cfg(windows)]
fn clean_registry_exe_path(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    if let Some((before_comma, _)) = trimmed.rsplit_once(',') {
        before_comma.trim().trim_matches('"').to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(not(windows))]
fn search_registry_uninstall(_name_hints: &[&str], _exe_candidates: &[&str]) -> Option<PathBuf> {
    None
}

/// Scans standard software directories across drives `C:`..`G:` (including
/// portable folders like `D:\Program Files\MobaXterm_Portable_v25.4\MobaXterm\MobaXterm.exe`
/// or standalone root executables like `D:\VNC.exe`). Completes in a few ms.
#[cfg(windows)]
fn search_windows_drives(name_hints: &[&str], exe_candidates: &[&str]) -> Option<PathBuf> {
    let lowered_hints: Vec<String> = name_hints
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .filter(|h| h.len() >= 3)
        .collect();
    let exe_names: Vec<&str> = exe_candidates
        .iter()
        .copied()
        .filter(|name| name.to_ascii_lowercase().ends_with(".exe"))
        .collect();

    if lowered_hints.is_empty() && exe_names.is_empty() {
        return None;
    }

    let subdirs = [
        "Program Files",
        "Program Files (x86)",
        "Programs",
        "Tools",
        "Software",
        "Portable",
    ];

    for drive in ['C', 'D', 'E', 'F', 'G'] {
        let root = PathBuf::from(format!(r"{drive}:\"));
        if !root.is_dir() {
            continue;
        }

        // 1. Direct executables in drive root (e.g., D:\VNC.exe).
        for exe in &exe_names {
            let direct = root.join(exe);
            if is_valid_tool_exe(&direct) {
                return Some(direct);
            }
        }

        // 2. Scan matching folders inside Program Files / Tools / etc. (up to depth 2).
        for sub in subdirs {
            let base = root.join(sub);
            if !base.is_dir() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(&base) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let dir_name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if dir_matches_hints(&dir_name, &lowered_hints)
                        && let Some(found) =
                            find_exe_in_dir(&path, &lowered_hints, &exe_names, 2)
                    {
                        return Some(found);
                    }
                }
            }
        }

        // 3. Top-level matching folders directly on drive root (e.g., D:\MobaXterm\, D:\VNC\).
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let dir_name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if dir_matches_hints(&dir_name, &lowered_hints)
                    && let Some(found) = find_exe_in_dir(&path, &lowered_hints, &exe_names, 2)
                {
                    return Some(found);
                }
            }
        }
    }

    None
}

#[cfg(not(windows))]
fn search_windows_drives(_name_hints: &[&str], _exe_candidates: &[&str]) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn dir_matches_hints(dir_lower: &str, hints: &[String]) -> bool {
    hints.iter().any(|hint| {
        let token = hint.trim_end_matches(".exe").trim_end_matches(".cmd");
        token.len() >= 3 && dir_lower.contains(token)
    })
}

#[cfg(windows)]
fn find_exe_in_dir(
    dir: &Path,
    hints: &[String],
    exe_names: &[&str],
    depth: usize,
) -> Option<PathBuf> {
    // First pass: exact filename match in this directory.
    for exe in exe_names {
        let candidate = dir.join(exe);
        if is_valid_tool_exe(&candidate) {
            return Some(candidate);
        }
    }

    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    let mut fuzzy_match: Option<PathBuf> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                subdirs.push(path);
            }
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if file_name.ends_with(".lnk") {
            if let Some(target) = parse_lnk_target(&path)
                && is_valid_tool_exe(&target)
                && exe_matches_hints(&target, hints, exe_names)
            {
                return Some(target);
            }
            continue;
        }
        if !is_valid_tool_exe(&path) {
            continue;
        }
        if exe_names
            .iter()
            .any(|candidate| file_name.eq_ignore_ascii_case(candidate))
        {
            return Some(path);
        }
        if fuzzy_match.is_none() && exe_matches_hints(&path, hints, exe_names) {
            fuzzy_match = Some(path);
        }
    }

    if fuzzy_match.is_some() {
        return fuzzy_match;
    }

    if depth > 0 {
        for sub in subdirs {
            if let Some(found) = find_exe_in_dir(&sub, hints, exe_names, depth - 1) {
                return Some(found);
            }
        }
    }

    None
}

#[cfg(windows)]
fn is_valid_tool_exe(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".exe") && !lower.ends_with(".cmd") {
        return false;
    }
    !lower.starts_with("unins")
        && !lower.contains("uninstall")
        && !lower.starts_with("runtimebroker")
        && !lower.starts_with("setup")
        && !lower.contains("installer")
        && !lower.contains("updater")
        && !lower.contains("crashpad")
}

#[cfg(windows)]
fn exe_matches_hints(path: &Path, hints: &[String], exe_names: &[&str]) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if exe_names.iter().any(|c| lower.eq_ignore_ascii_case(c)) {
        return true;
    }
    let stem = lower.trim_end_matches(".exe").trim_end_matches(".cmd");
    hints.iter().any(|hint| {
        let token = hint.trim_end_matches(".exe").trim_end_matches(".cmd");
        token.len() >= 3 && stem.contains(token)
    })
}

/// Pure-Rust Start Menu & Desktop `.lnk` scanner (zero PowerShell).
#[cfg(windows)]
fn search_windows_shortcuts_native(name_hints: &[&str], exe_candidates: &[&str]) -> Option<PathBuf> {
    if name_hints.is_empty() {
        return None;
    }
    let lowered_hints: Vec<String> = name_hints
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let exe_names: Vec<&str> = exe_candidates
        .iter()
        .copied()
        .filter(|name| name.to_ascii_lowercase().ends_with(".exe"))
        .collect();

    let mut roots = Vec::new();
    if let Some(appdata) = env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(programdata) = env::var_os("ProgramData") {
        roots.push(PathBuf::from(programdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(profile) = env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(profile).join("Desktop"));
    }

    for root in roots {
        if let Some(found) = scan_lnk_dir(&root, &lowered_hints, &exe_names, 3) {
            return Some(found);
        }
    }
    None
}

#[cfg(not(windows))]
fn search_windows_shortcuts_native(
    _name_hints: &[&str],
    _exe_candidates: &[&str],
) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn scan_lnk_dir(
    dir: &Path,
    hints: &[String],
    exe_names: &[&str],
    depth: usize,
) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0
                && let Some(found) = scan_lnk_dir(&path, hints, exe_names, depth - 1)
            {
                return Some(found);
            }
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".lnk") {
            continue;
        }
        let stem = name.trim_end_matches(".lnk");
        if !hints.iter().any(|h| {
            let token = h.trim_end_matches(".exe").trim_end_matches(".cmd");
            token.len() >= 3 && stem.contains(token)
        }) {
            continue;
        }
        if let Some(target) = parse_lnk_target(&path)
            && is_valid_tool_exe(&target)
        {
            return Some(target);
        }
    }
    None
}

/// Extracts the target file path from a Windows `.lnk` Shell Link binary file
/// without spawning PowerShell or COM.
#[cfg(windows)]
fn parse_lnk_target(lnk_path: &Path) -> Option<PathBuf> {
    let data = fs::read(lnk_path).ok()?;
    // ShellLinkHeader is 76 bytes and starts with 0x0000004C.
    if data.len() < 76 || &data[0..4] != &[0x4C, 0x00, 0x00, 0x00] {
        return None;
    }
    let flags = u32::from_le_bytes([data[20], data[21], data[22], data[23]]);
    let has_id_list = (flags & 0x01) != 0;
    let has_link_info = (flags & 0x02) != 0;

    let mut pos = 76usize;
    if has_id_list {
        if pos + 2 > data.len() {
            return None;
        }
        let id_list_size = usize::from(u16::from_le_bytes([data[pos], data[pos + 1]]));
        pos = pos.saturating_add(2).saturating_add(id_list_size);
    }

    if has_link_info && pos + 28 <= data.len() {
        let link_info_size =
            u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let header_size = u32::from_le_bytes([
            data[pos + 4],
            data[pos + 5],
            data[pos + 6],
            data[pos + 7],
        ]) as usize;
        let info_flags = u32::from_le_bytes([
            data[pos + 8],
            data[pos + 9],
            data[pos + 10],
            data[pos + 11],
        ]);
        let local_base_offset = u32::from_le_bytes([
            data[pos + 16],
            data[pos + 17],
            data[pos + 18],
            data[pos + 19],
        ]) as usize;
        let end = (pos + link_info_size).min(data.len());

        // Prefer Unicode LocalBasePathOffsetUnicode when header_size >= 0x24.
        if (info_flags & 0x01) != 0 && header_size >= 0x24 && pos + 32 <= end {
            let unicode_offset = u32::from_le_bytes([
                data[pos + 28],
                data[pos + 29],
                data[pos + 30],
                data[pos + 31],
            ]) as usize;
            if unicode_offset > 0 && pos + unicode_offset < end {
                if let Some(path) = read_utf16_nul(&data[pos + unicode_offset..end]) {
                    let p = PathBuf::from(path);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }

        // ANSI LocalBasePath fallback.
        if (info_flags & 0x01) != 0 && local_base_offset > 0 && pos + local_base_offset < end {
            let slice = &data[pos + local_base_offset..end];
            if let Some(nul) = slice.iter().position(|&b| b == 0) {
                let text = String::from_utf8_lossy(&slice[..nul]).into_owned();
                let p = PathBuf::from(text);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    // Fallback scan for an embedded UTF-16LE Windows drive path ending in `.exe`.
    scan_embedded_utf16_exe(&data)
}

#[cfg(windows)]
fn read_utf16_nul(bytes: &[u8]) -> Option<String> {
    let mut units = Vec::new();
    for chunk in bytes.chunks_exact(2) {
        let u = u16::from_le_bytes([chunk[0], chunk[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
}

#[cfg(windows)]
fn scan_embedded_utf16_exe(data: &[u8]) -> Option<PathBuf> {
    // Look for pattern `<DriveLetter>:\` in UTF-16LE: [letter, 0, ':', 0, '\', 0]
    let mut i = 0;
    while i + 6 < data.len() {
        let b0 = data[i];
        if b0.is_ascii_alphabetic()
            && data[i + 1] == 0
            && data[i + 2] == b':'
            && data[i + 3] == 0
            && data[i + 4] == b'\\'
            && data[i + 5] == 0
            && let Some(candidate) = read_utf16_nul(&data[i..])
            && candidate.to_ascii_lowercase().ends_with(".exe")
        {
            let p = PathBuf::from(&candidate);
            if p.is_file() {
                return Some(p);
            }
        }
        i += 1;
    }
    None
}

fn search_common_paths(candidates: &[&str]) -> Option<PathBuf> {
    candidates
        .iter()
        .map(|candidate| expand_common_path(candidate))
        .find(|path| is_launchable_tool_path(path))
}

fn expand_common_path(value: &str) -> PathBuf {
    #[cfg(not(windows))]
    if let Some(stripped) = value.strip_prefix("~/") {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home).join(stripped);
        }
    }

    PathBuf::from(expand_windows_env(value))
}

fn expand_windows_env(value: &str) -> String {
    let mut expanded = value.to_owned();
    for key in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"] {
        let token = format!("%{key}%");
        if let Some(env_value) = env::var_os(key) {
            expanded = expanded.replace(&token, &env_value.to_string_lossy());
        }
    }

    expanded
}

fn windows_path_exts() -> Vec<String> {
    env::var_os("PATHEXT")
        .map(|value| {
            value
                .to_string_lossy()
                .split(';')
                .filter(|segment| !segment.trim().is_empty())
                .map(|segment| segment.to_ascii_lowercase())
                .collect::<Vec<_>>()
        })
        .filter(|extensions| !extensions.is_empty())
        .unwrap_or_else(|| {
            vec![
                String::from(".exe"),
                String::from(".cmd"),
                String::from(".bat"),
            ]
        })
}

#[cfg(target_os = "macos")]
fn is_macos_app_bundle(path: &Path) -> bool {
    path.is_dir()
        && path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("app"))
}

#[cfg(not(target_os = "macos"))]
fn is_macos_app_bundle(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::is_launchable_tool_path;

    #[test]
    fn launchable_tool_path_accepts_regular_files() {
        let path = unique_temp_path("tool.bin");
        fs::write(&path, "binary").unwrap();

        assert!(is_launchable_tool_path(&path));

        cleanup_path(&path);
    }

    #[test]
    fn launchable_tool_path_rejects_plain_directories() {
        let path = unique_temp_path("plain-directory");
        fs::create_dir_all(&path).unwrap();

        assert!(!is_launchable_tool_path(&path));

        cleanup_path(&path);
    }

    fn unique_temp_path(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("lanscanner-platform-{nonce}-{name}"))
    }

    fn cleanup_path(path: &PathBuf) {
        if path.is_dir() {
            let _ = fs::remove_dir_all(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}
