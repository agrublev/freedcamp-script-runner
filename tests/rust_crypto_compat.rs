//! Cross-implementation tests: the JS module `tests/support/encryption.mjs`
//! (pure Node `crypto`, no npm deps) and the Rust port must read each other's
//! v1 output; the `age` CLI and fsr must read each other's v2 output.
//! Skipped (pass) when `node`, `age` or `expect` is not installed.
use std::path::Path;
use std::process::{Command, Output};

const AGE_FIXTURE_PW: &str = "age-fixture-pw";

fn node(script: &str) -> Option<String> {
    let root = env!("CARGO_MANIFEST_DIR");
    let out = Command::new("node")
        .arg("--input-type=module")
        .arg("-e")
        .arg(script)
        .current_dir(root)
        .output()
        .ok()?;
    assert!(
        out.status.success(),
        "node failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(String::from_utf8(out.stdout).unwrap())
}

/// Run fsr in `dir` with `FSR_SECRET=pw` and the extra env vars.
fn fsr(dir: &Path, pw: &str, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fsr"));
    c.args(args)
        .env("FSR_SECRET", pw)
        .env_remove("FSR_REQUIRE_V2")
        .current_dir(dir);
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn js_encrypt_rust_decrypt() {
    let Some(ct) = node(
        "import {encrypt} from './tests/support/encryption.mjs'; process.stdout.write(encrypt(Buffer.from('héllo\\n{\"a\":1}'), 'p@ss'))",
    ) else {
        return;
    };
    assert_eq!(
        &*fsr::crypto::decrypt(&ct, "p@ss").unwrap(),
        "héllo\n{\"a\":1}".as_bytes()
    );
}

#[test]
fn rust_encrypt_js_decrypt() {
    let ct = fsr::crypto::encrypt_v1("secret ✓".as_bytes(), "pw");
    let Some(pt) = node(&format!(
        "import {{decrypt}} from './tests/support/encryption.mjs'; process.stdout.write(decrypt('{ct}', 'pw'))"
    )) else {
        return;
    };
    assert_eq!(pt, "secret ✓");
}

#[test]
fn js_legacy_rust_decrypt() {
    // Produce the legacy format exactly as old fsr did (scrypt + aes-192-cbc, zero IV, hex).
    let Some(ct) = node(
        "import crypto from 'crypto'; const k=crypto.scryptSync('pw','salt',24); const c=crypto.createCipheriv('aes-192-cbc',k,Buffer.alloc(16,0)); process.stdout.write(Buffer.concat([c.update('legacy!'),c.final()]).toString('hex'))",
    ) else {
        return;
    };
    assert_eq!(&*fsr::crypto::decrypt(&ct, "pw").unwrap(), b"legacy!");
    assert_eq!(fsr::crypto::encrypt_legacy(b"legacy!", "pw"), ct);
}

#[test]
fn cli_encrypt_decrypt_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(p.join("config.json"), "{\"k\":1}").unwrap();
    let o = fsr(p, "s3cret", &["encrypt", "config.json", "-y"], &[]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let enc = std::fs::read_to_string(p.join("config.json.encrypted")).unwrap();
    assert!(enc.starts_with(fsr::crypto::ARMOR_BEGIN), "{enc}");
    std::fs::remove_file(p.join("config.json")).unwrap();
    let o = fsr(
        p,
        "s3cret",
        &["decrypt", "config.json.encrypted", "-y"],
        &[],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(!stderr(&o).contains("WARNING"), "{}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(p.join("config.json")).unwrap(),
        "{\"k\":1}"
    );
    // Wrong password: always rejected (authenticated), plaintext untouched.
    std::fs::write(p.join("config.json"), "local edit").unwrap();
    let o = fsr(p, "nope", &["decrypt", "config.json.encrypted", "-y"], &[]);
    assert_ne!(o.status.code(), Some(0));
    assert!(stderr(&o).contains("wrong password"), "{}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(p.join("config.json")).unwrap(),
        "local edit"
    );
    let missing = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(["encrypt"])
        .current_dir(p)
        .output()
        .unwrap();
    assert_ne!(missing.status.code(), Some(0));
    let err = stderr(&missing);
    assert!(err.contains("terminal") || err.contains("file"), "{err}");
}

#[test]
fn cli_decrypts_old_formats_with_warning() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let v1 = fsr::crypto::encrypt_v1(b"{\"old\":1}", "pw");
    let legacy = fsr::crypto::encrypt_legacy(b"{\"older\":1}", "pw");
    for (name, text, plain) in [("v1", v1, "{\"old\":1}"), ("leg", legacy, "{\"older\":1}")] {
        std::fs::write(p.join(format!("{name}.json.encrypted")), text).unwrap();
        let o = fsr(
            p,
            "pw",
            &["decrypt", &format!("{name}.json.encrypted"), "-y"],
            &[],
        );
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        let err = stderr(&o);
        assert!(err.contains("old weak encryption format"), "{err}");
        assert!(err.contains("fsr encrypt"), "{err}");
        assert!(err.contains("git history"), "{err}");
        assert!(err.contains("password"), "{err}");
        assert_eq!(
            std::fs::read_to_string(p.join(format!("{name}.json"))).unwrap(),
            plain
        );
    }
}

#[test]
fn cli_require_v2_refuses_old_formats() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(
        p.join("v1.json.encrypted"),
        fsr::crypto::encrypt_v1(b"x", "pw"),
    )
    .unwrap();
    std::fs::write(
        p.join("leg.json.encrypted"),
        fsr::crypto::encrypt_legacy(b"x", "pw"),
    )
    .unwrap();
    for name in ["v1", "leg"] {
        let f = format!("{name}.json.encrypted");
        let o = fsr(p, "pw", &["decrypt", &f, "-y"], &[("FSR_REQUIRE_V2", "1")]);
        assert_ne!(o.status.code(), Some(0));
        assert!(stderr(&o).contains("FSR_REQUIRE_V2"), "{}", stderr(&o));
        assert!(!p.join(format!("{name}.json")).exists(), "wrote output");
    }
    // "0" and empty mean off.
    for off in ["0", ""] {
        let o = fsr(
            p,
            "pw",
            &["decrypt", "v1.json.encrypted", "-y"],
            &[("FSR_REQUIRE_V2", off)],
        );
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    }
}

#[test]
fn cli_refuses_oversized_input() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let f = std::fs::File::create(p.join("big.encrypted")).unwrap();
    f.set_len(64 * 1024 * 1024 + 1).unwrap(); // sparse: no real disk use
    let o = fsr(p, "pw", &["decrypt", "big.encrypted", "-y"], &[]);
    assert_ne!(o.status.code(), Some(0));
    assert!(stderr(&o).contains("64 MiB"), "{}", stderr(&o));
    assert!(!p.join("big").exists());
}

/// A device behind a symlink reports size 0: it must be refused, not read forever.
#[cfg(unix)]
#[test]
fn cli_refuses_non_regular_input() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::os::unix::fs::symlink("/dev/zero", p.join("dev.encrypted")).unwrap();
    let o = fsr(p, "pw", &["decrypt", "dev.encrypted", "-y"], &[]);
    assert_ne!(o.status.code(), Some(0));
    assert!(stderr(&o).contains("not a regular file"), "{}", stderr(&o));
    assert!(!p.join("dev").exists());
}

#[test]
fn age_cli_fixture_decrypts() {
    // Made with the Go `age` v1.3.2 CLI: `age -p -a` (work factor 18).
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text =
        std::fs::read_to_string(root.join("tests/rust_fixtures/age_cli.json.encrypted")).unwrap();
    assert_eq!(fsr::crypto::detect(&text), Some(fsr::crypto::Format::V2));
    assert_eq!(
        &*fsr::crypto::decrypt(&text, AGE_FIXTURE_PW).unwrap(),
        b"{\"from\":\"age-cli\"}\n"
    );
    assert!(fsr::crypto::decrypt(&text, "wrong").is_err());
}

#[test]
fn fsr_file_decrypts_with_age_cli() {
    let (Ok(age), Ok(expect)) = (which::which("age"), which::which("expect")) else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(
        p.join("in.age"),
        fsr::crypto::encrypt(b"{\"to\":\"age\"}", "fsr-pw").unwrap(),
    )
    .unwrap();
    // age reads the passphrase from a TTY only, so drive it with expect.
    std::fs::write(
        p.join("dec.exp"),
        "set timeout 60\nlassign $argv age inp out pw\nspawn $age -d -o $out $inp\n\
         expect \"passphrase*:\"\nsend -- \"$pw\\r\"\nexpect eof\n\
         lassign [wait] pid spawnid oserr code\nexit $code\n",
    )
    .unwrap();
    let st = Command::new(expect)
        .arg(p.join("dec.exp"))
        .arg(age)
        .arg(p.join("in.age"))
        .arg(p.join("out.json"))
        .arg("fsr-pw")
        .output()
        .unwrap();
    assert!(
        st.status.success(),
        "{}",
        String::from_utf8_lossy(&st.stdout)
    );
    assert_eq!(
        std::fs::read(p.join("out.json")).unwrap(),
        b"{\"to\":\"age\"}"
    );
}
