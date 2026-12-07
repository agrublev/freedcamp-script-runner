'use strict';
const vscode = require('vscode');
const path = require('node:path');
const fs = require('node:fs');
const core = require('./src/core');
const fsr = require('./src/fsr');

const FILE = 'fscripts.md';

class Lens {
  provideCodeLenses(doc) {
    if (path.basename(doc.fileName).toLowerCase() !== FILE) return [];
    const dir = path.dirname(doc.fileName);
    const out = [];
    for (const { name, line } of core.taskHeadings(doc.getText())) {
      const range = new vscode.Range(line, 0, line, 0);
      out.push(
        new vscode.CodeLens(range, { title: '$(play) Run', command: 'fsr.run', arguments: [name, dir] }),
        new vscode.CodeLens(range, { title: '$(terminal) Run in terminal', command: 'fsr.runInTerminal', arguments: [name, dir] }),
      );
    }
    return out;
  }
}

function taskProvider() {
  return {
    async provideTasks() {
      const tasks = [];
      for (const f of vscode.workspace.workspaceFolders || []) {
        const r = await fsr.listTasks(f.uri.fsPath);
        for (const t of (r && r.tasks) || []) {
          const task = new vscode.Task(
            { type: 'fsr', task: t.name },
            f,
            t.name,
            'fsr',
            new vscode.ShellExecution(core.runCommand(fsr.fsrPath(), t.name, process.platform === 'win32'), { cwd: r.dir }),
          );
          task.detail = t.description || undefined;
          tasks.push(task);
        }
      }
      return tasks;
    },
    resolveTask(task) {
      const name = task.definition.task;
      if (!name) return undefined;
      const cwd = task.scope && task.scope.uri ? task.scope.uri.fsPath : undefined;
      return new vscode.Task(task.definition, task.scope || vscode.TaskScope.Workspace, name, 'fsr',
        new vscode.ShellExecution(core.runCommand(fsr.fsrPath(), name, process.platform === 'win32'), { cwd }));
    },
  };
}

async function pickFolder() {
  const fs_ = vscode.workspace.workspaceFolders || [];
  if (fs_.length <= 1) return fs_[0];
  return vscode.window.showWorkspaceFolderPick();
}

async function quickPick() {
  const folder = await pickFolder();
  if (!folder) return;
  const r = await fsr.listTasks(folder.uri.fsPath);
  if (!r || !r.tasks.length) return vscode.window.showInformationMessage('No fsr tasks found.');
  const pick = await vscode.window.showQuickPick(
    r.tasks.map((t) => ({ label: t.name, description: t.category, detail: t.description })),
    { placeHolder: 'Run an fsr task', matchOnDescription: true, matchOnDetail: true },
  );
  if (pick) fsr.runTask(pick.label, r.dir);
}

async function maybePrompt(ctx, folder) {
  const dir = folder.uri.fsPath;
  const key = 'fsr.prompted:' + dir;
  if (ctx.globalState.get('fsr.never') || ctx.workspaceState.get(key)) return;
  if (fs.existsSync(path.join(dir, FILE))) return;
  let src;
  try { src = fs.readFileSync(path.join(dir, 'package.json'), 'utf8'); } catch { return; }
  const n = core.countPackageScripts(src);
  if (n < 1) return;
  await ctx.workspaceState.update(key, true);
  const pick = await vscode.window.showInformationMessage(
    `Turn your ${n} package.json script${n === 1 ? '' : 's'} into a documented fscripts.md?`,
    'Convert', 'Not now', 'Never');
  if (pick === 'Convert') fsr.runFsr(['init'], dir);
  else if (pick === 'Never') await ctx.globalState.update('fsr.never', true);
}

function activate(ctx) {
  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  status.text = '$(play) fsr';
  status.tooltip = 'Run an fsr task';
  status.command = 'fsr.pickTask';
  const refresh = async () => {
    const found = await vscode.workspace.findFiles('**/' + FILE, '**/node_modules/**', 1);
    if (found.length) status.show(); else status.hide();
  };
  const run = (name, dir) => fsr.runTask(name, dir);
  const watcher = vscode.workspace.createFileSystemWatcher('**/' + FILE);
  watcher.onDidCreate(refresh); watcher.onDidDelete(refresh);

  ctx.subscriptions.push(
    status, watcher,
    vscode.languages.registerCodeLensProvider({ language: 'markdown', pattern: '**/' + FILE }, new Lens()),
    vscode.tasks.registerTaskProvider('fsr', taskProvider()),
    vscode.commands.registerCommand('fsr.run', run),
    vscode.commands.registerCommand('fsr.runInTerminal', run),
    vscode.commands.registerCommand('fsr.pickTask', quickPick),
    vscode.commands.registerCommand('fsr.convert', async () => {
      const f = await pickFolder();
      if (f) fsr.runFsr(['init'], f.uri.fsPath);
    }),
    vscode.workspace.onDidChangeWorkspaceFolders(refresh),
  );
  refresh();
  for (const f of vscode.workspace.workspaceFolders || []) maybePrompt(ctx, f);
}

function deactivate() {}

module.exports = { activate, deactivate };
