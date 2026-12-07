'use strict';
const vscode = require('vscode');
const cp = require('node:child_process');
const path = require('node:path');
const fs = require('node:fs');
const core = require('./core');

const WIN = process.platform === 'win32';
const URL_SH = 'https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.sh';
const URL_PS = 'https://raw.githubusercontent.com/agrublev/freedcamp-script-runner/Development/install.ps1';

const fsrPath = () => vscode.workspace.getConfiguration('fsr').get('path') || 'fsr';

function exec(cmd, args, cwd) {
  return new Promise((resolve) => {
    cp.execFile(cmd, args, { cwd, timeout: 10000, maxBuffer: 8 * 1024 * 1024, shell: false }, (err, stdout) =>
      resolve({ err, stdout: String(stdout || '') }));
  });
}

/** True when the configured fsr binary can be found. */
async function isInstalled() {
  const p = fsrPath();
  if (path.isAbsolute(p)) return fs.existsSync(p);
  const { err } = await exec(WIN ? 'where' : 'which', [p]);
  return !err;
}

function terminal(cwd) {
  const cur = vscode.window.terminals.find((t) => t.name === 'fsr' && !t.exitStatus);
  if (cur && (!cwd || cur.creationOptions.cwd === cwd)) return cur;
  return vscode.window.createTerminal({ name: 'fsr', cwd });
}

function send(cmd, cwd) {
  const t = terminal(cwd);
  t.show(true);
  t.sendText(cmd);
}

async function offerInstall() {
  const npm = 'Install (npm)';
  const curl = 'Install (curl)';
  const pick = await vscode.window.showWarningMessage("fsr isn't installed.", npm, curl);
  if (pick === npm) send('npm i -g fscr');
  else if (pick === curl) send(WIN ? `irm ${URL_PS} | iex` : `curl -fsSL ${URL_SH} | sh`);
}

/** Run `fsr <args>` after checking it exists. */
async function runFsr(args, cwd) {
  if (!(await isInstalled())) return offerInstall();
  send([core.quoteArg(fsrPath(), WIN), ...args.map((a) => core.quoteArg(a, WIN))].join(' '), cwd);
}

async function runTask(name, cwd) {
  if (!(await isInstalled())) return offerInstall();
  send(core.runCommand(fsrPath(), name, WIN), cwd);
}

/** Tasks for a folder: `fsr list --json`, falling back to the JS parser. */
async function listTasks(folder) {
  if (await isInstalled()) {
    const { err, stdout } = await exec(fsrPath(), ['list', '--json'], folder);
    const r = !err && core.parseListJson(stdout);
    if (r) return { file: r.file, dir: r.file ? path.dirname(r.file) : folder, tasks: r.tasks };
  }
  const file = path.join(folder, 'fscripts.md');
  try {
    return { file, dir: folder, tasks: core.parseTasks(fs.readFileSync(file, 'utf8')) };
  } catch {
    return null;
  }
}

module.exports = { fsrPath, isInstalled, runFsr, runTask, listTasks, offerInstall, send };
