# GitHub topics

Current topics on the repo (checked): `developer-tools`, `npm`, `runner`, `script`.

Add these (GitHub allows up to 20; lowercase, hyphens only):

`fscripts`, `task-runner`, `npm-scripts`, `markdown`, `cli`, `rust`, `command-runner`, `build-tool`, `dev-tools`, `ai-agents`

Command (not run):

```bash
gh repo edit agrublev/freedcamp-script-runner \
  --add-topic fscripts --add-topic task-runner --add-topic npm-scripts \
  --add-topic markdown --add-topic cli --add-topic rust \
  --add-topic command-runner --add-topic build-tool \
  --add-topic dev-tools --add-topic ai-agents
```

Also worth setting (same command): `--description "Run the scripts documented in fscripts.md"` and `--homepage <site url>`.

Why these: `task-runner` and `command-runner` are what people search when comparing with just/make; `npm-scripts` catches people unhappy with package.json scripts; `ai-agents` matches the `fsr agents` feature.
