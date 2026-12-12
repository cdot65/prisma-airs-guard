#!/usr/bin/env node
// Stages multi-platform npm packages matching @cdot65/prisma-airs-cli's single-package
// optionalDependencies layout and packs verifiable .tgz tarballs into dist-npm/tarballs/.
//
// Supported targets:
//   - darwin-arm64 : aarch64-apple-darwin     (airs-hook)
//   - linux-x64    : x86_64-unknown-linux-musl (airs-hook)
//   - win32-x64    : x86_64-pc-windows-msvc   (airs-hook.exe)
//
// Usage:
//   node scripts/build-npm-packages.mjs \
//     --binary darwin-arm64=./bin/airs-hook \
//     [--binary linux-x64=./dist-bins/airs-hook-linux-x64/airs-hook] \
//     [--binary win32-x64=./dist-bins/airs-hook-win32-x64/airs-hook.exe] \
//     [--all-optional-deps] \
//     [--pack]

import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PACKAGE_NAME = "@cdot65/prisma-airs-guard";

const PLATFORM_SPECS = Object.freeze({
  "darwin-arm64": {
    os: ["darwin"],
    cpu: ["arm64"],
    rustTarget: "aarch64-apple-darwin",
    binaryName: "airs-hook",
  },
  "linux-x64": {
    os: ["linux"],
    cpu: ["x64"],
    rustTarget: "x86_64-unknown-linux-musl",
    binaryName: "airs-hook",
  },
  "win32-x64": {
    os: ["win32"],
    cpu: ["x64"],
    rustTarget: "x86_64-pc-windows-msvc",
    binaryName: "airs-hook.exe",
  },
});

function readCargoVersion() {
  const toml = readFileSync(path.join(ROOT, "Cargo.toml"), "utf8");
  const match = toml.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error("Could not parse version from Cargo.toml");
  }
  return match[1];
}

function parseArgs(argv) {
  const binaries = new Map();
  let allOptionalDeps = false;
  let shouldPack = false;

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--binary" && argv[i + 1]) {
      const [key, binPath] = argv[i + 1].split("=");
      if (!PLATFORM_SPECS[key] || !binPath) {
        throw new Error(`Invalid --binary spec "${argv[i + 1]}"; expected <platform-key>=<path>`);
      }
      binaries.set(key, path.resolve(ROOT, binPath));
      i++;
    } else if (arg === "--all-optional-deps") {
      allOptionalDeps = true;
    } else if (arg === "--pack") {
      shouldPack = true;
    } else {
      throw new Error(`Unknown option: ${arg}`);
    }
  }

  if (binaries.size === 0) {
    const hostKey = `${process.platform}-${process.arch}`;
    const spec = PLATFORM_SPECS[hostKey];
    const defaultBin = spec ? path.join(ROOT, "bin", spec.binaryName) : null;
    if (spec && defaultBin && existsSync(defaultBin)) {
      binaries.set(hostKey, defaultBin);
    } else {
      throw new Error("No --binary provided and no host bin/airs-hook binary found.");
    }
  }

  return { binaries, allOptionalDeps, shouldPack };
}

function stagePlatformPackage(outRoot, version, key, binPath) {
  const spec = PLATFORM_SPECS[key];
  if (!existsSync(binPath)) {
    throw new Error(`Binary not found for ${key}: ${binPath}`);
  }

  const dir = path.join(outRoot, `platform-${key}`);
  const vendorDir = path.join(dir, "vendor", spec.rustTarget);
  mkdirSync(vendorDir, { recursive: true });

  const destBin = path.join(vendorDir, spec.binaryName);
  cpSync(binPath, destBin);
  if (key !== "win32-x64") {
    chmodSync(destBin, 0o755);
  }

  cpSync(path.join(ROOT, "LICENSE"), path.join(dir, "LICENSE"));
  cpSync(path.join(ROOT, "NOTICE"), path.join(dir, "NOTICE"));
  writeFileSync(
    path.join(dir, "README.md"),
    `# ${PACKAGE_NAME} (${key})\n\nPrebuilt \`${spec.rustTarget}\` binary for \`${PACKAGE_NAME}@${version}\`. Install \`${PACKAGE_NAME}\` instead of this platform tag directly.\n`
  );

  const pkgJson = {
    name: PACKAGE_NAME,
    version: `${version}-${key}`,
    description: `The ${spec.rustTarget} binary of ${PACKAGE_NAME} ${version} (installed by ${PACKAGE_NAME}; do not install it directly)`,
    license: "Apache-2.0",
    homepage: "https://github.com/cdot65/prisma-airs-guard#readme",
    repository: {
      type: "git",
      url: "git+https://github.com/cdot65/prisma-airs-guard.git",
      directory: "npm",
    },
    publishConfig: {
      access: "public",
    },
    os: spec.os,
    cpu: spec.cpu,
    files: [`vendor/${spec.rustTarget}/${spec.binaryName}`, "README.md", "LICENSE", "NOTICE"],
  };

  writeFileSync(path.join(dir, "package.json"), `${JSON.stringify(pkgJson, null, 2)}\n`);
  return dir;
}

function stageMainPackage(outRoot, version, optionalKeys) {
  const dir = path.join(outRoot, "main");
  mkdirSync(path.join(dir, "bin"), { recursive: true });
  mkdirSync(path.join(dir, "lib"), { recursive: true });
  mkdirSync(path.join(dir, "plugin"), { recursive: true });
  mkdirSync(path.join(dir, "docs"), { recursive: true });

  cpSync(
    path.join(ROOT, "npm", "bin", "prisma-airs-guard.js"),
    path.join(dir, "bin", "prisma-airs-guard.js")
  );
  chmodSync(path.join(dir, "bin", "prisma-airs-guard.js"), 0o755);
  cpSync(path.join(ROOT, "npm", "lib", "platform.js"), path.join(dir, "lib", "platform.js"));

  cpSync(path.join(ROOT, "plugin.json"), path.join(dir, "plugin", "plugin.json"));
  cpSync(path.join(ROOT, "hooks.json"), path.join(dir, "plugin", "hooks.json"));
  cpSync(path.join(ROOT, "skills"), path.join(dir, "plugin", "skills"), { recursive: true });

  cpSync(path.join(ROOT, "docs", "INSTALL.md"), path.join(dir, "docs", "INSTALL.md"));
  cpSync(path.join(ROOT, "README.md"), path.join(dir, "README.md"));
  cpSync(path.join(ROOT, "LICENSE"), path.join(dir, "LICENSE"));
  cpSync(path.join(ROOT, "NOTICE"), path.join(dir, "NOTICE"));

  const basePkg = JSON.parse(readFileSync(path.join(ROOT, "npm", "package.json"), "utf8"));
  const optionalDependencies = {};
  for (const key of optionalKeys) {
    optionalDependencies[`${PACKAGE_NAME}-${key}`] = `npm:${PACKAGE_NAME}@${version}-${key}`;
  }

  const mainPkg = {
    ...basePkg,
    version,
    optionalDependencies,
  };
  delete mainPkg.scripts;

  writeFileSync(path.join(dir, "package.json"), `${JSON.stringify(mainPkg, null, 2)}\n`);
  return dir;
}

function npmPack(pkgDir, tarballsDir) {
  mkdirSync(tarballsDir, { recursive: true });
  const res = spawnSync(
    "npm",
    ["pack", "--cache", "/tmp/npm-cache", "--pack-destination", tarballsDir, pkgDir],
    { encoding: "utf8" }
  );
  if (res.status !== 0) {
    throw new Error(`npm pack failed for ${pkgDir}:\n${res.stderr || res.stdout}`);
  }
  return res.stdout.trim().split("\n").pop();
}

const version = readCargoVersion();
const { binaries, allOptionalDeps, shouldPack } = parseArgs(process.argv.slice(2));
const outRoot = path.join(ROOT, "dist-npm");
rmSync(outRoot, { recursive: true, force: true });
mkdirSync(outRoot, { recursive: true });

const stagedPlatforms = [];
for (const [key, binPath] of binaries) {
  const dir = stagePlatformPackage(outRoot, version, key, binPath);
  stagedPlatforms.push({ key, dir });
}

const optionalKeys = allOptionalDeps
  ? Object.keys(PLATFORM_SPECS)
  : Array.from(binaries.keys());
const mainDir = stageMainPackage(outRoot, version, optionalKeys);

console.log(`Staged ${PACKAGE_NAME}@${version} in ${outRoot}`);
for (const { key, dir } of stagedPlatforms) {
  console.log(`  platform-${key}: ${dir}`);
}
console.log(`  main         : ${mainDir} (optionalDependencies: ${optionalKeys.join(", ")})`);

if (shouldPack) {
  const tarballsDir = path.join(outRoot, "tarballs");
  console.log("\nPacked tarballs:");
  for (const { key, dir } of stagedPlatforms) {
    const tgz = npmPack(dir, tarballsDir);
    console.log(`  [${key}] ${path.join(tarballsDir, tgz)}`);
  }
  const mainTgz = npmPack(mainDir, tarballsDir);
  console.log(`  [main] ${path.join(tarballsDir, mainTgz)}`);
}

console.log("\nPublish order (platform tags first, then main package):");
for (const { key, dir } of stagedPlatforms) {
  console.log(`  npm publish "${dir}" --access public --tag platform-${key}`);
}
console.log(`  npm publish "${mainDir}" --access public`);
