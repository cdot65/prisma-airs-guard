---
name: setup
description: Configure and verify the Prisma AIRS Prompt Guard Antigravity plugin (`airs-hook`), including writing GUI-safe credentials and running a live `--doctor` diagnostic check.
---

# Prisma AIRS Prompt Guard Setup

Use this skill when the user wants to configure their Prisma AIRS profile/API key for `prisma-airs-guard`, run a diagnostic check, or inspect recent audit logs.

## 1. Initialize GUI-Safe Config

Write `$PLUGIN_DATA/config.json` (mode `0600`) so Antigravity Desktop App, IDE, and `agy` CLI all share the same configuration without relying on shell exports:

```bash
export PANW_AI_SEC_API_KEY="<your-airs-api-key>"
./bin/airs-hook --init --profile "<your-profile-name>" --region us --fail-mode closed
```

Always use the security profile **name** (never UUID) so scans resolve to the latest published revision.

## 2. Run Diagnostic Check

```bash
./bin/airs-hook --doctor
```

Confirm `live scan : OK` and note the returned `action`, `category`, and `scan_id`.

## 3. Inspect Audit Logs

Audit entries are written as JSONL (with raw prompts omitted by default) to `$PLUGIN_DATA/audit.jsonl` (or `~/.gemini/config/plugin-data/prisma-airs-guard/audit.jsonl`).
