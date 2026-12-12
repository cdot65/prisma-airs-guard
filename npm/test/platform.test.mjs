import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  LaunchError,
  findBinary,
  getTargetSpec,
  platformKey,
  platformPackage,
} from "../lib/platform.js";

test("platformKey and platformPackage format expected alias names", () => {
  assert.equal(platformKey("darwin", "arm64"), "darwin-arm64");
  assert.equal(
    platformPackage("darwin-arm64"),
    "@cdot65/prisma-airs-guard-darwin-arm64"
  );
  assert.equal(
    platformPackage("linux-x64"),
    "@cdot65/prisma-airs-guard-linux-x64"
  );
  assert.equal(
    platformPackage("win32-x64"),
    "@cdot65/prisma-airs-guard-win32-x64"
  );
});

test("getTargetSpec returns expected binaries and hook commands for all 3 platforms", () => {
  assert.deepEqual(getTargetSpec("darwin", "arm64"), {
    key: "darwin-arm64",
    rustTarget: "aarch64-apple-darwin",
    binaryName: "airs-hook",
    hookCommand: "./bin/airs-hook",
  });
  assert.deepEqual(getTargetSpec("linux", "x64"), {
    key: "linux-x64",
    rustTarget: "x86_64-unknown-linux-musl",
    binaryName: "airs-hook",
    hookCommand: "./bin/airs-hook",
  });
  assert.deepEqual(getTargetSpec("win32", "x64"), {
    key: "win32-x64",
    rustTarget: "x86_64-pc-windows-msvc",
    binaryName: "airs-hook.exe",
    hookCommand: ".\\bin\\airs-hook.exe",
  });
});

test("findBinary resolves prebuilt binary from optionalDependency package (macOS & Windows)", () => {
  const tmp = mkdtempSync(path.join(os.tmpdir(), "airs-guard-test-"));
  try {
    // macOS arm64
    const macDir = path.join(tmp, "mac-pkg");
    const macBinDir = path.join(macDir, "vendor", "aarch64-apple-darwin");
    mkdirSync(macBinDir, { recursive: true });
    const macManifest = path.join(macDir, "package.json");
    const macBin = path.join(macBinDir, "airs-hook");
    writeFileSync(macManifest, "{}");
    writeFileSync(macBin, "binary");

    assert.equal(
      findBinary({
        platform: "darwin",
        arch: "arm64",
        resolve: (spec) => {
          assert.equal(spec, "@cdot65/prisma-airs-guard-darwin-arm64/package.json");
          return macManifest;
        },
      }),
      macBin
    );

    // Windows x64
    const winDir = path.join(tmp, "win-pkg");
    const winBinDir = path.join(winDir, "vendor", "x86_64-pc-windows-msvc");
    mkdirSync(winBinDir, { recursive: true });
    const winManifest = path.join(winDir, "package.json");
    const winBin = path.join(winBinDir, "airs-hook.exe");
    writeFileSync(winManifest, "{}");
    writeFileSync(winBin, "exe-binary");

    assert.equal(
      findBinary({
        platform: "win32",
        arch: "x64",
        resolve: (spec) => {
          assert.equal(spec, "@cdot65/prisma-airs-guard-win32-x64/package.json");
          return winManifest;
        },
      }),
      winBin
    );
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test("findBinary rejects unsupported platforms cleanly", () => {
  assert.throws(
    () =>
      findBinary({
        platform: "freebsd",
        arch: "x64",
        resolve: () => {
          throw new Error("should not resolve");
        },
      }),
    (err) => err instanceof LaunchError && err.message.includes("freebsd-x64")
  );
});

test("findBinary reports missing optionalDependency cleanly", () => {
  assert.throws(
    () =>
      findBinary({
        platform: "linux",
        arch: "x64",
        resolve: () => {
          throw new Error("MODULE_NOT_FOUND");
        },
      }),
    (err) =>
      err instanceof LaunchError &&
      err.message.includes("@cdot65/prisma-airs-guard-linux-x64")
  );
});
