//! Interactive pickers: `lib/startScripts.js` + `lib/taskList.js` behaviour
//! on the ratatui screens in `crate::ui`. Recent tasks are kept
//! in the cache exactly like JS (`recentTasks`, reset when fscripts.md size changes).

use crate::cache::Cache;
use crate::parse::Parsed;
use crate::ui::{
    self,
    autocomplete::{AcItem, AutoComplete},
    menu::Menu,
    task_picker::TaskPicker,
};
use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Up to 3 most recently run task names (newest first).
pub fn recent(cache: &Cache, fscripts: &Path) -> Result<Vec<String>> {
    let size = std::fs::metadata(fscripts).map(|m| m.len()).unwrap_or(0);
    if cache.get("fscriptsSize")?.map(|e| e["value"].clone()) != Some(json!(size)) {
        cache.set("recentTasks", json!({}), true)?;
        cache.set("fscriptsSize", json!(size), true)?;
    }
    let rt = cache
        .get("recentTasks")?
        .map(|e| e["value"].clone())
        .unwrap_or(json!({}));
    let mut v: Vec<(String, f64)> = rt
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, x)| (k.clone(), x["lastExecuted"].as_f64().unwrap_or(0.0)))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(v.into_iter().take(3).map(|x| x.0).collect())
}

pub fn remember(cache: &Cache, name: &str) -> Result<()> {
    let mut rt = cache
        .get("recentTasks")?
        .map(|e| e["value"].clone())
        .filter(Value::is_object)
        .unwrap_or(json!({}));
    rt[name] = json!({"lastExecuted": now_ms()});
    cache.set("recentTasks", rt, true)?;
    Ok(())
}

pub fn clear_recent(cache: &Cache) -> Result<()> {
    cache.set("recentTasks", json!({}), true)?;
    Ok(())
}

/// Recent task options in TaskPicker format: `name   ~   <moment calendar>`.
pub fn recent_options(cache: &Cache, names: &[String]) -> Vec<String> {
    let rt = cache
        .get("recentTasks")
        .ok()
        .flatten()
        .map(|e| e["value"].clone())
        .unwrap_or(json!({}));
    let now = chrono::Local::now();
    names
        .iter()
        .map(|n| {
            format!(
                "{n}   ~   {}",
                ui::calendar(rt[n]["lastExecuted"].as_f64().unwrap_or(0.0), now)
            )
        })
        .collect()
}

/// `fsr start` (the task dashboard, with the real clipboard for `y`) or `fsr list` (AutoComplete over all tasks).
pub fn pick_task(
    parsed: &Parsed,
    recent_opts: &[String],
    by_category: bool,
) -> Result<Option<String>> {
    if by_category {
        let mut ctx = project_context(&std::env::current_dir()?);
        ctx.fscripts = Some(counts(parsed));
        let p = TaskPicker::new(parsed, recent_opts, &ctx)
            .with_copier(ui::clipboard::system_copier())
            .with_back(ui::nav::from_menu());
        return ui::run(p);
    }
    let list = task_search_list(parsed);
    Ok(ui::run(search_list(list, &std::env::current_dir()?))?.map(|i| i.value))
}

/// The `fsr list` picker. Each item's footer / copy command is built like
/// the task dashboard's (`--env` when the task needs it).
fn task_search_list(parsed: &Parsed) -> AutoComplete {
    let items = parsed
        .all_tasks
        .iter()
        .map(|t| {
            AcItem::from_opt(&format!("{}   ~   {}", t.name, t.description)).with_command(
                ui::task_picker::command_for(t.name.trim(), &parsed.all_tasks),
            )
        })
        .collect();
    AutoComplete::new(items, "Choose task to run")
        .with_command("COMMAND", "fsr run ")
        .with_icon("📋")
        .with_columns("TASK", "DESCRIPTION")
        .with_noun("tasks")
}

pub fn pick_package_script(scripts: &[(String, String)]) -> Result<Option<String>> {
    let items = scripts
        .iter()
        .map(|(k, v)| AcItem::from_opt(&format!("{k}   ~   {v}")))
        .collect();
    // `fsr scripts` runs the chosen script as `yarn <name>` (see main.rs).
    let list = AutoComplete::new(items, "Choose package script")
        .with_command("COMMAND", "yarn ")
        .with_icon("📜")
        .with_columns("SCRIPT", "COMMAND")
        .with_noun("scripts");
    Ok(ui::run(search_list(list, &std::env::current_dir()?))?.map(|i| i.value))
}

/// Gives a search list the project header of `dir`, the real clipboard and
/// `[Esc] Back` when opened from the menu (production only: tests build
/// `AutoComplete` directly).
fn search_list(list: AutoComplete, dir: &Path) -> AutoComplete {
    list.with_project(project_context(dir))
        .with_copier(ui::clipboard::system_copier())
        .with_back(ui::nav::from_menu())
}

/// Bare `fsr` menu: built-in commands, then `plugin:<name>` items (index.js),
/// as a dashboard with the project in the header. After a back navigation
/// it reopens with the last chosen command selected.
pub fn pick_command(
    extra: Vec<ui::menu::MenuItem>,
    ctx: &ui::menu::MenuContext,
) -> Result<Option<String>> {
    let mut items = ui::menu::default_items();
    items.extend(extra);
    let last = ui::nav::last_menu();
    ui::run(
        Menu::new(items, ctx)
            .with_copier(ui::clipboard::system_copier())
            .with_selected(last.as_deref()),
    )
}

/// Header context of the bare `fsr` menu for the project in `dir`. Works
/// without an fscripts.md (`fscripts` is then `None`).
pub fn menu_context(dir: &Path, profile: Option<&str>) -> ui::menu::MenuContext {
    let fscripts = dir.join("fscripts.md").is_file().then(|| {
        crate::parse::parse_script_file(dir, profile)
            .ok()
            .flatten()
            .map_or((0, 0), |p| counts(&p))
    });
    ui::menu::MenuContext {
        fscripts,
        ..project_context(dir)
    }
}

/// (tasks, groups) shown in the header status.
fn counts(p: &Parsed) -> (usize, usize) {
    (p.all_tasks.len(), p.categories.len())
}

/// Project name, `~` path and version for `dir` (no fscripts.md counts).
fn project_context(dir: &Path) -> ui::menu::MenuContext {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    ui::menu::MenuContext {
        project: dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| dir.display().to_string()),
        path: ui::menu::tilde(dir, home.as_deref()),
        version: env!("CARGO_PKG_VERSION").to_string(),
        fscripts: None,
    }
}

/// Markdown files under `root` (skips node_modules, .git, target, dist).
pub fn markdown_files(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .max_depth(6)
        .into_iter()
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some("node_modules" | ".git" | "target" | "dist")
            )
        })
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("md"))
        })
        .map(|e| {
            e.path()
                .strip_prefix(root)
                .unwrap_or(e.path())
                .to_path_buf()
        })
        .collect();
    v.sort();
    v
}

/// Regular files under `root` (skips node_modules, .git, target, dist).
pub fn candidate_files(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .max_depth(6)
        .into_iter()
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some("node_modules" | ".git" | "target" | "dist")
            )
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| {
            e.path()
                .strip_prefix(root)
                .unwrap_or(e.path())
                .to_path_buf()
        })
        .collect();
    v.sort();
    v
}

/// `fc-filepick` stand-in used when `encrypt` / `decrypt` omit a path.
pub fn pick_file(root: &Path) -> Result<Option<PathBuf>> {
    let files = candidate_files(root);
    if files.is_empty() {
        bail!("no files to pick under {}", root.display());
    }
    let items = files
        .iter()
        .map(|p| AcItem::from_opt(&p.display().to_string()))
        .collect();
    let list = AutoComplete::new(items, "Choose a file")
        .with_command("FILE", "")
        .with_icon("📄")
        .with_columns("FILE", "")
        .with_noun("files");
    Ok(ui::run(search_list(list, root))?.map(|i| root.join(i.value)))
}

pub fn pick_markdown(root: &Path) -> Result<Option<PathBuf>> {
    let items = markdown_files(root)
        .iter()
        .map(|p| AcItem::from_opt(&p.display().to_string()))
        .collect();
    let list = AutoComplete::new(items, "Choose a markdown (.md) file")
        .with_command("FILE", "")
        .with_icon("📄")
        .with_columns("FILE", "")
        .with_noun("markdown files");
    Ok(ui::run(search_list(list, root))?.map(|i| root.join(i.value)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_tasks_order_and_reset() {
        let d = tempfile::tempdir().unwrap();
        let c = Cache::new(d.path().join("c"));
        let f = d.path().join("fscripts.md");
        std::fs::write(&f, "# a").unwrap();
        assert!(recent(&c, &f).unwrap().is_empty());
        for n in ["a", "b", "c", "d"] {
            remember(&c, n).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        assert_eq!(recent(&c, &f).unwrap(), ["d", "c", "b"]);
        std::fs::write(&f, "# changed size").unwrap();
        assert!(recent(&c, &f).unwrap().is_empty());
    }
    #[test]
    fn list_footer_command_includes_env_when_needed() {
        let md = "# G\n\n## [env:prod]\n\n## ship\n\nship it\n\n```bash\necho x\n```\n\n## plain\n\nno env\n\n```bash\necho y\n```\n";
        let p = crate::parse::parse(md);
        let mut list = task_search_list(&p);
        let cmds: Vec<(String, String)> = list.dashboard().groups()[0]
            .items
            .iter()
            .map(|e| (e.name.clone(), e.command.clone()))
            .collect();
        let find = |n: &str| cmds.iter().find(|c| c.0 == n).unwrap().1.clone();
        assert_eq!(find("ship"), "fsr run ship --env prod");
        assert!(cmds.iter().any(|c| c.1.starts_with("fsr run ")));
    }
    #[test]
    fn menu_context_with_and_without_fscripts() {
        let d = tempfile::tempdir().unwrap();
        let c = menu_context(d.path(), None);
        assert_eq!(c.fscripts, None);
        assert_eq!(c.version, env!("CARGO_PKG_VERSION"));
        assert!(!c.project.is_empty());
        std::fs::write(
            d.path().join("fscripts.md"),
            "# G\n\n## a\n\n```bash\necho a\n```\n",
        )
        .unwrap();
        let c = menu_context(d.path(), None);
        assert_eq!(c.fscripts, Some((1, 1)));
    }
    #[test]
    fn finds_markdown_skipping_node_modules() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("node_modules/x")).unwrap();
        std::fs::write(d.path().join("node_modules/x/R.md"), "").unwrap();
        std::fs::write(d.path().join("A.MD"), "").unwrap();
        std::fs::write(d.path().join("b.txt"), "").unwrap();
        assert_eq!(markdown_files(d.path()), [PathBuf::from("A.MD")]);
        assert_eq!(
            candidate_files(d.path()),
            [PathBuf::from("A.MD"), PathBuf::from("b.txt")]
        );
    }
}
