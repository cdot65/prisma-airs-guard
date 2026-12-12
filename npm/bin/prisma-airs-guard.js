#!/usr/bin/env node
// Remote-user installer & helper CLI for the `prisma-airs-guard` Antigravity plugin.
// Installs plugin.json, hooks.json, skills/, and the prebuilt native Rust `airs-hook`
// binary into ~/.gemini/config/plugins/prisma-airs-guard/ (or a workspace .agents/plugins/).

import { spawnSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { LaunchError, findBinary, getTargetSpec } from "../lib/platform.js";

const ENTRY_URL = import.meta.url;
const PKG_ROOT = path.resolve(path.dirname(fileURLToPath(ENTRY_URL)), "..");
const PLUGIN_NAME = "prisma-airs-guard";
const require = createRequire(ENTRY_URL);

function resolveBinary() {
  return findBinary({
    platform: process.platform,
    arch: process.arch,
    resolve: (specifier) => require.resolve(specifier),
    pkgRoot: PKG_ROOT,
  });
}

function installedBinaryName() {
  return process.platform === "win32" ? "airs-hook.exe" : "airs-hook";
}

function packageVersion() {
  try {
    const pkg = JSON.parse(readFileSync(path.join(PKG_ROOT, "package.json"), "utf8"));
    return pkg.version || "0.0.0";
  } catch {
    return "0.0.0";
  }
}

function defaultInstallDir() {
  return path.join(os.homedir(), ".gemini", "config", "plugins", PLUGIN_NAME);
}

function defaultPluginDataDir() {
  return path.join(os.homedir(), ".gemini", "config", "plugin-data", PLUGIN_NAME);
}

function parseTargetDir(args) {
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--dir" && args[i + 1]) {
      return path.resolve(args[i + 1]);
    }
    if (args[i] === "--workspace" && args[i + 1]) {
      return path.join(path.resolve(args[i + 1]), ".agents", "plugins", PLUGIN_NAME);
    }
  }
  return defaultInstallDir();
}

function cmdInstall(args) {
  const destDir = parseTargetDir(args);
  const pluginSrc = path.join(PKG_ROOT, "plugin");
  const { binaryName, hookCommand } = getTargetSpec();
  const binarySrc = resolveBinary();
  const binDestDir = path.join(destDir, "bin");
  const binaryDest = path.join(binDestDir, binaryName);

  mkdirSync(binDestDir, { recursive: true });
  cpSync(pluginSrc, destDir, { recursive: true, force: true });
  cpSync(binarySrc, binaryDest, { force: true });

  if (process.platform !== "win32") {
    chmodSync(binaryDest, 0o755);
  }

  // Ensure hooks.json command matches host shell (sh -c on Unix vs cmd /c on Windows).
  const hooksPath = path.join(destDir, "hooks.json");
  const hooksJson = JSON.parse(readFileSync(hooksPath, "utf8"));
  if (hooksJson["prisma-airs-prompt-guard"]?.PreInvocation?.[0]) {
    hooksJson["prisma-airs-prompt-guard"].PreInvocation[0].command = hookCommand;
    writeFileSync(hooksPath, `${JSON.stringify(hooksJson, null, 2)}\n`);
  }

  console.log(`Installed ${PLUGIN_NAME} Antigravity plugin to:\n  ${destDir}`);
  console.log(`Native hook binary:\n  ${binaryDest}`);
  console.log("");
  console.log("Next steps:");
  console.log("  1. Configure credentials & profile (writes config.json):");
  if (process.platform === "win32") {
    console.log('       $env:PANW_AI_SEC_API_KEY="<your-airs-api-key>"');
  } else {
    console.log('       export PANW_AI_SEC_API_KEY="<your-airs-api-key>"');
  }
  console.log('       prisma-airs-guard init --profile "<your-profile-name>" --region us');
  console.log("  2. Verify connectivity:");
  console.log("       prisma-airs-guard doctor");
  console.log(
    "  3. Enable the plugin in Antigravity Customizations (ships disabled so fail-closed mode never locks you out before step 1)."
  );
}

function cmdUninstall(args) {
  const destDir = parseTargetDir(args);
  if (!existsSync(destDir)) {
    console.log(`Plugin is not installed at ${destDir}`);
    return;
  }
  rmSync(destDir, { recursive: true, force: true });
  console.log(`Removed ${PLUGIN_NAME} from ${destDir}`);
}

function cmdStatus(args) {
  const destDir = parseTargetDir(args);
  const binPath = path.join(destDir, "bin", installedBinaryName());
  const cfgPath = path.join(defaultPluginDataDir(), "config.json");
  console.log(`Plugin dir : ${destDir} (${existsSync(destDir) ? "installed" : "not installed"})`);
  console.log(`Hook binary: ${binPath} (${existsSync(binPath) ? "present" : "missing"})`);
  console.log(`Config file: ${cfgPath} (${existsSync(cfgPath) ? "present" : "not configured"})`);
  if (existsSync(binPath)) {
    const ver = spawnSync(binPath, ["--version"], { encoding: "utf8" });
    if (ver.status === 0) {
      console.log(`Version    : ${ver.stdout.trim()}`);
    }
  }
}

function forwardToHook(flag, restArgs) {
  const destDir = defaultInstallDir();
  const installedBin = path.join(destDir, "bin", installedBinaryName());
  const binary = existsSync(installedBin) ? installedBin : resolveBinary();
  const env = {
    ...process.env,
    PLUGIN_DATA: process.env.PLUGIN_DATA || defaultPluginDataDir(),
  };
  const res = spawnSync(binary, [flag, ...restArgs], { stdio: "inherit", env });
  process.exit(res.status ?? 1);
}

function printHelp() {
  console.log(`prisma-airs-guard ${packageVersion()} — installer & helper for the Prisma AIRS Antigravity plugin

Usage:
  prisma-airs-guard install [--workspace <repo> | --dir <path>]
  prisma-airs-guard init --profile <NAME> [--region us|eu|in|sg] [--fail-mode closed|open]
  prisma-airs-guard doctor
  prisma-airs-guard status
  prisma-airs-guard uninstall [--workspace <repo> | --dir <path>]
  prisma-airs-guard --version
`);
}

const [cmd, ...rest] = process.argv.slice(2);
try {
  switch (cmd) {
    case "install":
      cmdInstall(rest);
      break;
    case "uninstall":
      cmdUninstall(rest);
      break;
    case "status":
      cmdStatus(rest);
      break;
    case "init":
      forwardToHook("--init", rest);
      break;
    case "doctor":
      forwardToHook("--doctor", rest);
      break;
    case "-V":
    case "--version":
      console.log(`prisma-airs-guard ${packageVersion()}`);
      break;
    case "-h":
    case "--help":
    case undefined:
      printHelp();
      break;
    default:
      console.error(`Unknown command: ${cmd}`);
      printHelp();
      process.exit(2);
  }
} catch (err) {
  if (err instanceof LaunchError) {
    console.error(err.message);
    process.exit(err.exitCode);
  }
  console.error(`prisma-airs-guard: ${err.message}`);
  process.exit(1);
}
