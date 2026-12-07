#!/usr/bin/env node
"use strict";
// `npm init fsr` -> `fscr init`, through the launcher of the `fscr` dependency.

const { spawnSync } = require("node:child_process");

/** @param {string[]} args @returns {string[]} */
function initArgs(args) {
  return ["init", ...args];
}

function main() {
  const launcher = require.resolve("fscr/bin/fsr.js");
  const res = spawnSync(process.execPath, [launcher, ...initArgs(process.argv.slice(2))], {
    stdio: "inherit",
  });
  if (res.error) {
    console.error(`create-fsr: ${res.error.message}`);
    process.exit(1);
  }
  if (res.signal) {
    process.kill(process.pid, res.signal);
    return;
  }
  process.exit(res.status === null ? 1 : res.status);
}

module.exports = { initArgs };

if (require.main === module) main();
