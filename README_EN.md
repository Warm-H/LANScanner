<p align="center">
  <a href="./README.md">中文</a> | English
</p>
<h1 align="center"><img src="./picture/lanscanner-readme.png" alt="LANScanner logo" width="55" align="absmiddle" /> LANScanner</h1>

**Discover local network devices, verify SSH connections, and launch Terminal, VS Code, RDP, MobaXterm, VNC, or RustDesk with a single click.**

LANScanner is more than just a LAN scanner. It streamlines finding devices, confirming connectivity, and launching them with a familiar tool into one seamless desktop workflow, eliminating the need to manually check IPs, test ports, repeatedly enter credentials, and switch between applications.

If you frequently switch between development boards, minicomputers, Raspberry Pis, NAS, or servers, LANScanner helps you quickly identify which machines are online and which can be accessed via SSH. Then, choose a suitable remote access tool for a one-click connection.

### Why Choose LANScanner?

- 🚀 **One-Click Remote Access:** After scanning for devices, launch Terminal, VS Code, RDP (Windows Remote Desktop), MobaXterm, VNC, or RustDesk directly from the app without manually copying IP addresses.
- 🔐 **Fast Connection After Verification:** After successful SSH credential verification, connections can be initiated directly from within the application, reducing repetitive input and switching between credentials.
- ⚡ **Lightning-Fast Experience:** Built on Rust, both LAN scanning and UI feedback stay snappy. Adapter detection runs in the background at startup so the window never sits blank.
- 🗂 **SSH Credential Management:** Frequently used usernames and passwords can be centrally stored and managed, and several usernames can be multi-selected for verification at once.
- 🖥 **Modern Desktop UI:** A bundled HTML/CSS/JS interface rendered by the system WebView2 (Edge), with light/dark themes and Chinese/English switching.
- 🐳 **Docker Container Connection:** Detects Docker on the target device and supports one-click remote login to Docker containers (via the VS Code Dev Containers extension).
- 🔄 **Built-in Updates:** Checks GitHub Releases for new versions and installs them in one click. Several GitHub acceleration mirrors are built in; checks and downloads pick a working source and fall back to GitHub direct on failure.

### Demo

<p align="center">
  <video src="https://github.com/user-attachments/assets/dee520e0-09e3-4d47-910e-ff16eb135f38" controls autoplay loop muted playsinline width="640" />
</p>

---

## Downloads

- Release overview: https://github.com/Warm-H/LANScanner/releases/latest
- Windows (x86_64, single-file portable): https://github.com/Warm-H/LANScanner/releases/latest/download/LANScanner.exe

Download and double-click `LANScanner.exe` — no installer needed. The system needs the Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 and recent Windows 10; install it from Microsoft if missing).

Only Windows builds are published for now; macOS / Linux users can build from source as described below.

Updates are built in: shortly after launch the app checks GitHub Releases in the background (a red dot appears on the header update button and a prompt opens when a newer version exists), and the update button in the header runs a manual check at any time. Checks and downloads prefer the built-in GitHub acceleration mirrors and fall back to GitHub direct when needed.

---

## 🚀 Usage

1. **Launch the application.** The window appears immediately; adapters are filled in once background detection finishes.

2. **Choose a network:** Pick the network interface to scan in the Adapter dropdown on the Scan page. The button on its right re-enumerates local adapters. The cloud icon on the right of the header checks for and installs updates.

   <p align="center"><img src="./picture/ui-scan.jpg" alt="Scan page" /></p>

3. **Set scan parameters:** Confirm the target subnet (CIDR), ports (comma-separated, up to 8), and worker count.

4. **Enter SSH credentials:** Use the arrow next to the username field to multi-select saved usernames; passwords accept comma-separated values. Credentials can also be managed on the Credentials page.

5. **Start scanning:** Click "Start scan" and watch hosts and open ports appear in real time. Use the Verify button to batch-check SSH credentials on reachable hosts.

   <p align="center"><img src="./picture/ui-results.jpg" alt="Scan results" /></p>

6. **Connect to a device:**
   - The device list ranks recently connected and verified hosts first, followed by other SSH-reachable hosts.
   - Click a device card to open its detail drawer, then launch Terminal, VS Code, RDP, MobaXterm, VNC, or RustDesk with one click — or enter a Docker container on that host.
   - RDP uses the built-in Windows Remote Desktop client (`mstsc.exe`) with the verified or entered username and password. If the target Windows account differs, Remote Desktop will prompt for credentials.
   - Scan results are kept on the History page with comparison and CSV export; the Credentials page stores usernames/passwords and RustDesk credentials.

   <p align="center"><img src="./picture/ui-credentials.jpg" alt="Credentials page" /></p>

---

## 🏗 Architecture

LANScanner is organized as a modular Cargo workspace that separates business logic, platform integration, and the desktop UI:

- **`crates/core`**: Core logic — LAN discovery and port scanning, SSH handling (`russh`), Docker detection, and credential/config storage. Completely UI-agnostic.
- **`crates/platform`**: OS-specific capabilities — enumerating network interfaces, collecting neighbor information, and locating and launching external tools (Terminal, VS Code, MobaXterm, VNC, RustDesk).
- **`crates/desktop`**: The desktop app itself. It hosts a system WebView2 window with `tao` + `wry`; the UI is embedded HTML/CSS/JS (`web/`), served over the local custom protocol `ls://localhost/`. The Rust backend pushes full JSON state snapshots to the frontend, and the frontend sends commands back.

Also:

- `crates/desktop/build.rs` embeds the application icon and version info into the Windows executable;
- `tools/build/` contains one-click build scripts for each platform.

---

## 🛠 Build

1. **Clone the repository:**

   ```bash
   git clone https://github.com/Warm-H/LANScanner.git
   cd LANScanner
   ```

2. **Build with Cargo:**

   ```bash
   cargo build --release -p lanscanner-desktop
   ```

   The output is `target/release/LANScanner.exe` on Windows (or a same-named binary on Linux/macOS).

3. **Or use the build scripts:**
   All automation scripts live under `tools/build/`: `windows.ps1` on Windows, `macos.sh` on macOS, `linux.sh` on Linux.

4. **Run tests:**

   ```bash
   cargo test --workspace
   ```

Building requires a Rust toolchain; on Windows you also need the MSVC build tools and Windows SDK (for compiling resources and embedding the icon).

---

## 🗺 Roadmap

- [x] Desktop UI rewritten on WebView2
- [x] Single-file portable Windows build
- [x] Scan history, credential multi-select and device ordering improvements
- [ ] macOS / Linux desktop packaging

------

## Acknowledgments

[Linux.Do](https://linux.do/) Community
