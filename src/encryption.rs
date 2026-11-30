//! Port of `lib/encryption/encryption.js` (the `encrypt`, `decrypt` and
//! `encryption` commands). Differences from JS, on purpose:
//! * a path skips the picker; with no path, a terminal opens the file picker
//!   and a non-terminal exits with an error instead of hanging,
//! * writes are atomic, the password and plaintext are zeroized,
//! * errors produce a non-zero exit code (JS logged and exited 0),
//! * `FSR_SECRET` env var can supply the password non-interactively (new).

use crate::{crypto, fsutil};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// The password: `FSR_SECRET`, or a prompt. `confirm` asks twice, so a typo
/// while encrypting can't lock the file.
pub fn get_pass(confirm: bool) -> Result<Zeroizing<String>> {
    if let Ok(p) = std::env::var("FSR_SECRET") {
        return Ok(Zeroizing::new(p));
    }
    if !crate::ui::can_prompt() {
        bail!("no password: set FSR_SECRET, or run this in a terminal to type it");
    }
    let p = Zeroizing::new(
        rpassword::prompt_password("Enter a SECRET key (same as pass app) : ")
            .context("reading password")?,
    );
    if confirm {
        let again = Zeroizing::new(
            rpassword::prompt_password("Type the SECRET key again : ")
                .context("reading password")?,
        );
        if *p != *again {
            bail!("the two SECRET keys are different: nothing was encrypted");
        }
    }
    if p.is_empty() {
        bail!("the SECRET key is empty");
    }
    Ok(p)
}

fn confirm_overwrite(path: &Path, yes: bool) -> Result<bool> {
    if yes || !path.exists() {
        return Ok(true);
    }
    crate::ui::confirm(
        &format!("{} already exists. Overwrite it?", path.display()),
        false,
        "pass --yes (-y) to overwrite it",
    )
}

pub fn encrypt_file(plain: &Path, out: &Path, pass: &str, yes: bool) -> Result<bool> {
    if !confirm_overwrite(out, yes)? {
        return Ok(false);
    }
    let data = Zeroizing::new(
        std::fs::read(plain).with_context(|| format!("reading {}", plain.display()))?,
    );
    fsutil::write_atomic(out, crypto::encrypt(&data, pass).as_bytes())?;
    eprintln!(
        "\x1b[1;32mENCRYPTED FILE:\x1b[0m {} → {}",
        plain.display(),
        out.display()
    );
    eprintln!(
        "  {} is still on disk in plain text: keep it out of git (.gitignore) or delete it.",
        plain.display()
    );
    Ok(true)
}

/// First free `<file>.bak`, `<file>.bak.1`, … name.
fn backup_path(file: &Path) -> PathBuf {
    let base = format!("{}.bak", file.display());
    let mut candidate = PathBuf::from(&base);
    let mut n = 0;
    while candidate.exists() {
        n += 1;
        candidate = PathBuf::from(format!("{base}.{n}"));
    }
    candidate
}

pub fn decrypt_file(enc: &Path, out: &Path, pass: &str, yes: bool) -> Result<bool> {
    // Decrypt first so a wrong password never prompts or touches the output.
    let text =
        std::fs::read_to_string(enc).with_context(|| format!("reading {}", enc.display()))?;
    let plain = crypto::decrypt(&text, pass)?;
    let old_format = !crypto::is_v2(&text);
    let in_place = match (std::fs::canonicalize(enc), std::fs::canonicalize(out)) {
        (Ok(a), Ok(b)) => a == b,
        _ => enc == out,
    };
    if in_place {
        // The old format can't tell a wrong password from a right one every
        // time, so the encrypted original is kept before it is replaced.
        let bak = backup_path(enc);
        std::fs::copy(enc, &bak).with_context(|| format!("backing up to {}", bak.display()))?;
        eprintln!("Kept the encrypted original as {}", bak.display());
    } else if !confirm_overwrite(out, yes)? {
        return Ok(false);
    }
    fsutil::write_atomic(out, &plain)?;
    eprintln!("\x1b[1;32mDECRYPTED FILE:\x1b[0m {}", out.display());
    if old_format {
        eprintln!(
            "  {} uses fsr's old, weaker encryption format. Run `fsr encrypt {}` to save it in the current one.",
            enc.display(),
            out.display()
        );
    }
    Ok(true)
}

/// `fsr encrypt <file>` → `<file>.encrypted` (JS default naming).
pub fn cmd_encrypt(file: &Path, yes: bool) -> Result<()> {
    if !file.is_file() {
        bail!("{} is not a file", file.display());
    }
    let out = PathBuf::from(format!("{}.encrypted", file.display()));
    // Ask about overwriting before asking for a password.
    if !confirm_overwrite(&out, yes)? {
        return Ok(());
    }
    encrypt_file(file, &out, &get_pass(true)?, true)?;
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

/// `fsr decrypt <file> [-o out]`: any file name; in place (with a `.bak` of
/// the encrypted file) when there is no `.encrypted` to strip.
pub fn cmd_decrypt(file: &Path, out: Option<&Path>, yes: bool) -> Result<()> {
    decrypt_file(file, &decrypt_target(file, out), &get_pass(false)?, yes)?;
    Ok(())
}

/// Paths for an `encryptedFiles` entry: `dir/name` → (`dir/.name`, `dir/name`).
pub fn configured_paths(root: &Path, entry: &str) -> (PathBuf, PathBuf) {
    let mut parts: Vec<&str> = entry.split('/').collect();
    let name = parts.pop().unwrap_or("");
    let dir = root.join(parts.join("/"));
    (dir.join(format!(".{name}")), dir.join(name))
}

/// `fsr encryption`: encrypt/decrypt every `package.json > fscripts.encryptedFiles`
/// entry and make sure the plaintext paths are in `.gitignore`.
pub fn cmd_encryption(root: &Path, direction: Option<&str>, yes: bool) -> Result<()> {
    let encrypt = match direction {
        Some("encrypt") => true,
        Some("decrypt") => false,
        Some(o) => bail!("unknown direction {o}"),
        None => {
            dialoguer::Select::new()
                .with_prompt("Which direction?")
                .items(["encrypt", "decrypt"])
                .default(0)
                .interact()?
                == 0
        }
    };
    let pass = get_pass(encrypt)?;
    let pkg = fsutil::read_json(&root.join("package.json"))?;
    let files: Vec<String> = pkg["fscripts"]["encryptedFiles"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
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
            encrypt_file(&plain, &enc, &pass, yes)?;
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
mod tests {
    use super::*;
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
mod file_tests {
    use super::*;

    /// A v2 file with a low scrypt cost, so the tests stay fast.
    fn quick_v2(plain: &[u8], pass: &str) -> String {
        crypto::encrypt_v2_with(plain, pass, 10, [1; 16], [2; 24])
    }

    #[test]
    fn in_place_decrypt_keeps_a_backup_of_the_encrypted_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("secret.bin");
        let enc = quick_v2(b"plain", "pw");
        std::fs::write(&f, &enc).unwrap();
        assert!(decrypt_file(&f, &f, "pw", false).unwrap());
        assert_eq!(std::fs::read(&f).unwrap(), b"plain");
        assert_eq!(
            std::fs::read_to_string(d.path().join("secret.bin.bak")).unwrap(),
            enc,
            "the encrypted original survives"
        );
        // A second in-place decrypt doesn't overwrite the first backup.
        std::fs::write(&f, &enc).unwrap();
        assert!(decrypt_file(&f, &f, "pw", false).unwrap());
        assert!(d.path().join("secret.bin.bak.1").exists());
    }

    #[test]
    fn wrong_password_touches_nothing() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("secret.bin");
        let enc = quick_v2(b"plain", "pw");
        std::fs::write(&f, &enc).unwrap();
        assert!(decrypt_file(&f, &f, "nope", true).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), enc);
        assert!(!d.path().join("secret.bin.bak").exists());
    }

    #[test]
    fn old_format_files_still_decrypt() {
        let d = tempfile::tempdir().unwrap();
        let enc = d.path().join("a.json.encrypted");
        std::fs::write(&enc, crypto::encrypt_v1(b"{}", "pw")).unwrap();
        let out = d.path().join("a.json");
        assert!(decrypt_file(&enc, &out, "pw", true).unwrap());
        assert_eq!(std::fs::read(&out).unwrap(), b"{}");
        assert!(!d.path().join("a.json.encrypted.bak").exists());
    }

    #[test]
    fn encrypt_writes_the_current_format() {
        let d = tempfile::tempdir().unwrap();
        let plain = d.path().join(".env");
        std::fs::write(&plain, "A=1\n").unwrap();
        let out = d.path().join(".env.encrypted");
        assert!(encrypt_file(&plain, &out, "pw", true).unwrap());
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(crypto::is_v2(&text), "{text}");
        assert_eq!(&*crypto::decrypt(&text, "pw").unwrap(), b"A=1\n");
        assert!(
            plain.exists(),
            "the plaintext is left for the user to remove"
        );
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
