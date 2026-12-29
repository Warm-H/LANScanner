use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR should be set"),
    );
    let icon_path = manifest_dir
        .parent()
        .map(|crates_dir| {
            crates_dir
                .join("platform")
                .join("assets")
                .join("lanscanner.ico")
        })
        .expect("crates directory should be discoverable from the desktop crate");
    println!("cargo:rerun-if-changed={}", icon_path.display());

    ensure_rc_path();

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(icon_path.to_string_lossy().as_ref())
        .set("ProductName", "LANScanner")
        .set("FileDescription", "LANScanner - LAN SSH Scanner")
        .set("OriginalFilename", "LANScanner.exe")
        .set("InternalName", "LANScanner")
        .set("LegalCopyright", "MIT License")
        .set("FileVersion", &version)
        .set("ProductVersion", &version);

    if let Err(error) = resource.compile() {
        panic!("failed to compile Windows icon resource: {error}");
    }
}

/// `winresource` shells out to the Windows SDK `rc.exe`. Locate it ourselves
/// (newest installed Windows 10/11 SDK) so the build also works when `RC_PATH`
/// is not set or the registry lookup is unavailable.
fn ensure_rc_path() {
    if std::env::var_os("RC_PATH").is_some() {
        return;
    }
    let Some(rc) = find_windows_sdk_rc() else {
        return;
    };
    // Build scripts are single-threaded; setting the variable is safe here.
    unsafe {
        std::env::set_var("RC_PATH", &rc);
    }
}

fn find_windows_sdk_rc() -> Option<PathBuf> {
    let root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut best: Option<(Vec<u32>, PathBuf)> = None;
    for entry in std::fs::read_dir(&root).ok()?.flatten() {
        let rc = entry.path().join("x64").join("rc.exe");
        if !rc.is_file() {
            continue;
        }
        let version: Vec<u32> = entry
            .file_name()
            .to_string_lossy()
            .split('.')
            .filter_map(|part| part.parse::<u32>().ok())
            .collect();
        if best.as_ref().is_none_or(|(current, _)| version > *current) {
            best = Some((version, rc));
        }
    }
    best.map(|(_, rc)| rc)
}
