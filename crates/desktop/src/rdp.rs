//! Windows Remote Desktop (mstsc) launcher.
//!
//! `mstsc.exe` cannot take a password on the command line, but it reads a
//! `.rdp` file that may carry the target address, the username and a DPAPI
//! protected password (`password 51:b:`). We generate such a file in the temp
//! directory, start mstsc with it and remove it again after a short delay.
//!
//! This lives in the desktop crate (not `platform`) because it needs `unsafe`
//! FFI to DPAPI while the platform crate forbids unsafe code.

use std::path::{Path, PathBuf};

/// Result of a successful RDP launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RdpLaunchOutcome {
    /// Whether the password was embedded into the `.rdp` file. When false the
    /// Remote Desktop client will prompt the user for the password.
    pub password_embedded: bool,
}

/// Launches the system Remote Desktop client against `ip`.
///
/// `username` and `password` are optional; when present they are written into
/// the generated `.rdp` file so the session can start without typing them.
pub fn launch_rdp(
    ip: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<RdpLaunchOutcome, String> {
    #[cfg(not(windows))]
    {
        let _ = (ip, username, password);
        Err(String::from(
            "RDP 仅支持 Windows（使用系统自带的远程桌面 mstsc.exe）",
        ))
    }

    #[cfg(windows)]
    {
        launch_rdp_windows(ip, username, password)
    }
}

/// Builds the `.rdp` file contents. Kept platform-independent so it can be
/// unit tested on every platform.
fn rdp_file_contents(ip: &str, username: Option<&str>, protected_password: Option<&str>) -> String {
    let mut lines = vec![format!("full address:s:{ip}")];

    if let Some(username) = username {
        lines.push(format!("username:s:{username}"));
    }

    match protected_password {
        Some(protected_password) => {
            lines.push(format!("password 51:b:{protected_password}"));
            lines.push(String::from("prompt for credentials:i:0"));
            lines.push(String::from("prompt for credentials once:i:0"));
        }
        None if username.is_some() => {
            lines.push(String::from("prompt for credentials:i:1"));
        }
        None => {}
    }

    lines.push(String::from("screen mode id:i:1"));
    lines.push(String::from("session bpp:i:32"));
    lines.push(String::from("authentication level:i:2"));

    let mut contents = lines.join("\r\n");
    contents.push_str("\r\n");
    contents
}

/// Temp file location for a host; the IP is sanitised so IPv6 addresses or
/// other odd inputs cannot escape the temp directory.
fn rdp_file_path(ip: &str) -> PathBuf {
    let safe: String = ip
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    std::env::temp_dir().join(format!("lanscanner-rdp-{safe}.rdp"))
}

/// `.rdp` files are conventionally UTF-16 LE with a BOM.
fn encode_rdp_file(contents: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(2 + contents.len() * 2);
    bytes.extend_from_slice(&[0xFF, 0xFE]);
    for unit in contents.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

fn write_rdp_file(path: &Path, contents: &str) -> std::io::Result<()> {
    std::fs::write(path, encode_rdp_file(contents))
}

#[cfg(windows)]
fn launch_rdp_windows(
    ip: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<RdpLaunchOutcome, String> {
    use std::process::Command;

    let username = username.map(str::trim).filter(|value| !value.is_empty());
    let password = password.map(str::trim).filter(|value| !value.is_empty());
    let protected_password = match password {
        Some(password) => Some(protect_password_hex(password)?),
        None => None,
    };

    let path = rdp_file_path(ip);
    write_rdp_file(
        &path,
        &rdp_file_contents(ip, username, protected_password.as_deref()),
    )
    .map_err(|error| format!("写入 RDP 配置文件失败: {error}"))?;

    let mut command = Command::new(mstsc_executable());
    command.arg(&path);
    platform::process::hide_console_window(&mut command);
    command
        .spawn()
        .map_err(|error| format!("启动 mstsc.exe 失败: {error}"))?;

    schedule_cleanup(path);

    Ok(RdpLaunchOutcome {
        password_embedded: password.is_some(),
    })
}

#[cfg(windows)]
fn mstsc_executable() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("mstsc.exe"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("mstsc.exe"))
}

/// Best-effort removal of the generated `.rdp` file once mstsc has read it.
#[cfg(windows)]
fn schedule_cleanup(path: PathBuf) {
    use std::time::Duration;

    const CLEANUP_DELAY: Duration = Duration::from_secs(20);
    const RETRIES: usize = 15;

    std::thread::spawn(move || {
        std::thread::sleep(CLEANUP_DELAY);
        for _ in 0..RETRIES {
            if std::fs::remove_file(&path).is_ok() || !path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Encrypts `password` with DPAPI (current-user scope) and returns the blob as
/// uppercase hex, the format mstsc expects for `password 51:b:`.
#[cfg(windows)]
fn protect_password_hex(password: &str) -> Result<String, String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };
    use windows::core::PCWSTR;

    let mut plain: Vec<u8> = password.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    let result = unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if let Err(error) = result {
        return Err(format!("加密 RDP 密码失败: {error}"));
    }

    let protected =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as _)));
    }

    Ok(protected.iter().map(|byte| format!("{byte:02X}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_include_address_and_username() {
        let contents = rdp_file_contents("192.168.1.20", Some("Administrator"), None);
        assert!(contents.contains("full address:s:192.168.1.20\r\n"));
        assert!(contents.contains("username:s:Administrator\r\n"));
        assert!(contents.contains("prompt for credentials:i:1\r\n"));
        assert!(!contents.contains("password 51:b:"));
    }

    #[test]
    fn contents_embed_protected_password_without_prompt() {
        let contents = rdp_file_contents("192.168.1.20", Some("Administrator"), Some("AABB"));
        assert!(contents.contains("password 51:b:AABB\r\n"));
        assert!(contents.contains("prompt for credentials:i:0\r\n"));
        assert!(contents.contains("prompt for credentials once:i:0\r\n"));
        assert!(!contents.contains("prompt for credentials:i:1"));
    }

    #[test]
    fn file_path_sanitises_host() {
        let path = rdp_file_path("fe80::1");
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name, "lanscanner-rdp-fe80__1.rdp");
        assert_eq!(
            rdp_file_path("10.0.0.5").file_name().unwrap(),
            "lanscanner-rdp-10.0.0.5.rdp"
        );
    }

    #[test]
    fn encodes_utf16le_with_bom() {
        let bytes = encode_rdp_file("a\r\n");
        assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
        assert_eq!(&bytes[2..], &[0x61, 0x00, 0x0D, 0x00, 0x0A, 0x00]);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_protected_password_roundtrips() {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
        };

        let hex = protect_password_hex("p@ss\"word").expect("protect");
        let mut blob: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect();
        let input = CRYPT_INTEGER_BLOB {
            cbData: blob.len() as u32,
            pbData: blob.as_mut_ptr(),
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
            .expect("unprotect");
        }
        let plain =
            unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
        unsafe {
            let _ = LocalFree(Some(HLOCAL(output.pbData as _)));
        }
        let units: Vec<u16> = plain
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "p@ss\"word");
    }
}
