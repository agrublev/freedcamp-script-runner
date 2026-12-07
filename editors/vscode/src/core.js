'use strict';
// Pure logic: no `vscode` import, so it can be tested with node:test.

const AGENT_GUIDE = 'agent guide';

/** Strip a generated TOC (everything up to `<!-- end toc -->`), keeping line numbers. */
function tocOffset(lines) {
  const idx = lines.findIndex((l) => l.includes('<!-- end toc -->'));
  return idx === -1 ? 0 : idx + 1;
}

function isAgentGuide(text) {
  const words = text
    .split(/\s+/)
    .map((w) => w.replace(/[^\p{L}\p{N}]/gu, ''))
    .filter(Boolean);
  return words.join(' ').toLowerCase() === AGENT_GUIDE;
}

/** Clean ATX heading text: drop `#` prefix and optional closing `#`s. */
function headingText(line) {
  const m = /^ {0,3}(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$/.exec(line);
  return m ? { level: m[1].length, text: m[2].trim() } : null;
}

function envName(text) {
  const m = /^\[env:([^\]]+)\]$/.exec(text);
  return m ? m[1] : null;
}

/**
 * Parse fscripts.md into tasks, mirroring src/parse.rs.
 * Returns [{name, description, category, script, lang, env, line}] where
 * line is the 1-based line of the `## name` heading.
 */
function parseTasks(md) {
  const lines = String(md).split(/\r?\n/);
  const tasks = [];
  let category = '';
  let env = null;
  let inGuide = false;
  let fence = null;
  let current = null; // task awaiting its code block
  let para = [];
  const start = tocOffset(lines);

  for (let i = start; i < lines.length; i++) {
    const raw = lines[i];
    if (fence) {
      if (new RegExp('^ {0,3}' + fence.ch + '{' + fence.len + ',}\\s*$').test(raw)) {
        fence = null;
      } else if (fence.collect) {
        fence.buf.push(raw);
      }
      if (!fence && current && current._pending) {
        // finished the task's code block
        current.script = current._pending.buf.join('\n');
        current.lang = current._pending.lang;
        delete current._pending;
        current = null;
      }
      continue;
    }
    const open = /^ {0,3}(`{3,}|~{3,})\s*([^\s`]*)/.exec(raw);
    if (open) {
      const collect = !!current && !current._pending && !current._done;
      fence = { ch: open[1][0], len: open[1].length, collect, buf: [] };
      if (collect) current._pending = fence, fence.lang = open[2] || '';
      para = [];
      continue;
    }
    const h = headingText(raw);
    if (h) {
      current = null;
      para = [];
      if (h.level === 1) {
        env = null;
        inGuide = isAgentGuide(h.text);
        if (!inGuide) category = h.text;
      } else if (h.level === 2 && !inGuide) {
        const e = envName(h.text);
        if (e) {
          env = e;
        } else {
          current = {
            name: h.text,
            description: '',
            category,
            script: '',
            lang: '',
            env,
            line: i + 1,
          };
          tasks.push(current);
        }
      }
      continue;
    }
    if (current) {
      if (raw.trim() === '') {
        if (para.length && !current.description) current.description = para.join('\n');
        para = [];
      } else {
        para.push(raw);
      }
    }
  }
  return tasks.map((t) => {
    delete t._pending;
    return t;
  });
}

/** Lines (0-based) of task headings, for CodeLens. */
function taskHeadings(md) {
  return parseTasks(md).map((t) => ({ name: t.name, line: t.line - 1 }));
}

/** Number of scripts in a package.json source; 0 when invalid. */
function countPackageScripts(src) {
  try {
    const s = JSON.parse(src).scripts;
    return s && typeof s === 'object' && !Array.isArray(s) ? Object.keys(s).length : 0;
  } catch {
    return 0;
  }
}

/** Validate and normalise `fsr list --json` stdout. Returns {file, tasks} or null. */
function parseListJson(stdout) {
  try {
    const o = JSON.parse(stdout);
    if (!o || !Array.isArray(o.tasks)) return null;
    return {
      file: typeof o.file === 'string' ? o.file : '',
      tasks: o.tasks
        .filter((t) => t && typeof t.name === 'string')
        .map((t) => ({
          name: t.name,
          description: t.description || '',
          category: t.category || '',
          script: t.script || '',
          lang: t.lang || '',
          env: t.env || null,
          line: Number.isInteger(t.line) ? t.line : 1,
        })),
    };
  } catch {
    return null;
  }
}

/** Shell-quote a task name for a terminal command line. */
function quoteArg(s, win = false) {
  if (/^[\w.:@/-]+$/.test(s)) return s;
  return win ? '"' + s.replace(/"/g, '""') + '"' : "'" + s.replace(/'/g, "'\\''") + "'";
}

function runCommand(fsr, name, win = false) {
  return `${quoteArg(fsr, win)} run ${quoteArg(name, win)}`;
}

module.exports = {
  parseTasks,
  taskHeadings,
  countPackageScripts,
  parseListJson,
  quoteArg,
  runCommand,
  isAgentGuide,
};
