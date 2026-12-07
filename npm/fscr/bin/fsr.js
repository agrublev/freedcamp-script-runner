#!/usr/bin/env node
"use strict";
// Launcher: finds the platform package holding the native fsr binary and runs it.
// No postinstall: the package manager installs the matching optionalDependency.

const { spawnSync } = require("node:child_process");

/** Name prefix of the per-platform packages (unscoped). Single source of truth. */
const PLATFORM_PREFIX = "fscr";
const INSTALL_CMD =
  "curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh";

/** @param {string} platform @param {string} arch @returns {string} */
function packageName(platform, arch) {
  return `${PLATFORM_PREFIX}-${platform}-${arch}`;
}

/** @param {string} platform @returns {string} */
function binaryFile(platform) {
  return platform === "win32" ? "fsr.exe" : "fsr";
}

/** Absolute path of the native binary, or null when the package is not installed. */
function resolveBinary(platform = process.platform, arch = process.arch, resolve = require.resolve) {
  try {
    return resolve(`${packageName(platform, arch)}/bin/${binaryFile(platform)}`);
  } catch {
    return null;
  }
}

/** @returns {string} */
function missingMessage(platform = process.platform, arch = process.arch) {
  return [
    `fsr: no binary for ${platform}-${arch}.`,
    `Missing package "${packageName(platform, arch)}". Reinstall without --no-optional / --omit=optional,`,
    `or install the standalone binary:`,
    `  ${INSTALL_CMD}`,
  ].join("\n");
}

function main() {
  const bin = process.env.FSR_BINARY || resolveBinary();
  if (!bin) {
    console.error(missingMessage());
    process.exit(1);
  }
  const res = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
  if (res.error) {
    console.error(`fsr: failed to run ${bin}: ${res.error.message}`);
    process.exit(1);
  }
  if (res.signal) {
    process.removeAllListeners(res.signal);
    process.kill(process.pid, res.signal);
    return;
  }
  process.exit(res.status === null ? 1 : res.status);
}

module.exports = { PLATFORM_PREFIX, INSTALL_CMD, packageName, binaryFile, resolveBinary, missingMessage };

if (require.main === module) main();
