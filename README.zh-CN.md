<div align="center">

<img src="src-tauri/icons/128x128.png" width="76" alt="QuotaPulse 图标" />

# QuotaPulse（CMK75 键盘小屏版）

专为 **Windows** 打造的轻量系统托盘、桌面悬浮窗与 **腹灵 CMK75 键盘小屏（`240 × 135`）** 额度监控工具，支持 **Codex (GPT)** 与 **Antigravity（Gemini Models、Claude & GPT、Gemini 4 Argon）** —— **可单独只用其中一个，也可双服务同屏查看并同步到键盘屏幕**。

[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=flat-square&logo=windows)](https://github.com/ChengruWu/QuotaPulse/releases)
[![Version](https://img.shields.io/badge/Version-cmk75--v0.2.1-4F7DF6?style=flat-square)](https://github.com/ChengruWu/QuotaPulse/releases)
[![Stack](https://img.shields.io/badge/Built%20with-Tauri%202%20%C2%B7%20React%20%C2%B7%20Rust-24C8DB?style=flat-square)](#本地开发与发布)
[![License](https://img.shields.io/badge/License-MIT-22C55E?style=flat-square)](LICENSE)

[English](README.md) · **简体中文**

> **分支说明**：当前 `cmk75` 分支为面向 **腹灵 CMK75 键盘小屏用户** 的独立版本，使用独立的 `cmk75-v*` 预发布版本与 `cmk75-latest` 自动更新通道。如果你不需要键盘小屏推送功能，请使用 [`main`](https://github.com/ChengruWu/QuotaPulse/tree/main) 分支的[标准正式版](https://github.com/ChengruWu/QuotaPulse/releases/latest)。

<br />

<img src="docs/images/quota-states-zh.png" alt="QuotaPulse v0.2.1 双服务总览卡片健康状态预览" width="100%" />

</div>

---

## 核心特性

- **支持单独使用 Codex 或 Antigravity，也支持双服务同屏**：无需同时安装或登录两个工具。随时在面板顶栏设置或托盘 **Services / 显示服务** 子菜单中独立开关任一服务——仅开启单服务时弹窗自动收窄（仅 GPT 为 `360 × 240`，仅 Gemini 为 `360 × 250`–`316`，双服务为 `360 × 460`），停止隐藏服务的后台轮询，且不会对未启用的服务报未登录提示。
- **多服务与多档位套餐全面适配**：独立读取本机 **Codex Desktop (GPT)** 与 **Antigravity**（`Gemini Models` 5 小时 / 周额度——含 Gemini 4 Neon/Carbon/Argon/Hydrogen——以及 `Claude & GPT` 5 小时 / 周额度，并向下兼容独立的 `Gemini 4 Argon` 周额度池）数据，两套数据源故障完全隔离。对于同时包含 5 小时与周额度的订阅（如 **Codex Plus**、**Gemini Pro**），完整展示双周期窗口；对于纯周额度套餐（如 **Codex Pro** 与 **Gemini Ultra**），自动切换为纯周额度精简布局。
- **7 路任务栏托盘额度自由切换（5h / 周额度）**：在 Windows 系统托盘图标（`32 × 32`）上实时绘制剩余百分比，提供差异化渐变底色、健康色边框与双行多池速览 Tooltip。可在卡片分段按钮或托盘右键菜单中随时切换 **Codex (GPT)**（5h / 周额度）、**Gemini**（5h / 周额度）、**Claude & GPT**（5h / 周额度）与 **Gemini 4 Argon**（周额度）。
- **多源可拖拽桌面悬浮球（`100 × 100`）**：在托盘右键菜单开启 **Floating widget / 桌面悬浮窗**，即可显示半透明悬浮球，实时跟随当前所选托盘源并标注服务/周期标签（`GPT`、`GPT·W`、`GEM`、`GEM·W`、`3P`、`3P·W`、`ARGON`），右上角徽章展示 Codex 重置机会数或次要窗口额度；悬停平滑贴边展开详情，支持置顶与鼠标穿透锁定。
- **诚实的状态与健康分级**：以健康（`>= 50%`）、预警（`10%–49%`）、告急（`< 10%`）三套极光配色直观区分余量；遇到过期（stale）、未登录（支持一键 **打开 Antigravity**）或接口不可用时如实提示，绝不伪造或估算数值。
- **内置中英双语切换与独立签名自动更新**：卡片顶栏与托盘菜单均支持一键切换简体中文（`zh-CN`）/ 英文（`en`），偏好配置带 `.json.bak` 原子备份持久化，启动及每 6 小时自动通过独立的 `cmk75-latest` 通道检查带签名校验的 Windows NSIS 更新。
- **腹灵 CMK75 键盘小屏（`240 × 135`）同步**：将当前托盘选中的额度源实时渲染为极光状态卡片（含健康分级、大号剩余百分比、本地重置时间、副行信息与进度条），通过 Windows USB HID 推送至有线连接的 CMK75，内置低频省心防闪存磨损策略、`DeviceID 3411` 校验与 `rhythm_service.exe` 冲突避让。

## 界面预览

### 独立单服务模式（仅显示 GPT / 仅显示 Gemini）

<div align="center">
<img src="docs/images/quota-single-service-zh.png" alt="QuotaPulse v0.2.1 仅显示 GPT 与仅显示 Gemini 单服务精简卡片预览" width="82%" />
</div>

不需要同时使用两个服务？通过面板右上角设置图标或托盘右键 **Services / 显示服务** 子菜单隐藏任一服务后，弹窗会自动紧凑缩放（**仅显示 GPT** 为 `360 × 240`；**仅显示 Gemini** 含子额度池为 `360 × 316`，不含子池为 `360 × 250`），并暂停已隐藏服务的后台轮询。

| 纯周额度套餐（`Codex Pro` 与 `Gemini Ultra`） | Codex 重置机会与到期明细 |
| :---: | :---: |
| <img src="docs/images/quota-weekly-only-zh.png" alt="QuotaPulse v0.2.1 Codex Pro 与 Gemini Ultra 纯周额度卡片预览" width="320" /> | <img src="docs/images/quota-reset-expiration-zh.png" alt="QuotaPulse v0.2.1 Codex 重置机会到期弹窗预览" width="320" /> |
| 纯周额度订阅自动将周额度提升为主视图展示、隐藏无意义的 `5h` 按钮，并准确追踪周额度托盘源（`GPT·W` / `GEM·W` / `3P·W`）。 | 只读展示可用 Codex 重置机会数量及具体过期时间弹窗，避免误操作消耗额度。 |

### 多源桌面悬浮球（`100 × 100`）

<div align="center">
<img src="docs/images/quota-orb.png" alt="QuotaPulse v0.2.1 多源桌面悬浮球预览" width="520" />
</div>

实时跟随所选托盘额度源（`GPT`、`GPT·W`、`GEM`、`GEM·W`、`3P`、`3P·W`、`ARGON`），角标展示重置次数或次要周期百分比，鼠标悬停平滑展开卡片。

### Windows 系统托盘实时监控与弹出面板

| 双服务 5h + 周限额模式（Codex Plus + Gemini Pro，托盘追踪 Gemini `5h` `93%`） | 混搭套餐模式（`Codex Plus` 5h/周 + `Gemini Ultra` 纯周额度，托盘追踪 `74%`） |
| :---: | :---: |
| <img src="docs/images/quota-tray.png" alt="QuotaPulse Windows 系统托盘实时数字图标（93%）与中文双服务 5h/周弹出面板预览" width="320" /> | <img src="docs/images/quota-tray-mixed.png" alt="QuotaPulse Windows 系统托盘 Codex Plus 与 Gemini Ultra 混搭套餐英文面板预览" width="320" /> |
| 真实 Windows 11 任务栏托盘图标实时绘制当前所选额度池百分比（`93%`），点击图标即在任务栏上方展开总览卡片。 | 支持两个服务各自使用不同订阅档位（有 5h 窗口与纯周额度自动混排），随时在托盘菜单切换展示的额度源。 |

### 健康状态说明

| 状态 | 触发条件 | 视觉表现 |
| --- | --- | --- |
| **健康（Healthy）** | 剩余额度 `>= 50%` | 冷蓝薄荷极光背景 + 蓝色进度条 |
| **预警（Caution）** | 剩余额度 `10%–49%` | 暖琥珀金极光背景 + 琥珀色进度条 |
| **告急（Critical）** | 剩余额度 `< 10%` | 珊瑚橙极光背景 + 红橙色进度条 |
| **过期 / 未登录 / 不可用** | 刷新失败、缓存超时（> 30 分钟）或本地未登录 | 清晰内联状态卡，提供一键刷新及 **打开 Antigravity** 入口 |

## 工作原理

QuotaPulse 仅读取你 Windows 本机已有的登录态，并发起只读 HTTPS 额度查询：

| 服务 | 本地数据源 | 轮询频率 | 读取策略与回退机制 |
| --- | --- | --- | --- |
| **Codex (GPT)** | `%CODEX_HOME%\auth.json` 或 `%USERPROFILE%\.codex\auth.json` | 每 **10 秒** | 向 ChatGPT 额度与重置机会只读接口发起 HTTPS 查询。 |
| **Antigravity**（`Gemini Models`、`Claude & GPT`、`Gemini 4 Argon`） | 先静默预检（`AGY_CLI_CDE_AUTH_ACTION=check`），已登录后静默调用 `agy.exe --log-file %TEMP%\quotapulse-agy-poll.log --output-format json --print-timeout 15s -p "/usage"`（`AGY_CLI_DISABLE_AUTO_UPDATE=true`、`AGY_CLI_NONINTERACTIVE_HEADLESS=1`）；未登录时支持应用内一键 **登录 Gemini**（`AGY_CLI_CDE_AUTH_ACTION=login`） | 每 **60 秒**（手动刷新时立即触发） | 自动探测 `%USERPROFILE%\.gemini\bin\agy.exe`、常见安装目录、`PATH` 或 `ANTIGRAVITY_CLI_PATH`。未登录时静默提示而不反复弹出浏览器；点击 **登录 Gemini** 可由 `agy.exe` 直接完成浏览器本地回调授权，无需打开 Antigravity 或 VS Code。缺失 CLI 或执行失败时，回退至严格只读模式（`SQLITE_OPEN_READ_ONLY`）打开 `%APPDATA%\Antigravity\User\globalStorage\state.vscdb`（或 `Antigravity IDE` / `%USERPROFILE%\.gemini\oauth_creds.json`，可通过 `ANTIGRAVITY_AUTH_PATH` 自定义）。 |

> 网页预览模式（`npm run dev`）使用双服务模拟数据；真实额度读取需运行 Windows Tauri 桌面端并保持本地登录有效。

## Windows 托盘与操作

QuotaPulse 启动后默认驻留在 Windows 系统托盘中：

- **左键单击托盘图标**：在任务栏旁弹出或收起总览面板（再次点击或点击窗口外自动隐藏）。
- **右键单击托盘图标**：
  - **Floating widget / 桌面悬浮窗** —— 显示或隐藏可拖拽的 `100 × 100` 桌面悬浮球。
  - **Refresh now / 立即刷新** —— 立即并行刷新已启用的全部服务额度。
  - **Services / 显示服务** —— 独立开关 **Codex (GPT)** 与 **Antigravity (Gemini)**（至少保留一项启用）。
  - **Tray display / 托盘显示额度** —— 在当前可用的 `5h` 与 `周额度` 池之间切换任务栏托盘图标。
  - **Keyboard screen (CMK75) / 键盘小屏 (CMK75)** —— 控制 **Auto-sync to CMK75 / 自动同步到小屏**（默认开启）、**Low-frequency mode / 低频省心模式**（默认开启）、**Push now / 立即推送**，以及选择写入目标 **Layer 1–5 / 图层 1–5**（默认 **图层 5**）。
  - **Check for updates / 检查更新**、**Unlock widget / 解锁穿透**、**Switch Language / 切换语言**、**Start at login / 开机自启**、**Quit / 退出**。

> **托盘图标显示提示**：Windows 默认可能将新应用图标折叠进任务栏溢出箭头（`^`）。如需常驻任务栏右下角，请前往 **设置 → 个性化 → 任务栏 → 其他系统托盘图标**，开启 **QuotaPulse**。

## 腹灵 CMK75 键盘小屏同步

<div align="center">
<img src="docs/images/cmk75-screen-zh.png" alt="QuotaPulse 腹灵 CMK75 240x135 键盘小屏真实渲染预览（涵盖 Codex、Gemini、Claude & GPT 与 Argon）" width="88%" />
</div>

本分支内置 Windows 原生 USB HID 屏幕推送能力，适配 **腹灵 CMK75**（`VID 0x3151`、`PID 0x4015`、`UsagePage 0xFFFF`、`Usage 0x0002`，并校验 `DeviceID == 3411`）：

- **有线 USB 直连**：通过 CMK75 厂商 HID 协议（`0xA5` 握手 + 1158 个 `0x25` 列主序 RGB565 数据包）写入屏幕；发送前先检测设备连接与冲突，未插线或无线模式下不会白跑渲染。
- **与托盘源和界面语言联动**：自动跟随当前托盘选中的额度源（`CODEX`、`GEMINI`、`CLAUDE/GPT` 或 `ARGON` 的 `5H` / 周额度）与中英文设置，渲染 240×135 卡片（品牌胶囊、健康徽章、大号百分比、本地重置时间、副行额度与底部进度条）。
- **防闪存磨损策略**：
  - **低频省心模式（默认）**：仅在图层/额度源/健康档位/状态/语言变化或百分比变动 `>= 5%` 时立即推送；小幅波动或重置时间标签变化最多每 **30 分钟** 刷新一次（采用本地绝对重置时间，无需频繁刷屏即可保持准确）。
  - **实时模式**：核心状态变化立即推送；仅重置时间标签变化时按剩余时间自适应节流（`<= 10m` 冷却 60 秒、`< 60m` 冷却 120 秒、其余冷却 300 秒）。
  - **失败退避与强推**：断连或冲突后自动重试冷却 60 秒；点击托盘 **立即推送** 即使关闭自动同步也会立即执行一次推送。
- **驱动冲突避让**：当检测到腹灵驱动 `rhythm_service.exe` 占用接口且灯效处于音乐律动/屏幕同步（`LedMode 20–22`）时，自动跳过写入以防止半帧花屏。
- **排查与测试脚本**：最近一次推送状态会单行覆盖记录到 `%TEMP%\quotapulse-cmk75.log`；仓库附带 `scripts/cmk75-screen-test.ps1`（默认 `-PreviewOnly` 导出预览图，也可 `-Push -Layer 5` 单独测试推屏）。

## 下载与安装（Windows）

前往 GitHub Releases 下载 CMK75 键盘小屏版安装包：

- **CMK75 专属版本（`cmk75-v*` 预发布列表）**：https://github.com/ChengruWu/QuotaPulse/releases
- **普通标准版（不含键盘小屏推送）**：https://github.com/ChengruWu/QuotaPulse/releases/latest
- **推荐安装包**：
  - NSIS 安装包：`QuotaPulse_0.2.1_x64-setup.exe`（默认支持应用内自动更新）
  - MSI 安装包：`QuotaPulse_0.2.1_x64_en-US.msi`
- **与普通版二选一安装 & 更新隔离**：CMK75 版与标准版共用 `app.quotafloat.desktop` 应用标识和 `%APPDATA%\app.quotafloat.desktop\preferences.json` 配置文件，切换版本可无缝保留原有偏好设置；但更新通道完全独立（固定拉取 `releases/download/cmk75-latest/latest.json`），两套版本不会互相串更。

> **SmartScreen 提示**：当前安装包未附加 Windows Authenticode 代码签名证书，首次运行可能弹出 Windows SmartScreen 提示。应用内自动更新包均附带 Tauri 加密签名（`.sig` / `latest.json`）以校验更新完整性。

## 隐私与安全边界

QuotaPulse 坚持本机优先与严格只读原则：

- 仅读取本地 Codex 与 Antigravity 登录态用于查询剩余额度窗口。
- Codex 凭据仅发送至 ChatGPT 额度接口，Antigravity 凭据仅发送至 Google Cloud Code 额度接口（或交由本机官方 `agy.exe` 处理）。
- 磁盘仅在 `%APPDATA%\app.quotafloat.desktop\` 保存 UI 偏好设置（`preferences.json` 与 `.json.bak`）。
- 绝不复制或持久化任何 Token、账号 ID、提示词、对话记录、原始接口响应或本地凭据路径。
- 不包含任何遥测、统计埋点、崩溃上报或第三方追踪。

完整说明请参阅 [PRIVACY.md](PRIVACY.md)、[SECURITY.md](SECURITY.md) 与 [docs/KNOWN-LIMITATIONS.md](docs/KNOWN-LIMITATIONS.md)。

## 本地开发与发布

### 环境要求

- **操作系统**：Windows 10 / 11 (x64)
- **Node.js**：20+
- **Rust**：Stable MSVC 工具链 + Microsoft C++ Build Tools

### 常用命令

```powershell
npm install
npm run dev
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
npm run tauri dev
```

### CI 与自动发布

GitHub Actions 面向 Windows 平台配置了完整流水线：

- **CI（push / PR）**：自动运行前端测试（`npm test`）、Rust 单元测试（`cargo test`）、Web 构建（`npm run build`）、依赖审计与 Windows Tauri 打包校验。
- **`cmk75-v*` 标签发布**：在 `windows-latest` 上构建带更新签名的 Windows 产物（`NSIS`、`MSI`、`.sig`、`latest.json`），以 **Pre-release** 形式发布 `QuotaPulse CMK75 v<version>`（不影响 `main` 的 `/releases/latest`），并自动将 `latest.json` 同步到 `cmk75-latest` 滚动更新通道。
- **维护同步**：通用功能修复先在 `main` 提交，再在 `cmk75` 分支执行 `git merge main` 同步（切勿将 `cmk75` 反向合并回 `main`）。

详情请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 致谢

QuotaPulse 最初基于 [change-42-yhmm/quota-float](https://github.com/change-42-yhmm/quota-float)（MIT 协议）衍生开发，后续独立演进为面向 Windows 的 Codex (GPT) 与 Antigravity（Gemini、Claude & GPT、Gemini 4 Argon）双服务额度监控工具。诚挚感谢原作者与贡献者提供的基础架构与视觉设计灵感。

## 反馈与许可

- **问题反馈**：欢迎通过 [GitHub Issues](https://github.com/ChengruWu/QuotaPulse/issues) 提交缺陷、兼容性报告或功能建议（请务必脱敏 Token、账号 ID、原始接口响应与本地路径）。
- **开源协议**：[MIT](LICENSE)
