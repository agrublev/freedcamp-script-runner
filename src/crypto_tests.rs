//! Unit tests for `crypto` (v2 files use work factor 10 to stay fast).
use super::*;
use std::time::{Duration, Instant};

const LOW: u8 = 10;

fn v2(plain: &[u8], pw: &str) -> String {
    encrypt_v2(plain, pw, LOW).unwrap()
}

/// Replace the `-> scrypt <salt> <logN>` stanza line of an armored file with
/// `line`, then re-armor it (the header MAC is left stale on purpose).
fn with_stanza_line(armored: &str, line: impl Fn(&str, &str) -> String) -> String {
    let mut bin = Vec::new();
    ArmoredReader::new(armored.as_bytes())
        .read_to_end(&mut bin)
        .unwrap();
    let start = bin
        .windows(10)
        .position(|w| w == b"-> scrypt ")
        .expect("scrypt stanza");
    let end = start + bin[start..].iter().position(|&b| b == b'\n').unwrap();
    let old = std::str::from_utf8(&bin[start + 10..end]).unwrap();
    let (salt, log_n) = old.split_once(' ').unwrap();
    let mut edited = bin[..start].to_vec();
    edited.extend_from_slice(line(salt, log_n).as_bytes());
    edited.extend_from_slice(&bin[end..]);
    let mut out = Vec::new();
    let mut w = ArmoredWriter::wrap_output(&mut out, ArmorFormat::AsciiArmor).unwrap();
    w.write_all(&edited).unwrap();
    w.finish().unwrap();
    String::from_utf8(out).unwrap()
}

fn with_work_factor(armored: &str, log_n: &str) -> String {
    with_stanza_line(armored, |salt, _| format!("-> scrypt {salt} {log_n}"))
}

#[test]
fn default_encrypt_writes_v2_armor() {
    // One real run at ENCRYPT_LOG_N: the default must not be weakened.
    let c = encrypt(b"{\"secret\":1}", "pw").unwrap();
    assert!(c.starts_with(ARMOR_BEGIN), "{c}");
    assert_eq!(detect(&c), Some(Format::V2));
    assert_eq!(&*decrypt(&c, "pw").unwrap(), b"{\"secret\":1}");
}

#[test]
fn v2_roundtrip_text_binary_empty() {
    let all: Vec<u8> = (0..=255u8).collect();
    for plain in [&b"{\"a\":\"h\xc3\xa9llo\"}\n"[..], &all[..], &b""[..]] {
        let c = v2(plain, "p@ss");
        assert!(c.starts_with(ARMOR_BEGIN));
        assert_eq!(&*decrypt(&c, "p@ss").unwrap(), plain);
    }
}

#[test]
fn v2_wrong_passwords_never_accepted() {
    let c = v2(b"top secret", "right");
    let accepted = (0..300)
        .filter(|i| decrypt(&c, &format!("wrong{i}")).is_ok())
        .count();
    assert_eq!(accepted, 0);
    let e = decrypt(&c, "nope").unwrap_err().to_string();
    assert_eq!(e, "Decryption failed — wrong password or corrupted file");
}

#[test]
fn v2_single_char_tamper_never_yields_other_data() {
    let plain = b"tamper me";
    let c = v2(plain, "pw");
    let bytes = c.as_bytes();
    for i in 0..bytes.len() {
        let mut t = bytes.to_vec();
        t[i] ^= 1;
        let Ok(s) = String::from_utf8(t) else {
            continue;
        };
        if let Ok(p) = decrypt(&s, "pw") {
            assert_eq!(&*p, plain, "byte {i} changed the plaintext");
        }
    }
}

#[test]
fn v2_truncation_rejected() {
    let c = v2(b"cut me", "pw");
    for n in 0..c.trim_end().len() {
        assert!(
            decrypt(&c[..n], "pw").is_err(),
            "accepted truncation at {n}"
        );
    }
}

#[test]
fn v2_bom_and_crlf_decrypt() {
    let c = v2(b"bom", "pw");
    assert_eq!(&*decrypt(&format!("\u{FEFF}{c}"), "pw").unwrap(), b"bom");
    assert_eq!(
        &*decrypt(&format!("\u{FEFF}\n  {c}"), "pw").unwrap(),
        b"bom"
    );
    let crlf = c.replace('\n', "\r\n");
    assert_eq!(&*decrypt(&crlf, "pw").unwrap(), b"bom");
}

#[test]
fn v2_is_never_tried_as_v1_or_legacy() {
    let c = v2(b"x", "pw");
    let lines: Vec<&str> = c.lines().collect();
    // Replace the body with valid-looking base64 / hex: still a v2 error.
    for body in ["U2FsdGVkX19hYmNkZWZnaGlqa2xtbm9wcXJzdHU=", "deadbeef"] {
        let bad = format!("{}\n{body}\n{}\n", lines[0], lines[lines.len() - 1]);
        assert_eq!(detect(&bad), Some(Format::V2));
        let e = decrypt(&bad, "pw").unwrap_err().to_string();
        assert!(!e.contains("Not an fsr-encrypted file"), "{e}");
        assert!(e.starts_with("Decryption failed"), "{e}");
    }
}

#[test]
fn detect_table() {
    let v1 = encrypt_with_salt(b"x", "pw", *b"12345678");
    let cases: Vec<(String, Option<Format>)> = vec![
        (format!("{ARMOR_BEGIN}\nabc"), Some(Format::V2)),
        (format!("\u{FEFF}  \n{ARMOR_BEGIN}\n"), Some(Format::V2)),
        ("-----BEGIN AGE".into(), None),
        (v1.clone(), Some(Format::V1)),
        (format!("\u{FEFF}{v1}\n"), Some(Format::V1)),
        ("U2FsdGVkX1".into(), None),
        ("deadBEEF00\n".into(), Some(Format::Legacy)),
        ("fsr".into(), None),
        ("".into(), None),
        ("  \n".into(), None),
        ("age-encryption.org/v1\n".into(), None),
    ];
    for (text, want) in cases {
        assert_eq!(detect(&text), want, "{text:?}");
    }
    assert!(
        decrypt("fsr", "pw")
            .unwrap_err()
            .to_string()
            .starts_with("Not an fsr-encrypted file")
    );
}

#[test]
fn excessive_work_factor_refused_fast() {
    let c = v2(b"x", "pw");
    // Sanity: rewriting to the same value keeps the file valid.
    assert_eq!(&*decrypt(&with_work_factor(&c, "10"), "pw").unwrap(), b"x");
    for log_n in ["19", "21"] {
        let bad = with_work_factor(&c, log_n);
        let t = Instant::now();
        let e = decrypt(&bad, "pw").unwrap_err().to_string();
        assert!(
            t.elapsed() < Duration::from_millis(500),
            "{:?}",
            t.elapsed()
        );
        assert!(e.contains(log_n) && e.contains("18"), "{e}");
        assert!(e.contains("work factor"), "{e}");
    }
}

#[test]
fn non_passphrase_age_file_refused() {
    // Same file with its stanza relabelled as an X25519 recipient.
    let c = v2(b"x", "pw");
    let x = with_stanza_line(&c, |salt, _| {
        format!("-> X25519 {salt}AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")
    });
    assert_eq!(detect(&x), Some(Format::V2));
    let e = decrypt(&x, "pw").unwrap_err().to_string();
    assert_eq!(e, "age file is not passphrase-encrypted");
}

#[test]
fn v1_still_decrypts() {
    let c = encrypt_with_salt(b"{\"secret\":1}", "pw", *b"saltsalt");
    assert!(STANDARD.decode(&c).unwrap().starts_with(MAGIC));
    assert_eq!(detect(&c), Some(Format::V1));
    assert_eq!(&*decrypt(&c, "pw").unwrap(), b"{\"secret\":1}");
    let r = encrypt_v1(b"rand", "pw");
    assert_eq!(&*decrypt(&r, "pw").unwrap(), b"rand");
}

#[test]
fn legacy_still_decrypts() {
    let c = encrypt_legacy(b"old", "pw");
    assert_eq!(detect(&c), Some(Format::Legacy));
    assert_eq!(&*decrypt(&c, "pw").unwrap(), b"old");
}
