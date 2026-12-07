// Turborepo generator: `turbo gen fsr-init` converts package.json scripts into fscripts.md.
// Copy this file to <repo>/turbo/generators/config.js (or merge the setGenerator call into yours).
const {spawnSync} = require("node:child_process");

/** Runs `fsr init --yes [--shims]` in the repo root and returns a status line for plop. */
function runFsrInit(answers, _config, plop) {
  const args = ["init", "--yes"];
  if (answers.shims) args.push("--shims");
  const cwd = (plop && plop.getDestBasePath && plop.getDestBasePath()) || process.cwd();
  const res = spawnSync("fsr", args, {cwd, stdio: "inherit", shell: process.platform === "win32"});
  if (res.error && res.error.code === "ENOENT") {
    throw new Error(
      "fsr is not installed. See https://github.com/agrublev/freedcamp-script-runner#install",
    );
  }
  if (res.error) throw res.error;
  if (res.status !== 0) throw new Error(`fsr init exited with code ${res.status}`);
  return "fsr init done: review fscripts.md";
}

module.exports = function generator(plop) {
  plop.setGenerator("fsr-init", {
    description: "Convert package.json scripts into fscripts.md with fsr",
    prompts: [
      {
        type: "confirm",
        name: "shims",
        message: 'Also rewrite package.json scripts to "fsr run <name>" shims?',
        default: false,
      },
    ],
    actions: [(answers, config) => runFsrInit(answers, config, plop)],
  });
};

module.exports.runFsrInit = runFsrInit;
