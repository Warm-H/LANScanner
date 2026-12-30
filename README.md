<p align="center">
  中文 | <a href="./README_EN.md">English</a>
</p>
<h1 align="center"><img src="./picture/lanscanner-readme.png" alt="LANScanner logo" width="55" align="absmiddle" /> LANScanner</h1>

**发现局域网设备，验证 SSH，并一键打开 VS Code、终端、RDP、VNC 或 RustDesk。**

LANScanner 不只是一个局域网扫描器。它把“找设备、确认能不能连、用熟悉的工具打开它”串成一条顺手的桌面流程，省去手动查 IP、试端口、反复输凭据和来回切应用。

如果你经常在开发板、小主机、树莓派、NAS 或服务器之间切换，LANScanner 可以帮你更快知道哪台机器在线、哪台可以用 SSH 登录，接下来选一个趁手的远程工具进行一键连接。

### 为什么选择 LANScanner？

- 🚀 **一键远程：** 扫描到设备后，应用内可直接拉起终端、VS Code、RDP（Windows 远程桌面）、MobaXterm、VNC 或 RustDesk，不用手动复制 IP 地址。
- 🔐 **验证通过后快速连接：** SSH 凭证验证成功后，可直接从应用内发起连接，免密直接登录上述远程软件，减少重复输入和来回换。
- ⚡ **体验快如闪电：** 基于 Rust 构建，局域网扫描与界面反馈都保持轻快；启动时网卡探测在后台进行，窗口不会空等。
- 🗂 **SSH 凭证管理：** 常用用户名、密码可集中保存和管理，支持多选同时验证多个用户的凭据。
- 🖥 **现代桌面界面：** 基于系统自带 WebView2（Edge）渲染的 HTML/CSS/JS 界面，支持浅色 / 深色主题与中英文切换。
- 🐳 **Docker 容器连接：** 可检测到目标设备的 Docker 环境，一键通过 VS Code Dev Containers 进入指定容器。
- 🔄 **内置更新：** 从 GitHub Releases 检测新版本并一键下载安装；内置多个 GitHub 加速源，检查与下载会自动择优并在失败时回退。

### 演示

<p align="center">
  <video src="https://github.com/user-attachments/assets/dee520e0-09e3-4d47-910e-ff16eb135f38" controls autoplay loop muted playsinline width="640" />
</p>

---

## 此处下载

- 下载总览：https://github.com/Warm-H/LANScanner/releases/latest
- Windows（x86_64，单文件便携版）：https://github.com/Warm-H/LANScanner/releases/latest/download/LANScanner.exe

下载后直接双击 `LANScanner.exe` 即可运行，无需安装。系统需要 Microsoft Edge WebView2 Runtime（Windows 11 与新版 Windows 10 已自带；若缺失可从微软官网安装）。

当前仅提供 Windows 构建；macOS / Linux 可参考下方「构建说明」从源码编译。

应用内置更新检查：启动后会自动在后台检测 GitHub 上的新版本（有新版本时顶栏更新按钮出现红点并弹出提示），也可以随时点击顶栏的更新图标手动检查。检查与下载会优先使用内置的 GitHub 加速源，失败时自动回退到直连 GitHub。

---

## 🚀 使用说明

1. **启动应用。** 首次打开会立即显示界面，网卡信息在后台检测完成后自动填充。

2. **选择网卡：** 在「扫描」页的网卡下拉框里选择要扫描的网络接口，右侧的刷新按钮可重新枚举本机网卡。顶栏右侧的云朵图标用于检查并安装更新。

   <p align="center"><img src="./picture/ui-scan.jpg" alt="Scan page" /></p>

3. **设置扫描参数：** 确认目标网段（CIDR 格式）、端口（逗号分隔，最多 8 个）和并发数。

4. **填写 SSH 凭据：** 在用户名输入框右侧点击箭头，可多选已保存的用户名；密码支持逗号分隔多个凭据。凭据也可以提前在「凭据」页集中管理。

5. **开始扫描：** 点击「开始扫描」，发现的在线主机、开放端口会实时出现在下方；点击「验证」图标即可对 SSH 可达的设备批量验证凭据。

   <p align="center"><img src="./picture/ui-results.jpg" alt="Scan results" /></p>

6. **连接设备：**
   - 设备列表会把最近连接成功、验证通过、SSH 可达的主机排在前面。
   - 点击设备卡片打开详情抽屉，即可一键用终端、VS Code、RDP、MobaXterm、VNC 或 RustDesk 连接，也可以直接进入设备上的 Docker 容器。
   - RDP 调用 Windows 自带的远程桌面（`mstsc.exe`），使用当前已验证或填写的用户名和密码自动登录；若目标 Windows 账户不同，远程桌面会提示重新输入。
   - 扫描结果会保存在「历史」页，支持对比与 CSV 导出；「凭据」页用于管理用户名密码与 RustDesk 凭据。

   <p align="center"><img src="./picture/ui-credentials.jpg" alt="Credentials page" /></p>

---

## 🏗 架构说明

LANScanner 采用模块化的 Cargo Workspace 架构，分离业务逻辑、平台相关能力与桌面界面：

- **`crates/core`**：应用的核心逻辑。包含局域网发现与端口扫描、SSH 协议处理（`russh`）、Docker 检测、凭据与配置存储。与界面完全无关。
- **`crates/platform`**：操作系统相关能力。包括枚举网络接口、收集邻居信息、查找与启动外部工具（终端、VS Code、MobaXterm、VNC、RustDesk）等。
- **`crates/desktop`**：桌面应用本体。使用 `tao` + `wry` 承载系统 WebView2 窗口，界面由内嵌的 HTML/CSS/JS（`web/`）实现；通过本地自定义协议 `ls://localhost/` 提供页面与 JSON API，后端状态以全量快照推送给前端，前端操作以命令形式回传。

此外：

- `crates/desktop/build.rs` 负责把应用图标与版本信息嵌入 Windows 可执行文件；
- `tools/build/` 存放各平台的一键构建脚本。

---

## 🛠 构建说明

1. **克隆仓库并进入目录：**

   ```bash
   git clone https://github.com/Warm-H/LANScanner.git
   cd LANScanner
   ```

2. **使用 Cargo 构建：**

   ```bash
   cargo build --release -p lanscanner-desktop
   ```

   产物位于 `target/release/LANScanner.exe`（Windows）；Linux / macOS 下为同名可执行文件。

3. **或使用构建脚本：**
   自动化构建脚本统一存放在 `tools/build/` 目录下：Windows 使用 `windows.ps1`，macOS 使用 `macos.sh`，Linux 使用 `linux.sh`。

4. **运行测试：**

   ```bash
   cargo test --workspace
   ```

构建需要 Rust 工具链；Windows 下还需要 MSVC 生成工具与 Windows SDK（用于编译资源与嵌入图标）。

---

## 🗺 未来计划

- [x] 基于 WebView2 的桌面界面重写
- [x] 单文件便携版 Windows 构建
- [x] 扫描历史、凭据多选与设备排序优化
- [ ] macOS / Linux 桌面包

------

## 致谢

[Linux.Do](https://linux.do/) 社区
