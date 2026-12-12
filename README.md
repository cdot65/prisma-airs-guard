# Prisma AIRS Prompt Guard (`@cdot65/prisma-airs-guard`)

Zero-dependency Rust **Google Antigravity** `PreInvocation` hook plugin backed by [`scm-sdk`](https://crates.io/crates/scm-sdk). Inspects user prompts with Palo Alto Networks **Prisma AIRS** before model invocation and blocks or allows based on the AIRS verdict.

- **Prebuilt binaries:** Apple Silicon macOS (`darwin-arm64`), Intel Linux (`linux-x64`), Intel Windows (`win32-x64`)
- **Fast path:** ~3 ms bypass on tool-loop calls (`invocationNum > 0`) — zero Node/Python runtime needed when the hook runs
- **Safe by default:** Ships disabled until configured, then runs **fail-closed**

## Quick Install

```bash
npm install -g @cdot65/prisma-airs-guard
prisma-airs-guard install
```

## Environment & Profile Setup

**macOS / Linux:**

```bash
export PANW_AI_SEC_API_KEY="<your-airs-api-key>"
prisma-airs-guard init --profile "<your-profile-name>" --region us --fail-mode closed
prisma-airs-guard doctor
```

**Windows (PowerShell):**

```powershell
$env:PANW_AI_SEC_API_KEY = "<your-airs-api-key>"
prisma-airs-guard init --profile "<your-profile-name>" --region us --fail-mode closed
prisma-airs-guard doctor
```

Then enable **Prisma AIRS Prompt Guard** in Antigravity **Customizations** (takes effect live — no restart needed).

### Common Environment Overrides

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `PANW_AI_SEC_API_KEY` | — | Prisma AIRS scan API key (`x-pan-token`) |
| `PANW_AI_SEC_PROFILE` | — | Security profile **name** (never UUID) |
| `PANW_AI_SEC_REGION` | `us` | `us`, `eu`, `in`, or `sg` |
| `PANW_AI_SEC_URL` | — | Custom HTTPS AIRS base URL (overrides region) |
| `AIRS_FAIL_MODE` | `closed` | `closed` (block on error) or `open` (allow on error) |
| `AIRS_HTTP_TIMEOUT_MS` | `8000` | Inline scan timeout (`500`–`12000` ms) |

See **[docs/INSTALL.md](docs/INSTALL.md)** for full installation details, workspace installs, config file locations, audit logging, troubleshooting, and building from source.
