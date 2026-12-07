# Show HN draft

**Title:** Show HN: fsr – run the shell snippets in your fscripts.md like a task runner

**URL:** https://github.com/agrublev/freedcamp-script-runner

**Text (about 150 words):**

fsr is a small Rust CLI. You document your project's tasks in a markdown file called fscripts.md: a `## name` heading, a sentence of explanation, and a code block. `fsr list` shows them, `fsr run <name>` runs them, and a plain `fsr` opens an interactive picker.

I built it because my README and my package.json scripts kept drifting apart. Here the docs and the commands are the same text, so they can't disagree. It also gives AI coding agents one place to read how to start, test and release a project (`fsr agents install`).

Honest limits: no dependency graph between tasks, no caching, and it is not a replacement for make or just if you already like them. Bash and JavaScript blocks are supported. Single static binary, MIT, Linux/macOS/Windows.

I'd like feedback on the file format and on what would stop you from trying it.

---

Notes for you:
- Post Tue-Thu morning US time. Reply to comments quickly and plainly.
- Check the claims (`fsr list`, `fsr agents install`, picker) against the current release before posting.
- Don't ask for upvotes anywhere; HN penalizes it.
