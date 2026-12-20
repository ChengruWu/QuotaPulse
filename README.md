<div align="center">

<img src="src-tauri/icons/128x128.png" width="76" alt="QuotaPulse icon" />

# QuotaPulse (CMK75 Edition)

Windows-only system tray monitor, floating desktop widget, and **FL-ESPORTS CMK75 keyboard LCD (`240 × 135`)** sync tool for **Codex (GPT)** and **Antigravity (Gemini Models, Claude & GPT, Gemini 4 Argon)** — use **either service independently** or monitor **both together** at a glance.

[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=flat-square&logo=windows)](https://github.com/ChengruWu/QuotaPulse/releases)
[![Version](https://img.shields.io/badge/Version-cmk75--v0.2.1-4F7DF6?style=flat-square)](https://github.com/ChengruWu/QuotaPulse/releases)
[![Stack](https://img.shields.io/badge/Built%20with-Tauri%202%20%C2%B7%20React%20%C2%B7%20Rust-24C8DB?style=flat-square)](#development--release)
[![License](https://img.shields.io/badge/License-MIT-22C55E?style=flat-square)](LICENSE)

**English** · [简体中文](README.zh-CN.md)

> **Branch note**: This `cmk75` branch is the dedicated **FL-ESPORTS CMK75 keyboard LCD edition** with its own `cmk75-v*` releases and isolated `cmk75-latest` auto-update channel. Don't have a CMK75 keyboard? Use the standard edition on the [`main`](https://github.com/ChengruWu/QuotaPulse/tree/main) branch / [latest stable release](https://github.com/ChengruWu/QuotaPulse/releases/latest).

<br />

<img src="docs/images/quota-states.png" alt="QuotaPulse v0.2.1 dual-service overview card health states" width="100%" />

</div>

---

## Highlights

- **Use Codex only, Antigravity only, or both together**: Neither service is required to use the other. Toggle either anytime via the topbar slider menu or tray **Services / 显示服务** submenu—the popup automatically compacts to match (`360 × 240` for Codex-only, `360 × 250`–`316` for Antigravity-only, or `360 × 460` for dual-service), pauses background polling for hidden providers, and never shows missing-login warnings for services you don't use.
- **All-in-one tier & multi-pool coverage**: Independently reads local **Codex Desktop (GPT)** and **Antigravity** (`Gemini Models` 5h/weekly — including Gemini 4 Neon/Carbon/Argon/Hydrogen — and `Claude & GPT` 5h/weekly, plus legacy `Gemini 4 Argon` weekly when returned) quotas with full fault isolation. Dual-window plans (such as **Codex Plus** and **Gemini Pro**) show both 5h and Weekly windows, while weekly-only tiers (such as **Codex Pro** and **Gemini Ultra**) automatically adapt to a clean Weekly-only layout.
- **7 selectable taskbar quota sources (5h & Weekly)**: Displays the live remaining percentage directly on the Windows system tray icon (`32 × 32`, with provider-tinted gradients, health-colored borders, and a two-line multi-pool tooltip). Switch anytime between **Codex (GPT)** (`5h` / `Weekly`), **Gemini** (`5h` / `Weekly`), **Claude & GPT** (`5h` / `Weekly`), and **Gemini 4 Argon** (`Weekly`) from the card pills or tray right-click menu.
- **Multi-source draggable floating orb (`100 × 100`)**: Toggle **Floating widget / 桌面悬浮窗** from the tray menu to float a translucent draggable orb that tracks your active tray quota source (`GPT`, `GPT·W`, `GEM`, `GEM·W`, `3P`, `3P·W`, `ARGON`), shows a corner badge (Codex reset credits or secondary window), expands smoothly on hover while anchoring to screen edges, and supports always-on-top and click-through lock.
- **Honest health & status indicators**: Healthy (`>= 50%`), caution (`10%–49%`), and critical (`< 10%`) color themes, plus clear stale, signed-out (with one-click **Open Antigravity**), and unavailable states—never fabricates or estimates percentages.
- **Built-in bilingual UI & signed auto-updates**: One-click Chinese (`zh-CN`) / English (`en`) switch inside the overview card or tray menu, atomic preference persistence (`.json.bak` backup), and signed Windows NSIS auto-updates via the isolated `cmk75-latest` channel (checked on startup and every 6 hours).
- **FL-ESPORTS CMK75 keyboard LCD (`240 × 135`) sync**: Renders the active tray quota source (health color theme, hero percentage, local reset time, secondary window, and progress bar) and pushes it to a wired CMK75 over Windows USB HID with low-frequency flash-wear protection, `DeviceID 3411` verification, and `rhythm_service.exe` contention detection.

## Interface Preview

### Independent Single-Service Mode (GPT Only / Gemini Only)

<div align="center">
<img src="docs/images/quota-single-service.png" alt="QuotaPulse v0.2.1 single-service GPT only and Gemini only overview cards" width="82%" />
</div>

Don't use both services? Hide either one anytime via the topbar slider popover or the tray **Services / 显示服务** submenu. The popup automatically compacts to match the active service (`360 × 240` for **Codex / GPT only**, `360 × 316` for **Antigravity / Gemini only** with sub-pools, or `360 × 250` without sub-pools) and pauses background polling for the hidden provider.

| Weekly-Only Tiers (`Codex Pro` & `Gemini Ultra`) | Codex Reset Credits & Expiration Details |
| :---: | :---: |
| <img src="docs/images/quota-weekly-only.png" alt="QuotaPulse v0.2.1 Codex Pro and Gemini Ultra weekly-only overview card" width="320" /> | <img src="docs/images/quota-reset-expiration.png" alt="QuotaPulse v0.2.1 Codex reset credits expiration popover" width="320" /> |
| Weekly-only subscriptions automatically promote the weekly window to the primary view, hide unavailable `5h` pills, and track weekly quotas cleanly (`GPT·W` / `GEM·W` / `3P·W`). | Read-only display of available Codex reset credits and exact expiration timestamps in a lightweight popover. |

### Multi-Source Floating Orb (`100 × 100`)

<div align="center">
<img src="docs/images/quota-orb.png" alt="QuotaPulse v0.2.1 multi-source floating orbs" width="520" />
</div>

Tracks your active tray source (`GPT`, `GPT·W`, `GEM`, `GEM·W`, `3P`, `3P·W`, `ARGON`), shows a corner badge (reset credits or secondary window), and expands smoothly on hover.

### Live Windows System Tray & Taskbar Popup

| Dual 5h + Weekly Mode (Codex Plus + Gemini Pro, Tray Tracking Gemini `5h` `93%`) | Mixed-Tier Mode (`Codex Plus` 5h/Weekly + `Gemini Ultra` Weekly-Only, Tray `74%`) |
| :---: | :---: |
| <img src="docs/images/quota-tray.png" alt="QuotaPulse live Windows 11 system tray icon (93%) and anchored Chinese dual-service popup preview" width="320" /> | <img src="docs/images/quota-tray-mixed.png" alt="QuotaPulse live Windows 11 system tray icon and English mixed-tier Codex Plus plus Gemini Ultra popup preview" width="320" /> |
| Renders the active pool's remaining percentage (`93%`) directly on the Windows 11 taskbar tray icon (`32 × 32`) and pops up the overview card right above it on click. | Automatically adapts when one provider has dual `5h` + `Weekly` windows (`Codex Plus`) and the other uses a weekly-only tier (`Gemini Ultra`). |

### Health State Legend

| State | Condition | Visual Cue |
| --- | --- | --- |
| **Healthy** | `>= 50%` remaining | Cool blue-mint aurora glow & blue progress bar |
| **Caution** | `10%–49%` remaining | Warm amber-gold aurora glow & amber progress bar |
| **Critical** | `< 10%` remaining | Coral-orange aurora glow & red-orange progress bar |
| **Stale / Signed out / Unavailable** | Refresh failed, expired (> 30 min), or local login missing | Honest inline status card with quick refresh & **Open Antigravity** action |

## How It Works

QuotaPulse reads existing local login states on your Windows PC and sends read-only HTTPS quota requests:

| Provider | Local Source | Polling Cadence | Behavior & Fallback |
| --- | --- | --- | --- |
| **Codex (GPT)** | `%CODEX_HOME%\auth.json` or `%USERPROFILE%\.codex\auth.json` | Every **10s** | Read-only HTTPS requests to ChatGPT usage & reset-credits endpoints. |
| **Antigravity** (`Gemini Models`, `Claude & GPT`, `Gemini 4 Argon`) | Silent pre-flight check (`AGY_CLI_CDE_AUTH_ACTION=check`) + `agy.exe --log-file %TEMP%\quotapulse-agy-poll.log --output-format json --print-timeout 15s -p "/usage"` (`AGY_CLI_DISABLE_AUTO_UPDATE=true`, `AGY_CLI_NONINTERACTIVE_HEADLESS=1`); supports one-click in-app **Sign in** (`AGY_CLI_CDE_AUTH_ACTION=login`) | Every **60s** (or immediately on manual refresh) | Auto-detected in `%USERPROFILE%\.gemini\bin\agy.exe`, standard Antigravity install folders, `PATH`, or `ANTIGRAVITY_CLI_PATH`. Signed-out polls stop silently without opening browser tabs; clicking **Sign in** completes browser loopback OAuth via `agy.exe` without launching Antigravity App or VS Code. Falls back to strictly read-only (`SQLITE_OPEN_READ_ONLY`) reads of `%APPDATA%\Antigravity\User\globalStorage\state.vscdb` (or `Antigravity IDE` / `%USERPROFILE%\.gemini\oauth_creds.json`, customizable via `ANTIGRAVITY_AUTH_PATH`). |

> Browser preview (`npm run dev`) uses mock dual-service data. Real quota reading requires the Windows Tauri desktop app and active local logins.

## Windows Tray & Controls

QuotaPulse starts hidden in the Windows system tray:

- **Left-click tray icon**: Opens or hides the taskbar-anchored overview card (click again or click outside to dismiss).
- **Right-click tray icon**:
  - **Floating widget / 桌面悬浮窗** — Show or hide the draggable `100 × 100` floating orb.
  - **Refresh now / 立即刷新** — Trigger an immediate parallel refresh of enabled services.
  - **Services / 显示服务** — Toggle **Codex (GPT)** and **Antigravity (Gemini)** independently (at least one remains active).
  - **Tray display / 托盘显示额度** — Switch the taskbar icon between available `5h` and `Weekly` quota pools.
  - **Keyboard screen (CMK75) / 键盘小屏 (CMK75)** — Toggle **Auto-sync to CMK75 / 自动同步到小屏** (on by default), toggle **Low-frequency mode / 低频省心模式** (on by default), trigger **Push now / 立即推送**, or select target **Layer 1–5 / 图层 1–5** (default **Layer 5**).
  - **Check for updates / 检查更新**, **Unlock widget / 解锁穿透**, **Switch Language / 切换语言**, **Start at login / 开机自启**, **Quit / 退出**.

> **Taskbar visibility tip**: Windows controls which third-party icons stay visible. If QuotaPulse only appears inside the overflow chevron (`^`), open **Settings → Personalization → Taskbar → Other system tray icons** and turn on **QuotaPulse**.

## FL-ESPORTS CMK75 Keyboard LCD Sync

<div align="center">
<img src="docs/images/cmk75-screen.png" alt="QuotaPulse CMK75 240x135 keyboard LCD render preview across Codex, Gemini, Claude & GPT, and Argon" width="88%" />
</div>

This edition adds native Windows USB HID screen synchronization for the **FL-ESPORTS CMK75** (`VID 0x3151`, `PID 0x4015`, `UsagePage 0xFFFF`, `Usage 0x0002`, verified `DeviceID 3411`):

- **Wired USB connection**: Uses the CMK75 wired vendor HID upload protocol (`0xA5` handshake + 1158 `0x25` RGB565 column-major packets) and checks HID availability before rendering so unplugged/wireless sessions incur minimal overhead.
- **Follows your active tray source & language**: Displays the currently selected tray quota pool (`CODEX`, `GEMINI`, `CLAUDE/GPT`, or `ARGON`, `5H` or `WK`), health status badge, big percentage, local absolute reset time, secondary window, and bottom progress bar in Chinese or English.
- **Flash-wear protection**:
  - **Low-frequency mode (default)**: Pushes immediately on layer/source/tier/status/language changes or `>= 5%` movement; small drifts or reset-label transitions refresh at most every **30 minutes** (showing local reset clock keeps the screen accurate without frequent writes).
  - **Real-time mode**: Pushes immediately on core data changes; reset-label-only transitions throttle adaptively (`60s` when `<= 10m` left, `120s` under `60m`, `300s` otherwise).
  - **Failure backoff**: Automatic retries wait `60s` after a disconnect or contention error; **Push now / 立即推送** forces an immediate one-shot sync even if auto-sync is turned off.
- **Driver contention guard**: If F.L Driver's `rhythm_service.exe` holds the HID interface concurrently in music/screen-sync LED mode (`LedMode 20–22`), QuotaPulse skips the upload cleanly instead of risking a corrupted frame.
- **Diagnostics & standalone script**: The latest single-line push result is written to `%TEMP%\quotapulse-cmk75.log`. You can also test rendering or manual pushes independently with `scripts/cmk75-screen-test.ps1` (`-PreviewOnly` by default, or `-Push -Layer 5`).

## Download & Upgrade (Windows)

Download the CMK75 edition installers from GitHub Releases:

- **CMK75 releases (`cmk75-v*` Pre-releases)**: https://github.com/ChengruWu/QuotaPulse/releases
- **Standard edition (without CMK75 sync)**: https://github.com/ChengruWu/QuotaPulse/releases/latest
- **Recommended installers**:
  - NSIS installer: `QuotaPulse_0.2.1_x64-setup.exe` (default for automatic updates)
  - MSI package: `QuotaPulse_0.2.1_x64_en-US.msi`
- **Mutually exclusive install & isolated updates**: The CMK75 edition shares the `app.quotafloat.desktop` identifier and `%APPDATA%\app.quotafloat.desktop\preferences.json` with standard QuotaPulse so switching editions preserves your settings. Auto-updates are strictly separated: this edition checks `releases/download/cmk75-latest/latest.json` and never cross-updates with `main`.

> **SmartScreen note**: Release installers are not signed with a Windows Authenticode certificate and may trigger Windows SmartScreen warnings on first launch. Tauri auto-updater packages include cryptographic update signatures (`.sig` / `latest.json`) to verify update integrity.

## Privacy & Security

QuotaPulse is local-first and read-only:

- Reads local Codex and Antigravity login states only to fetch usage windows.
- Sends Codex requests only to ChatGPT quota endpoints and Antigravity requests only to Google Cloud Code quota endpoints (or through local `agy.exe`).
- Stores only UI preferences (`preferences.json` and `.json.bak`) in `%APPDATA%\app.quotafloat.desktop\`.
- Never copies or persists tokens, account IDs, prompts, chat history, raw quota responses, or local auth paths.
- Contains zero telemetry, analytics, crash reporting, or third-party tracking.

See [PRIVACY.md](PRIVACY.md), [SECURITY.md](SECURITY.md), and [docs/KNOWN-LIMITATIONS.md](docs/KNOWN-LIMITATIONS.md) for full details.

## Development & Release

### Requirements

- **OS**: Windows 10 / 11 (x64)
- **Node.js**: 20+
- **Rust**: Stable MSVC toolchain + Microsoft C++ Build Tools

### Local Commands

```powershell
npm install
npm run dev
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
npm run tauri dev
```

### CI & Release

GitHub Actions workflows are configured exclusively for Windows builds:

- **CI** on push / PR: runs frontend tests (`npm test`), Rust tests (`cargo test`), web build (`npm run build`), dependency audit, and Windows Tauri bundle verification.
- **`cmk75-v*` tags**: builds signed Windows updater artifacts (`NSIS`, `MSI`, `.sig`, `latest.json`), publishes them as a GitHub **Pre-release** (`QuotaPulse CMK75 v<version>`) so `main`'s `/releases/latest` is untouched, and syncs `latest.json` to the rolling `cmk75-latest` updater channel.
- **Syncing core updates**: merge shared updates from `main` into `cmk75` (`git merge main`); do not merge `cmk75` back into `main`.

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## Acknowledgements

QuotaPulse originally started as a fork of [change-42-yhmm/quota-float](https://github.com/change-42-yhmm/quota-float) (MIT License), and has since evolved independently into a Windows-only multi-service monitor for Codex (GPT) and Antigravity (Gemini, Claude & GPT, Gemini 4 Argon). Many thanks to the original author and contributors for the foundational architecture and visual direction.

## Feedback & License

- **Feedback**: Open bugs, compatibility reports, or feature requests on [GitHub Issues](https://github.com/ChengruWu/QuotaPulse/issues) (please redact tokens, account IDs, raw logs, and personal paths).
- **License**: [MIT](LICENSE)
