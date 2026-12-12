// Platform binary resolver for @cdot65/prisma-airs-guard.
// Follows the @cdot65/prisma-airs-cli single-package optionalDependencies pattern:
// each platform publishes `@cdot65/prisma-airs-guard@<version>-<platform>` with
// `vendor/<rust-target>/<binary>`, aliased in optionalDependencies as
// `@cdot65/prisma-airs-guard-<platform>`. No postinstall scripts, no downloads.

import { existsSync } from "node:fs";
import path from "node:path";

export const PACKAGE = "@cdot65/prisma-airs-guard";

export const TARGETS = Object.freeze({
  "darwin-arm64": Object.freeze({
    rustTarget: "aarch64-apple-darwin",
    binaryName: "airs-hook",
    hookCommand: "./bin/airs-hook",
  }),
  "linux-x64": Object.freeze({
    rustTarget: "x86_64-unknown-linux-musl",
    binaryName: "airs-hook",
    hookCommand: "./bin/airs-hook",
  }),
  "win32-x64": Object.freeze({
    rustTarget: "x86_64-pc-windows-msvc",
    binaryName: "airs-hook.exe",
    hookCommand: ".\\bin\\airs-hook.exe",
  }),
});

export class LaunchError extends Error {
  constructor(message) {
    super(message);
    this.name = "LaunchError";
    this.exitCode = 1;
  }
}

export function platformKey(platform, arch) {
  return `${platform}-${arch}`;
}

export function platformPackage(key) {
  return `${PACKAGE}-${key}`;
}

export function getTargetSpec(platform = process.platform, arch = process.arch) {
  const key = platformKey(platform, arch);
  const spec = TARGETS[key];
  if (!spec) {
    throw new LaunchError(unsupportedMessage(platform, arch));
  }
  return { key, ...spec };
}

export function unsupportedMessage(platform, arch) {
  return [
    `prisma-airs-guard: no prebuilt binary for ${platformKey(platform, arch)}; ${PACKAGE} ships Apple Silicon macOS (darwin-arm64), Intel Linux (linux-x64), and Intel Windows (win32-x64).`,
    "Build from source instead: cargo build --release",
  ].join("\n");
}

export function missingMessage(key) {
  return [
    `prisma-airs-guard: platform package ${platformPackage(key)} is not installed.`,
    "npm installs it as an optional dependency (skipped with --omit=optional or on a platform mismatch).",
    `Reinstall: npm install -g ${PACKAGE}`,
  ].join("\n");
}

/**
 * Locate the prebuilt `airs-hook` binary for this platform:
 * 1. Resolve `vendor/<rustTarget>/<binaryName>` inside `@cdot65/prisma-airs-guard-<platform>` (npm install).
 * 2. Fall back to `<pkgRoot>/vendor/<rustTarget>/<binaryName>` (local dev tarball).
 */
export function findBinary({
  platform = process.platform,
  arch = process.arch,
  resolve,
  pkgRoot,
}) {
  const { key, rustTarget, binaryName } = getTargetSpec(platform, arch);

  try {
    const manifest = resolve(`${platformPackage(key)}/package.json`);
    const binary = path.join(path.dirname(manifest), "vendor", rustTarget, binaryName);
    if (existsSync(binary)) {
      return binary;
    }
  } catch {
    // Fall through to local vendored fallback (for single-tarball dev testing).
  }

  if (pkgRoot) {
    const localBinary = path.join(pkgRoot, "vendor", rustTarget, binaryName);
    if (existsSync(localBinary)) {
      return localBinary;
    }
  }

  throw new LaunchError(missingMessage(key));
}
