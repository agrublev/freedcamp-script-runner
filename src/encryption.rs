//! Port of `lib/encryption/encryption.js` (the `encrypt`, `decrypt` and
//! `encryption` commands). Differences from JS, on purpose:
//! * a path skips the picker; with no path, a terminal opens the file picker
//!   and a non-terminal exits with an error instead of hanging,
//! * writes are atomic, the password and plaintext are zeroized,
//! * errors produce a non-zero exit code (JS logged and exited 0),
//! * `FSR_SECRET` env var can supply the password non-interactively (new),
//! * new files use the age format (see `crypto`); old v1/legacy files still
//!   decrypt but print a warning, and `FSR_REQUIRE_V2` refuses them,
//! * encrypted inputs over 64 MiB are refused before they are read.

use crate::{crypto, fsutil};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

use crate::ui::nav;
use crate::ui::prompt::{self, App, Choice, Confirm};

/// The header of every encryption question: status = configured files.
fn app(configured: usize) -> App {
    let status = match configured {
        0 => String::new(),
        1 => "1 file set up".into(),
        n => format!("{n} files set up"),
    };
    App::new("Encryption")
        .icon("🔐")
        .tip("files are locked with your secret key")
        .status(status)
        .back(nav::from_menu())
}

/// Help lines of the secret-key screen.
pub const SECRET_HELP: &str = "Use the same key as the pass app.\n\
     It is never stored or shown.\n\
     Set FSR_SECRET to skip this screen.";

/// The password: `FSR_SECRET` first, the secret screen on a terminal, else
/// `rpassword` (stdin not a terminal). `None` = cancelled on the screen.
pub fn get_pass() -> Result<Option<Zeroizing<String>>> {
    if let Ok(p) = std::env::var("FSR_SECRET") {
        return Ok(Some(Zeroizing::new(p)));
    }
    if prompt::is_interactive() {
        let app = app(0).command("FSR_SECRET=… fsr encryption");
        let p = prompt::secret(&app, "Secret key", SECRET_HELP)?;
        if p.is_none() {
            nav::unless_back(|| println!("Cancelled — no secret key entered."));
        }
        return Ok(p);
    }
    let p = rpassword::prompt_password("Enter a SECRET key (same as pass app) : ")
        .context("reading password")?;
    Ok(Some(Zeroizing::new(p)))
}

/// The danger confirm shown before `path` is replaced.
pub fn overwrite_confirm(path: &Path) -> Confirm {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    Confirm::new(format!("Overwrite {name}?"))
        .detail([
            format!("{} already exists.", path.display()),
            "Answering Yes replaces it; No keeps it and skips this file.".to_string(),
        ])
        .danger(true)
        .default(false)
        .esc_no()
}

fn confirm_overwrite(path: &Path, yes: bool) -> Result<bool> {
    if yes || !path.exists() {
        return Ok(true);
    }
    if !prompt::is_interactive() {
        eprintln!("\x1b[1;31mFILE ALREADY EXISTS ARE YOU SURE?\x1b[0m");
    }
    let app = app(0).back(false).no_tty("Pass --yes to overwrite it.");
    // Esc answers No (skip this file); q / Ctrl+C / a signal return the
    // prompt::Quit error, which stops the whole command (no later file, no
    // .gitignore change).
    Ok(prompt::confirm(&app, overwrite_confirm(path))?.unwrap_or(false))
}

pub fn encrypt_file(plain: &Path, out: &Path, pass: &str, yes: bool) -> Result<bool> {
    if !confirm_overwrite(out, yes)? {
        return Ok(false);
    }
    let data = Zeroizing::new(
        std::fs::read(plain).with_context(|| format!("reading {}", plain.display()))?,
    );
    fsutil::write_atomic(out, crypto::encrypt(&data, pass)?.as_bytes())?;
    Ok(true)
}

/// Largest encrypted file `decrypt_file` reads.
const MAX_ENCRYPTED_BYTES: u64 = 64 * 1024 * 1024;

/// `FSR_REQUIRE_V2` value → strict mode on? Any non-empty value except "0".
fn require_v2(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v != "0")
}

fn warn_old_format(enc: &Path) {
    eprintln!(
        "\x1b[1;33mWARNING:\x1b[0m {} uses the old weak encryption format \
         (unauthenticated AES-CBC).\n\
         \x1b[1;33mRe-encrypt it with `fsr encrypt` to upgrade.\x1b[0m \
         \x1b[1;31mThe old ciphertext stays in git history, so also change the \
         password and the secrets inside the file.\x1b[0m",
        enc.display()
    );
}

/// Read an encrypted file as text. Opens it once and checks that handle, so a
/// device, FIFO or a file that grows after the check cannot get past the limit.
fn read_encrypted(enc: &Path) -> Result<String> {
    use std::io::Read;
    let reading = || format!("reading {}", enc.display());
    let file = std::fs::File::open(enc).with_context(reading)?;
    let meta = file.metadata().with_context(reading)?;
    if !meta.is_file() {
        bail!("{} is not a regular file", enc.display());
    }
    let too_big = |size: u64| {
        anyhow::anyhow!(
            "{} is {size} bytes; encrypted files over 64 MiB are refused",
            enc.display()
        )
    };
    if meta.len() > MAX_ENCRYPTED_BYTES {
        return Err(too_big(meta.len()));
    }
    let mut text = String::new();
    file.take(MAX_ENCRYPTED_BYTES + 1)
        .read_to_string(&mut text)
        .with_context(reading)?;
    if text.len() as u64 > MAX_ENCRYPTED_BYTES {
        return Err(too_big(text.len() as u64));
    }
    Ok(text)
}

pub fn decrypt_file(enc: &Path, out: &Path, pass: &str, yes: bool) -> Result<bool> {
    let text = read_encrypted(enc)?;
    let format = crypto::detect(&text);
    let old = matches!(format, Some(crypto::Format::V1 | crypto::Format::Legacy));
    if old && require_v2(std::env::var("FSR_REQUIRE_V2").ok().as_deref()) {
        bail!(
            "{} uses the old weak encryption format and FSR_REQUIRE_V2 is set: \
             refusing to decrypt it",
            enc.display()
        );
    }
    // Decrypt before any prompt or write: a wrong password, a tampered v2
    // file or an unknown format never touches the output.
    let plain = crypto::decrypt(&text, pass)?;
    if old {
        warn_old_format(enc);
    }
    if !confirm_overwrite(out, yes)? {
        return Ok(false);
    }
    fsutil::write_atomic(out, &plain)?;
    eprintln!("\x1b[1;32mDECRYPTED FILE:\x1b[0m {}", out.display());
    Ok(true)
}

/// `fsr encrypt <file>` → `<file>.encrypted` (JS default naming).
pub fn cmd_encrypt(file: &Path, yes: bool) -> Result<()> {
    let out = PathBuf::from(format!("{}.encrypted", file.display()));
    let Some(pass) = get_pass()? else {
        return Ok(());
    };
    encrypt_file(file, &out, &pass, yes)?;
    Ok(())
}

/// Where `fsr decrypt` writes: `--out`, else strip `.encrypted`, else in place.
pub fn decrypt_target(file: &Path, out: Option<&Path>) -> PathBuf {
    if let Some(o) = out {
        return o.to_path_buf();
    }
    let s = file.to_string_lossy();
    match s.strip_suffix(".encrypted") {
        Some(o) if !o.is_empty() => PathBuf::from(o),
        _ => file.to_path_buf(),
    }
}

/// `fsr decrypt <file> [-o out]`: any file name; in place when no `.encrypted`.
pub fn cmd_decrypt(file: &Path, out: Option<&Path>, yes: bool) -> Result<()> {
    let Some(pass) = get_pass()? else {
        return Ok(());
    };
    decrypt_file(file, &decrypt_target(file, out), &pass, yes)?;
    Ok(())
}

/// Paths for an `encryptedFiles` entry: `dir/name` → (`dir/.name`, `dir/name`).
pub fn configured_paths(root: &Path, entry: &str) -> (PathBuf, PathBuf) {
    let mut parts: Vec<&str> = entry.split('/').collect();
    let name = parts.pop().unwrap_or("");
    let dir = root.join(parts.join("/"));
    (dir.join(format!(".{name}")), dir.join(name))
}

/// What `fsr encryption` works on.
#[derive(Debug, PartialEq, Eq)]
pub enum Targets {
    /// Every `package.json > fscripts.encryptedFiles` entry.
    Configured,
    /// One file chosen in the file picker.
    PickOne,
}

/// Decide the targets: no configured files means the picker (or an error
/// without a terminal); configured files on a terminal ask via `ask`.
/// `None` = the question was cancelled.
pub fn choose_targets(
    files: &[String],
    interactive: bool,
    ask: impl FnOnce(&[String]) -> Result<Option<Targets>>,
) -> Result<Option<Targets>> {
    match (files.is_empty(), interactive) {
        (true, true) => Ok(Some(Targets::PickOne)),
        (true, false) => bail!(
            "package.json has no fscripts.encryptedFiles: pass a file to `fsr encrypt <file>` / `fsr decrypt <file>`"
        ),
        (false, false) => Ok(Some(Targets::Configured)),
        (false, true) => ask(files),
    }
}

/// The `Which direction?` choices (0 = encrypt, 1 = decrypt).
pub fn direction_choices() -> Vec<Choice> {
    vec![
        Choice::new("encrypt")
            .icon("🔒")
            .summary("Lock plain files with your secret key")
            .detail("Locks each file with your secret key. Files listed in package.json are written as .<name> next to the plain file, which is added to .gitignore; a file you pick is written as <file>.encrypted.")
            .hotkey('e')
            .command("fsr encryption encrypt"),
        Choice::new("decrypt")
            .icon("🔓")
            .summary("Unlock encrypted files back into plain files")
            .detail("Unlocks with your secret key: each .<name> listed in package.json back into <name>, or a picked <file>.encrypted back into <file>.")
            .hotkey('d')
            .command("fsr encryption decrypt"),
    ]
}

/// The `Which files?` choices (0 = configured files, 1 = pick one).
pub fn target_choices(files: &[String], encrypt: bool) -> Vec<Choice> {
    let dir = if encrypt { "encrypt" } else { "decrypt" };
    vec![
        Choice::new(format!("Files in package.json ({})", files.len()))
            .icon("📦")
            .summary(files.join(", "))
            .detail(format!(
                "package.json > fscripts.encryptedFiles: {}",
                files.join(", ")
            ))
            .command(format!("fsr encryption {dir} --yes")),
        Choice::new("Pick another file…")
            .icon("📁")
            .summary("Choose one file in the file picker")
            .detail(format!(
                "Opens the file picker; the file you pick is the only one to {dir}."
            ))
            .command(format!("fsr {dir} <file>")),
    ]
}

fn ask_targets(files: &[String], encrypt: bool) -> Result<Option<Targets>> {
    let app = app(files.len());
    let Some(i) = prompt::select(&app, "Which files?", target_choices(files, encrypt), 0)? else {
        nav::unless_back(|| println!("Cancelled."));
        return Ok(None);
    };
    Ok(Some(if i == 0 {
        Targets::Configured
    } else {
        Targets::PickOne
    }))
}

/// Ask `Which direction?`: `Some(true)` = encrypt, `None` = cancelled.
fn ask_direction(configured: usize) -> Result<Option<bool>> {
    let app = app(configured).no_tty("Pass encrypt or decrypt: `fsr encryption encrypt`.");
    let Some(i) = prompt::select(&app, "Which direction?", direction_choices(), 0)? else {
        nav::unless_back(|| println!("Cancelled."));
        return Ok(None);
    };
    Ok(Some(i == 0))
}

fn configured_files(root: &Path) -> Result<Vec<String>> {
    let pkg_path = root.join("package.json");
    if !pkg_path.exists() {
        return Ok(Vec::new());
    }
    let pkg = fsutil::read_json(&pkg_path)?;
    Ok(pkg["fscripts"]["encryptedFiles"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default())
}

/// `fsr encryption`: encrypt/decrypt the `package.json > fscripts.encryptedFiles`
/// entries (adding the plaintext paths to `.gitignore`), or one picked file.
pub fn cmd_encryption(root: &Path, direction: Option<&str>, yes: bool) -> Result<()> {
    use std::io::IsTerminal;
    let encrypt = match direction {
        Some("encrypt") => true,
        Some("decrypt") => false,
        Some(o) => bail!("unknown direction {o}"),
        None => match ask_direction(configured_files(root)?.len())? {
            Some(e) => e,
            None => return Ok(()), // Esc from the menu goes back to it
        },
    };
    let files = configured_files(root)?;
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let interactive = tty && !yes;
    // With no configured files, `--yes` on a terminal still opens the picker.
    let Some(targets) = choose_targets(&files, interactive || (tty && files.is_empty()), |f| {
        ask_targets(f, encrypt)
    })?
    else {
        return Ok(());
    };
    if targets == Targets::PickOne {
        let Some(file) = crate::picker::pick_file(root)? else {
            nav::unless_back(|| println!("Cancelled — no file selected."));
            return Ok(());
        };
        let Some(pass) = get_pass()? else {
            return Ok(());
        };
        if encrypt {
            let out = PathBuf::from(format!("{}.encrypted", file.display()));
            if encrypt_file(&file, &out, &pass, yes)? {
                eprintln!("\x1b[1;32mENCRYPTED FILE:\x1b[0m {}", out.display());
            }
        } else {
            decrypt_file(&file, &decrypt_target(&file, None), &pass, yes)?;
        }
        return Ok(());
    }
    let Some(pass) = get_pass()? else {
        return Ok(());
    };
    let ig_path = root.join(".gitignore");
    let ignore = std::fs::read_to_string(&ig_path).unwrap_or_default();
    let ignored: Vec<&str> = ignore.lines().collect();
    let mut to_add = String::new();
    for e in &files {
        if !ignored.contains(&e.as_str()) {
            to_add.push_str(e);
            to_add.push('\n');
        }
        let (enc, plain) = configured_paths(root, e);
        if encrypt {
            if encrypt_file(&plain, &enc, &pass, yes)? {
                eprintln!("\x1b[1;32mENCRYPTED FILE:\x1b[0m {}", enc.display());
            }
        } else {
            decrypt_file(&enc, &plain, &pass, yes)?;
        }
    }
    if !to_add.is_empty() {
        fsutil::append(&ig_path, &format!("\n{to_add}\n"))?;
        eprintln!("Added files to .gitignore:\n{to_add}");
    }
    Ok(())
}

#[cfg(test)]
mod target_tests {
    use super::*;
    fn never(_: &[String]) -> Result<Option<Targets>> {
        panic!("should not prompt")
    }
    #[test]
    fn empty_list_picks_on_terminal() {
        assert_eq!(
            choose_targets(&[], true, never).unwrap(),
            Some(Targets::PickOne)
        );
    }
    #[test]
    fn empty_list_errors_without_terminal() {
        let e = choose_targets(&[], false, never).unwrap_err();
        assert!(e.to_string().contains("fsr encrypt <file>"));
    }
    #[test]
    fn configured_list_without_terminal_uses_list() {
        let f = vec!["config.json".to_string()];
        assert_eq!(
            choose_targets(&f, false, never).unwrap(),
            Some(Targets::Configured)
        );
    }
    #[test]
    fn configured_list_on_terminal_asks() {
        let f = vec!["config.json".to_string()];
        let t = choose_targets(&f, true, |fs| {
            assert_eq!(fs, ["config.json"]);
            Ok(Some(Targets::PickOne))
        });
        assert_eq!(t.unwrap(), Some(Targets::PickOne));
        let cancelled = choose_targets(&f, true, |_| Ok(None));
        assert_eq!(
            cancelled.unwrap(),
            None,
            "a cancelled question picks nothing"
        );
    }
    #[test]
    fn direction_choices_have_hotkeys_and_commands() {
        let c = direction_choices();
        let labels: Vec<_> = c.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["encrypt", "decrypt"]);
        assert_eq!(c[0].hotkey, Some('e'));
        assert_eq!(c[1].hotkey, Some('d'));
        assert_eq!(c[0].command.as_deref(), Some("fsr encryption encrypt"));
        assert_eq!(c[1].command.as_deref(), Some("fsr encryption decrypt"));
        assert!(
            c.iter()
                .all(|c| !c.summary.is_empty() && !c.detail.is_empty())
        );
        // configured files are written as .<name>, a picked one as
        // <file>.encrypted: both details say so, no summary promises one
        for ch in &c {
            assert!(ch.detail.contains(".<name>") && ch.detail.contains("<file>.encrypted"));
            assert!(!ch.summary.contains(".encrypted files"));
        }
    }
    #[test]
    fn target_choices_list_the_configured_files() {
        let f = vec!["a.json".to_string(), "conf/b.json".to_string()];
        let c = target_choices(&f, false);
        assert_eq!(c[0].label, "Files in package.json (2)");
        assert!(c[0].detail.contains("a.json, conf/b.json"));
        assert_eq!(c[1].label, "Pick another file…");
        assert_eq!(c[1].command.as_deref(), Some("fsr decrypt <file>"));
    }
    #[test]
    fn overwrite_confirm_is_a_danger_question_that_esc_answers_no() {
        let c = overwrite_confirm(Path::new("conf/secrets.json"));
        assert_eq!(c.question, "Overwrite secrets.json?");
        assert!(c.danger && c.esc_no && !c.default);
        assert!(c.detail[0].contains("conf/secrets.json already exists"));
    }
    #[test]
    fn secret_help_names_fsr_secret_and_never_stores() {
        assert!(SECRET_HELP.contains("FSR_SECRET"));
        assert!(SECRET_HELP.contains("never stored"));
        assert_eq!(SECRET_HELP.lines().count(), 3);
    }
    #[test]
    fn missing_package_json_is_empty_list() {
        let d = tempfile::tempdir().unwrap();
        assert!(configured_files(d.path()).unwrap().is_empty());
        std::fs::write(
            d.path().join("package.json"),
            r#"{"fscripts":{"encryptedFiles":["a.json","conf/b.json"]}}"#,
        )
        .unwrap();
        assert_eq!(
            configured_files(d.path()).unwrap(),
            ["a.json", "conf/b.json"]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn require_v2_values() {
        assert!(!require_v2(None));
        assert!(!require_v2(Some("")));
        assert!(!require_v2(Some("0")));
        assert!(require_v2(Some("1")));
        assert!(require_v2(Some("yes")));
    }
    #[test]
    fn configured_path_mapping() {
        let (e, p) = configured_paths(Path::new("/r"), "conf/config.json");
        assert_eq!(e, Path::new("/r/conf/.config.json"));
        assert_eq!(p, Path::new("/r/conf/config.json"));
        let (e, _) = configured_paths(Path::new("/r"), "config.json");
        assert_eq!(e, Path::new("/r/.config.json"));
    }
}

#[cfg(test)]
mod decrypt_target_tests {
    use super::*;
    #[test]
    fn targets() {
        assert_eq!(
            decrypt_target(Path::new("a.json.encrypted"), None),
            PathBuf::from("a.json")
        );
        assert_eq!(
            decrypt_target(Path::new("secret.bin"), None),
            PathBuf::from("secret.bin")
        );
        assert_eq!(
            decrypt_target(Path::new("x"), Some(Path::new("y"))),
            PathBuf::from("y")
        );
    }
}
