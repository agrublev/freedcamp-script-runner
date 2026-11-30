//! `install.sh` against a local "release" folder: a good checksum installs,
//! a bad or missing one stops (unless FSR_SKIP_VERIFY=1 for a missing one).
#![cfg(unix)]
use std::path::Path;
use std::process::Command;

fn have(program: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {program}")])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The asset name install.sh picks on this machine.
fn asset() -> Option<String> {
    let os = match std::env::consts::OS {
        "linux" => "linux",
        "macos" => "macos",
        _ => return None,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return None,
    };
    Some(format!("fsr-{os}-{arch}"))
}

/// A folder laid out like a GitHub Release: `<asset>.tar.gz` (+ `.sha256`).
fn release(dir: &Path, name: &str, checksum: Option<&str>) {
    let stage = dir.join("stage").join(name);
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_fsr"), stage.join("fsr")).unwrap();
    let ok = Command::new("tar")
        .args(["-C", dir.join("stage").to_str().unwrap(), "-czf"])
        .arg(dir.join(format!("{name}.tar.gz")))
        .arg(name)
        .status()
        .unwrap()
        .success();
    assert!(ok, "tar failed");
    let sum_file = dir.join(format!("{name}.tar.gz.sha256"));
    match checksum {
        Some("real") => {
            let tool = if have("sha256sum") {
                "sha256sum"
            } else {
                "shasum -a 256"
            };
            let out = Command::new("sh")
                .args([
                    "-c",
                    &format!("cd '{}' && {tool} {name}.tar.gz", dir.display()),
                ])
                .output()
                .unwrap();
            std::fs::write(&sum_file, out.stdout).unwrap();
        }
        Some(other) => std::fs::write(&sum_file, format!("{other}  {name}.tar.gz\n")).unwrap(),
        None => {}
    }
}

fn install(release_dir: &Path, into: &Path, env: &[(&str, &str)]) -> (i32, String) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh");
    let mut c = Command::new("sh");
    c.arg(script)
        .env("FSR_BASE_URL", format!("file://{}", release_dir.display()))
        .env("FSR_INSTALL_DIR", into)
        .env("HOME", into)
        .env_remove("FSR_SKIP_VERIFY")
        .env_remove("FSR_VERSION");
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

fn ready() -> Option<String> {
    (have("curl") && have("tar") && (have("sha256sum") || have("shasum")))
        .then(asset)
        .flatten()
}

#[test]
fn a_matching_checksum_installs() {
    let Some(name) = ready() else { return };
    let (rel, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    release(rel.path(), &name, Some("real"));
    let (code, out) = install(rel.path(), bin.path(), &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Checksum OK.") && out.contains("installed fsr "),
        "{out}"
    );
    let v = Command::new(bin.path().join("fsr"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(v.status.success());
}

#[test]
fn a_wrong_checksum_installs_nothing() {
    let Some(name) = ready() else { return };
    let (rel, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    release(rel.path(), &name, Some(&"0".repeat(64)));
    for skip in [None, Some(("FSR_SKIP_VERIFY", "1"))] {
        let env: Vec<(&str, &str)> = skip.into_iter().collect();
        let (code, out) = install(rel.path(), bin.path(), &env);
        assert_ne!(code, 0, "a mismatch always stops: {out}");
        assert!(out.contains("checksum mismatch"), "{out}");
        assert!(!bin.path().join("fsr").exists(), "nothing may be installed");
    }
}

#[test]
fn a_missing_checksum_stops_unless_skipped() {
    let Some(name) = ready() else { return };
    let (rel, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    release(rel.path(), &name, None);
    let (code, out) = install(rel.path(), bin.path(), &[]);
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains("could not download the checksum") && out.contains("FSR_SKIP_VERIFY=1"),
        "{out}"
    );
    assert!(!bin.path().join("fsr").exists());
    let (code, out) = install(rel.path(), bin.path(), &[("FSR_SKIP_VERIFY", "1")]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("installing without the check"), "{out}");
    assert!(bin.path().join("fsr").exists());
}

#[test]
fn an_older_fsr_earlier_on_path_is_reported() {
    let Some(name) = ready() else { return };
    let (rel, bin, old) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    release(rel.path(), &name, Some("real"));
    let shadow = old.path().join("fsr");
    std::fs::write(&shadow, "#!/bin/sh\necho 'fscr 7.6.2'\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&shadow, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}:{}",
        old.path().display(),
        bin.path().display(),
        std::env::var("PATH").unwrap()
    );
    let (code, out) = install(rel.path(), bin.path(), &[("PATH", &path)]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("another fsr comes first on your PATH") && out.contains("fscr 7.6.2"),
        "{out}"
    );
}
