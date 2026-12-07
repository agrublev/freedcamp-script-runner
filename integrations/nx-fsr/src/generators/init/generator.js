const {spawnSync} = require("node:child_process");

/**
 * Nx generator. Returns a callback, which Nx runs after the virtual tree is flushed to disk.
 * @param {{root: string}} tree Nx virtual file tree
 * @param {{shims?: boolean}} [options]
 * @returns {Promise<() => void>}
 */
async function initGenerator(tree, options = {}) {
  const args = ["init", "--yes"];
  if (options.shims) args.push("--shims");
  return () => {
    const res = spawnSync("fsr", args, {
      cwd: tree.root,
      stdio: "inherit",
      shell: process.platform === "win32",
    });
    if (res.error && res.error.code === "ENOENT") {
      throw new Error(
        "fsr is not installed. See https://github.com/agrublev/freedcamp-script-runner#install",
      );
    }
    if (res.error) throw res.error;
    if (res.status !== 0) throw new Error(`fsr init exited with code ${res.status}`);
  };
}

module.exports = initGenerator;
module.exports.initGenerator = initGenerator;
module.exports.default = initGenerator;
