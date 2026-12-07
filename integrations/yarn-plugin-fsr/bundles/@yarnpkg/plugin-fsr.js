/* eslint-disable */
// Yarn Berry (v4) plugin: run fsr (fscripts.md) from yarn, plus a one-time hint after install.
module.exports = {
  name: `@yarnpkg/plugin-fsr`,
  factory: require => {
    const {BaseCommand} = require(`@yarnpkg/cli`);
    const {Option} = require(`clipanion`);
    const {npath} = require(`@yarnpkg/fslib`);
    const {spawnSync} = require(`child_process`);
    const fs = require(`fs`);
    const path = require(`path`);

    const INSTALL_URL = `https://github.com/agrublev/freedcamp-script-runner#install`;
    const NOT_FOUND =
      `fsr is not installed.\n` +
      `  macOS/Linux: curl -fsSL https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh | sh\n` +
      `  Windows:     irm https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.ps1 | iex\n` +
      `  More:        ${INSTALL_URL}\n`;

    // Spawns fsr in `cwd`; returns its exit code (1 plus a message when fsr is missing).
    const runFsr = (context, cwd, args) => {
      const res = spawnSync(`fsr`, args, {
        cwd: npath.fromPortablePath(cwd),
        stdio: `inherit`,
        shell: process.platform === `win32`,
      });
      if (res.error && res.error.code === `ENOENT`) {
        context.stdout.write(NOT_FOUND);
        return 1;
      }
      if (res.error) {
        context.stdout.write(`fsr failed to start: ${res.error.message}\n`);
        return 1;
      }
      return res.status === null ? 1 : res.status;
    };

    class FsrCommand extends BaseCommand {
      args = Option.Proxy();
      async execute() {
        return runFsr(this.context, this.context.cwd, this.args);
      }
    }
    FsrCommand.paths = [[`fsr`]];

    class FsrInitCommand extends BaseCommand {
      args = Option.Proxy();
      async execute() {
        return runFsr(this.context, this.context.cwd, [`init`, ...this.args]);
      }
    }
    FsrInitCommand.paths = [[`fsr-init`]];

    // Prints one hint line per project: scripts exist, fscripts.md does not.
    const hintOnce = project => {
      if (process.env.CI) return;
      try {
        const root = npath.fromPortablePath(project.cwd);
        if (fs.existsSync(path.join(root, `fscripts.md`))) return;
        const pkg = JSON.parse(fs.readFileSync(path.join(root, `package.json`), `utf8`));
        if (!pkg.scripts || Object.keys(pkg.scripts).length === 0) return;
        const marker = path.join(root, `.yarn`, `fsr-hint`);
        if (fs.existsSync(marker)) return;
        process.stderr.write(
          `fsr: package.json has scripts but no fscripts.md. Run \`yarn fsr-init\` to convert them (${INSTALL_URL})\n`,
        );
        fs.mkdirSync(path.dirname(marker), {recursive: true});
        fs.writeFileSync(marker, `shown\n`);
      } catch (e) {
        // A hint must never break an install.
      }
    };

    return {
      commands: [FsrCommand, FsrInitCommand],
      hooks: {
        afterAllInstalled(project) {
          hintOnce(project);
        },
      },
    };
  },
};
