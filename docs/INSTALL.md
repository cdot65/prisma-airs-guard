# Installation & Setup Guide

This guide covers installing, configuring, verifying, upgrading, and troubleshooting **Prisma AIRS Prompt Guard** (`@cdot65/prisma-airs-guard`) for Google Antigravity (Desktop App 2.0, `agy` CLI, and Antigravity IDE).

---

## 1. Prerequisites & Supported Platforms

- **Node.js ≥ 18** (used only by the `prisma-airs-guard` installer CLI; the Antigravity hook itself executes the native compiled Rust binary `airs-hook` with zero runtime dependencies).
- A **Palo Alto Networks Prisma AIRS** runtime scan API key (`x-pan-token`) and the **name** of an active AIRS security profile (always use the profile name, never its UUID, so scans resolve to the latest revision).

### Prebuilt Binary Targets

| OS & Architecture | npm Platform Key | Rust Target | Binary |
| :--- | :--- | :--- | :--- |
| Apple Silicon macOS | `darwin-arm64` | `aarch64-apple-darwin` | `airs-hook` |
| Intel Linux (x86\_64) | `linux-x64` | `x86_64-unknown-linux-musl` | `airs-hook` |
| Intel Windows (x86\_64) | `win32-x64` | `x86_64-pc-windows-msvc` | `airs-hook.exe` |

*(For other architectures such as Intel macOS or ARM64 Linux, see [Building from Source](#7-building-from-source).)*

---

## 2. Install the Plugin

### Global Install (All Workspaces — Recommended)

Install the npm package globally (npm automatically fetches only your OS/CPU's prebuilt binary via `optionalDependencies`), then deploy the plugin bundle into Antigravity's global plugins directory:

```bash
npm install -g @cdot65/prisma-airs-guard
prisma-airs-guard install
```

This installs the plugin to:
- **macOS / Linux:** `~/.gemini/config/plugins/prisma-airs-guard/`
- **Windows:** `%USERPROFILE%\.gemini\config\plugins\prisma-airs-guard\`

On Windows, `prisma-airs-guard install` automatically sets `hooks.json` to `.\bin\airs-hook.exe` so Antigravity's `cmd /c` hook runner executes it cleanly.

### Workspace-Scoped Install (Single Repository)

To install into a specific project's `.agents/plugins/` directory instead of globally:

```bash
prisma-airs-guard install --workspace /path/to/your-repo
```

---

## 3. Configure Credentials & Profile

Antigravity Desktop App and IDE do not always inherit shell exports from `~/.zshrc` or `~/.bashrc`. Using `prisma-airs-guard init` writes a GUI-safe `config.json` (mode `0600` on macOS/Linux) that works identically across Desktop App, IDE, and `agy` CLI.

### macOS / Linux

```bash
export PANW_AI_SEC_API_KEY="<your-airs-api-key>"
prisma-airs-guard init \
  --profile "<your-profile-name>" \
  --region us \
  --fail-mode closed
```

### Windows (PowerShell)

```powershell
$env:PANW_AI_SEC_API_KEY = "<your-airs-api-key>"
prisma-airs-guard init `
  --profile "<your-profile-name>" `
  --region us `
  --fail-mode closed
```

### Config File Path & Precedence

`airs-hook` resolves settings in the following order (highest precedence first):

1. **Environment variables** (overrides config file for CI, containers, or per-shell testing)
2. **`AIRS_HOOK_CONFIG`** (if set to an explicit JSON file path)
3. **`$PLUGIN_DATA/config.json`** (when provided by Antigravity and present)
4. **Default fallback config path:**
   - **macOS / Linux:** `~/.gemini/config/plugin-data/prisma-airs-guard/config.json`
   - **Windows:** `%USERPROFILE%\.gemini\config\plugin-data\prisma-airs-guard\config.json`

### Environment Variables & JSON Fields

| Environment Variable | `config.json` Key | Default | Description |
| :--- | :--- | :--- | :--- |
| `PANW_AI_SEC_API_KEY` | `apiKey` | — | Prisma AIRS scan API key (`x-pan-token`) |
| `PANW_AI_SEC_PROFILE` | `profileName` | — | Security profile **name** (never UUID) |
| `PANW_AI_SEC_REGION` | `region` | `us` | `us`, `eu`, `in`, or `sg` |
| `PANW_AI_SEC_URL` | `endpoint` | — | Custom HTTPS AIRS base URL (overrides region) |
| `AIRS_FAIL_MODE` | `failMode` | `closed` | `closed` blocks on scan errors/timeouts; `open` allows |
| `AIRS_HTTP_TIMEOUT_MS` | `httpTimeoutMs` | `8000` | Inline scan timeout (`500`–`12000` ms; stays inside 15s hook limit) |
| `AIRS_SHOW_ALERTS` | `showAlerts` | `false` | Show non-blocking inline markdown notice on alert-only findings |
| `AIRS_LOG_PROMPTS` | `logPrompts` | `false` | Opt in to recording raw prompt text in `audit.jsonl` |

### Regional Endpoints

| Region | Base URL |
| :--- | :--- |
| `us` | `https://service.api.aisecurity.paloaltonetworks.com` |
| `eu` | `https://service-de.api.aisecurity.paloaltonetworks.com` |
| `in` | `https://service-in.api.aisecurity.paloaltonetworks.com` |
| `sg` | `https://service-sg.api.aisecurity.paloaltonetworks.com` |

---

## 4. Verify & Enable in Antigravity

### 1. Run Diagnostics

```bash
prisma-airs-guard status
prisma-airs-guard doctor
```

`doctor` loads your resolved config and sends a single benign probe prompt to Prisma AIRS. Confirm you see:

```text
live scan   : OK (240 ms) — action=allow, category=benign, scan_id=...
```

### 2. Enable the Plugin

The plugin ships with `"disabled": true` in `plugin.json` so a fail-closed hook never locks you out of Antigravity before you complete `init`.

1. Open **Customizations → Plugins → Prisma AIRS Prompt Guard** in Antigravity (or run `agy plugin enable prisma-airs-guard` in the CLI).
2. Toggle the plugin **On** (takes effect immediately; no restart needed).
3. Send a normal prompt (should succeed) and a prompt matching a blocked rule in your AIRS profile (should halt immediately before reaching Gemini and display the detected categories and `scan_id`).

---

## 5. Audit Logs

Every scanned turn (`invocationNum === 0`) appends a single JSONL record to `audit.jsonl` alongside `config.json`:

- **macOS / Linux:** `~/.gemini/config/plugin-data/prisma-airs-guard/audit.jsonl`
- **Windows:** `%USERPROFILE%\.gemini\config\plugin-data\prisma-airs-guard\audit.jsonl`

Recorded fields: `timestampMs`, `conversationId` (also sent to AIRS as `tr_id` and `session_id`), `profileName`, `action`, `category`, `scanId`, `detectedCategories`, `decision`, `latencyMs`, and `error` (when applicable). Raw prompts are **omitted by default**.

---

## 6. Upgrade & Uninstall

### Upgrade

```bash
npm install -g @cdot65/prisma-airs-guard@latest
prisma-airs-guard install
```

Re-running `prisma-airs-guard install` updates the binary and plugin files while preserving your `config.json`, `audit.jsonl`, and Antigravity enabled/disabled state.

### Uninstall

```bash
prisma-airs-guard uninstall
npm uninstall -g @cdot65/prisma-airs-guard
```

*(Your `config.json` and `audit.jsonl` in `plugin-data/prisma-airs-guard/` are kept unless you delete that directory manually.)*

---

## 7. Building from Source

Requires Rust ≥ 1.89 (`rustup` or Homebrew):

```bash
git clone https://github.com/cdot65/prisma-airs-guard.git
cd prisma-airs-guard
cargo build --release
mkdir -p bin
cp target/release/airs-hook bin/airs-hook   # target\release\airs-hook.exe on Windows
```

Copy `plugin.json`, `hooks.json`, `skills/`, and `bin/airs-hook` into `~/.gemini/config/plugins/prisma-airs-guard/`, then run `./bin/airs-hook --init --profile "<name>"` and `./bin/airs-hook --doctor`.

---

## 8. Troubleshooting

- **`Prompt blocked (Prisma AIRS fail-closed): PANW_AI_SEC_API_KEY is not configured`**
  Run `prisma-airs-guard init --profile "<name>"` so the GUI app can read `config.json` without relying on shell env exports.
- **`platform package @cdot65/prisma-airs-guard-... is not installed`**
  Reinstall without `--omit=optional` / `--no-optional`: `npm install -g @cdot65/prisma-airs-guard`.
- **Blocked unexpectedly during a network outage**
  Temporarily switch to fail-open (`prisma-airs-guard init --profile "<name>" --fail-mode open`) or toggle the plugin off in Antigravity Customizations.
- **Need to inspect hook latency or verdicts**
  Check `audit.jsonl` or run `prisma-airs-guard doctor`.
