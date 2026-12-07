# Awesome lists

Checked 2026-11-28 by fetching each list and its contribution guide. All URLs below returned 200.

**Read this first:** the repo had 2 stars when checked. Every list below has a popularity floor, and fsr is under all of them. Do not open these PRs yet; grow first (Show HN, badges, Homebrew/Scoop) and re-check stars. Also, fsr is a Rust binary now, so awesome-nodejs is not a fit (omitted).

Ranked by fit, then by how low the bar is:

| # | List | Section | Bar |
|---|------|---------|-----|
| 1 | [agarrharr/awesome-cli-apps](https://github.com/agarrharr/awesome-cli-apps) | Development (next to `just`, `foy`) | >20 stars, >3 months old, free license, documented |
| 2 | [alebcay/awesome-shell](https://github.com/alebcay/awesome-shell) | For Developers (next to `just`) | >=50 stars; self-promotion allowed |
| 3 | [rust-unofficial/awesome-rust](https://github.com/rust-unofficial/awesome-rust) | Development tools > Build system (next to `cargo-make`) | >50 stars or >2000 crate downloads |
| 4 | [BubuAnabelas/awesome-markdown](https://github.com/BubuAnabelas/awesome-markdown) | unverified section | unverified: guide not read |
| 5 | [sindresorhus/awesome](https://github.com/sindresorhus/awesome) | Not a list to add to directly. Check its "Programming languages"/"Development environment" sub-lists | n/a |

Skip: awesome-nodejs (needs 100 stars, not a Node package, maintainer says CLI tools go to awesome-cli-apps).

## Entries and rules

### 1. awesome-cli-apps
- Rule: one PR per app, title `Add fsr`, use the PR template, add at the **bottom** of the category. Description starts with a capital, ends with a period, no "CLI"/"terminal". **AI-generated PRs are not welcome**: write the PR text yourself.
- Entry:
```markdown
- [fsr](https://github.com/agrublev/freedcamp-script-runner) - Run the scripts documented in your fscripts.md file.
```

### 2. awesome-shell
- Rule: >=50 stars; follow the file's existing format (`* [name](url) - description`). Put under "For Developers".
- Entry:
```markdown
* [fsr](https://github.com/agrublev/freedcamp-script-runner) - Task runner that executes the code blocks documented in a markdown file (fscripts.md).
```

### 3. awesome-rust
- Rule: template `[ACCOUNT/REPO](https://github.com/ACCOUNT/REPO) [[CRATE](https://crates.io/crates/CRATE)] - DESCRIPTION`; alphabetical order within the section; >50 stars or >2000 downloads (state the metric in the PR); CI badge after the description if you have one. Drop the `[[CRATE]]` part: the crates.io name `fsr` already belongs to someone else (checked), so fsr is not published there under that name.
- Entry:
```markdown
* [agrublev/freedcamp-script-runner](https://github.com/agrublev/freedcamp-script-runner) - Task runner that executes the code blocks documented in a markdown file (fscripts.md).
```

### 4. awesome-markdown
- Unverified: I did not read its contribution rules or confirm a fitting section. Open its CONTRIBUTING and README before deciding.
- Entry draft:
```markdown
- [fsr](https://github.com/agrublev/freedcamp-script-runner) - Runs the code blocks in a markdown file as tasks.
```

## General etiquette
- One PR per list, title like `Add fsr`, no bundled changes.
- Read the list's last 5 merged PRs to copy their wording.
- Do not mention these PRs on social media asking for stars.
