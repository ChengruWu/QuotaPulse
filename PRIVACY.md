# Privacy

QuotaPulse is designed to be Windows-local, read-only, and minimal.

## What It Reads

- **Codex Desktop login state**: Reads `%CODEX_HOME%\auth.json` or `%USERPROFILE%\.codex\auth.json` (max 256 KB) solely to query Codex quota. The account identifier may be read from the auth file or JWT payload only to populate the required request header.
- **Antigravity quota state**: Runs a silent non-interactive pre-flight check (`AGY_CLI_CDE_AUTH_ACTION=check`, `AGY_CLI_DISABLE_AUTO_UPDATE=true`, `AGY_CLI_NONINTERACTIVE_HEADLESS=1`) on the local official Antigravity CLI (`%USERPROFILE%\.gemini\bin\agy.exe` or `PATH` / `ANTIGRAVITY_CLI_PATH`) so signed-out polling never triggers browser tabs, then invokes `--log-file %TEMP%\quotapulse-agy-poll.log --output-format json --print-timeout 15s -p "/usage"` when authenticated. When the user clicks **Sign in** in QuotaPulse, it invokes official `agy.exe` with `AGY_CLI_CDE_AUTH_ACTION=login` so the official CLI manages OAuth loopback sign-in directly in its keyring without QuotaPulse handling client secrets or tokens. If `agy.exe` is unavailable, falls back to opening local `%APPDATA%\Antigravity\User\globalStorage\state.vscdb` (or `Antigravity IDE` / `%USERPROFILE%\.gemini\oauth_creds.json` / `ANTIGRAVITY_AUTH_PATH`) strictly in read-only mode (`SQLITE_OPEN_READ_ONLY`) solely to extract the active Google OAuth access token for quota queries.
- **Local FL-ESPORTS CMK75 USB HID state (CMK75 edition)**: Enumerates local Windows HID interfaces solely to find a wired FL-ESPORTS CMK75 (`VID 0x3151`, `PID 0x4015`, `UsagePage 0xFFFF`, `Usage 0x0002`), verifies `DeviceID 3411` (`0x8F`), checks whether `rhythm_service.exe` is running and queries keyboard LED mode (`0x87`) to avoid HID bus contention, and writes rendered `240 × 135` RGB565 quota cards directly to the keyboard LCD over local USB HID (`0xA5` / `0x25`). No hardware identifiers or screen data are ever sent over the network.

## What It Stores

QuotaPulse stores only UI preferences in `%APPDATA%\app.quotafloat.desktop\preferences.json` (with a `.json.bak` atomic backup):

- locked (click-through) state
- always-on-top state
- language (`zh-CN` or `en`)
- selected tray quota source (`codex`, `codex_weekly`, `gemini`, `gemini_weekly`, `antigravity_3p`, `antigravity_3p_weekly`, or `gemini_argon_weekly`)
- service visibility toggles (`showCodex` and `showAntigravity`, at least one always enabled)
- CMK75 keyboard screen settings (`cmk75Enabled`, `cmk75Layer` `1`–`5`, and `cmk75SyncMode` `"low"` or `"realtime"`)
- legacy rotation/pin fields for backward compatibility with Quota Float v0.1.x

It never copies or persists Codex tokens, Google OAuth tokens, refresh tokens, account IDs, raw quota responses, prompts, chat history, or local auth paths.

## What It Sends

The app only calls these quota-related HTTPS endpoints directly from the local Windows desktop process (plus the isolated `cmk75-latest` GitHub Releases channel when checking for signed CMK75 edition updates):

- `https://chatgpt.com/backend-api/wham/usage`
- `https://chatgpt.com/backend-api/wham/rate-limit-reset-credits`
- `https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist`
- `https://daily-cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary`
- `https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist` (fallback)
- `https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary` (fallback)

No telemetry, analytics, crash reporting, or third-party tracking is included.

## Logging

Logs are intentionally generic. They never include tokens, account IDs, raw backend responses, request headers, local auth paths, or personal file paths. In the CMK75 edition, `%TEMP%\quotapulse-cmk75.log` is overwritten with a single generic status line for the most recent LCD push (timestamp, layer, source badge, percentage, compact reset text, or error reason).

## Accuracy Boundary

QuotaPulse displays quota windows returned directly by the Codex and Antigravity quota services. It does not estimate quota from local token usage and never fabricates percentages when a response is unavailable or changes shape.
