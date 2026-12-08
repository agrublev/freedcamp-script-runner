//! File encryption for `fsr encrypt` / `fsr decrypt` / `fsr encryption`.
//!
//! Three formats, told apart by [`detect`]; each is decrypted only by its own
//! code (no fallback from one format to another):
//!
//! * **v2** (written by [`encrypt`]): a standard age v1 passphrase file in ASCII
//!   armor: scrypt (N=2^[`ENCRYPT_LOG_N`], r=8, p=1) + ChaCha20-Poly1305,
//!   authenticated. Contains no fsr-specific bytes, so `age -d` decrypts it.
//!   Files asking for more than 2^[`MAX_LOG_N`] are refused before scrypt runs.
//! * **v1** (decrypt only; old default): base64("Salted__" ‖ 8-byte salt ‖
//!   AES-256-CBC(PKCS7)), key/IV from OpenSSL `EVP_BytesToKey(MD5, 1 iteration)`,
//!   as `openssl enc -aes-256-cbc -salt -base64 -md md5` and CryptoJS produce.
//!   Unauthenticated, with a weak KDF.
//! * **legacy** (decrypt only): hex AES-192-CBC, key = scrypt(pw, "salt", 24)
//!   with Node's defaults (N=16384, r=8, p=1), IV = 16 zero bytes.

use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use age::armor::{ArmoredReader, ArmoredWriter, Format as ArmorFormat};
use age::secrecy::SecretString;
use anyhow::{Result, anyhow};
use base64::{Engine, engine::general_purpose::STANDARD};
use md5::{Digest, Md5};
use rand::RngCore;
use std::io::{Read, Write};
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 8] = b"Salted__";
const BOM: char = '\u{FEFF}';
const WRONG_PASSWORD: &str = "Decryption failed — wrong password or corrupted file";

/// First line of an armored age file; the only marker of a v2 file.
pub const ARMOR_BEGIN: &str = "-----BEGIN AGE ENCRYPTED FILE-----";
/// scrypt work factor (log2 N) for new files: N=2^18, r=8 → 256 MiB.
pub const ENCRYPT_LOG_N: u8 = 18;
/// Largest scrypt work factor accepted from a file; higher is refused before scrypt runs.
pub const MAX_LOG_N: u8 = 18;

/// The on-disk format of an encrypted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// age v1 passphrase file, ASCII-armored (current default).
    V2,
    /// OpenSSL/CryptoJS `Salted__` base64, AES-256-CBC (old default).
    V1,
    /// Hex AES-192-CBC with a fixed scrypt salt (oldest).
    Legacy,
}

/// `text` without a leading UTF-8 BOM and leading whitespace.
fn strip_lead(text: &str) -> &str {
    text.trim_start_matches(BOM).trim_start()
}

/// Which format `text` is in, or `None` when it is none of them.
pub fn detect(text: &str) -> Option<Format> {
    let t = strip_lead(text);
    if t.starts_with(ARMOR_BEGIN) {
        return Some(Format::V2);
    }
    let raw: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    if let Ok(data) = STANDARD.decode(&raw)
        && data.len() >= 16
        && &data[..8] == MAGIC
    {
        return Some(Format::V1);
    }
    let h = t.trim();
    if !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(Format::Legacy);
    }
    None
}

/// Encrypt `plain` in the current default format (v2, age armor).
pub fn encrypt(plain: &[u8], password: &str) -> Result<String> {
    encrypt_v2(plain, password, ENCRYPT_LOG_N)
}

/// Decrypt any supported format. Each format goes only to its own decryptor.
pub fn decrypt(text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    match detect(text) {
        Some(Format::V2) => decrypt_v2(strip_lead(text), password),
        Some(Format::V1) => decrypt_v1(text, password),
        Some(Format::Legacy) => decrypt_legacy(text.trim_start_matches(BOM).trim(), password),
        None => Err(anyhow!(
            "Not an fsr-encrypted file (not age armor, Salted__ base64 or legacy hex)"
        )),
    }
}

/// v2 writer with an explicit work factor. Tests use a low `log_n`.
#[doc(hidden)]
pub fn encrypt_v2(plain: &[u8], password: &str, log_n: u8) -> Result<String> {
    let mut r = age::scrypt::Recipient::new(SecretString::from(password.to_owned()));
    r.set_work_factor(log_n);
    let enc = age::Encryptor::with_recipients(std::iter::once(&r as &dyn age::Recipient))
        .map_err(|e| anyhow!("age encrypt: {e}"))?;
    let mut out = Vec::with_capacity(plain.len() * 4 / 3 + 400);
    let armor = ArmoredWriter::wrap_output(&mut out, ArmorFormat::AsciiArmor)?;
    let mut w = enc.wrap_output(armor)?;
    w.write_all(plain)?;
    w.finish()?.finish()?;
    Ok(String::from_utf8(out)?)
}

/// Decrypt an armored age passphrase file (leading BOM/whitespace already removed).
pub fn decrypt_v2(text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    if !text.starts_with(ARMOR_BEGIN) {
        return Err(anyhow!("Not an age armored file"));
    }
    let dec =
        age::Decryptor::new_buffered(ArmoredReader::new(text.as_bytes())).map_err(age_error)?;
    if !dec.is_scrypt() {
        return Err(anyhow!("age file is not passphrase-encrypted"));
    }
    let mut id = age::scrypt::Identity::new(SecretString::from(password.to_owned()));
    id.set_max_work_factor(MAX_LOG_N);
    let mut rd = dec
        .decrypt(std::iter::once(&id as &dyn age::Identity))
        .map_err(age_error)?;
    // The plaintext is shorter than the armored text: sized once, the buffer
    // never reallocates, so no un-wiped copy of the plaintext is left behind.
    let mut buf = Zeroizing::new(Vec::with_capacity(text.len()));
    rd.read_to_end(&mut buf)
        .map_err(|_| anyhow!(WRONG_PASSWORD))?;
    Ok(buf)
}

fn age_error(e: age::DecryptError) -> anyhow::Error {
    use age::DecryptError as E;
    match e {
        E::ExcessiveWork { required, .. } => anyhow!(
            "Refusing to decrypt: the file asks for scrypt work factor {required} \
             (N=2^{required}), the maximum is {MAX_LOG_N} (N=2^{MAX_LOG_N})"
        ),
        E::DecryptionFailed | E::InvalidMac | E::KeyDecryptionFailed | E::NoMatchingKeys => {
            anyhow!(WRONG_PASSWORD)
        }
        other => anyhow!("{WRONG_PASSWORD} ({other})"),
    }
}

fn evp_bytes_to_key(password: &[u8], salt: &[u8]) -> Zeroizing<[u8; 48]> {
    let mut out = Zeroizing::new([0u8; 48]);
    let mut prev: Vec<u8> = Vec::new();
    let mut filled = 0;
    while filled < 48 {
        let mut h = Md5::new();
        h.update(&prev);
        h.update(password);
        h.update(salt);
        let block = h.finalize();
        let n = (48 - filled).min(16);
        out[filled..filled + n].copy_from_slice(&block[..n]);
        filled += n;
        prev.zeroize();
        prev = block.to_vec();
    }
    prev.zeroize();
    out
}

/// v1 writer with a fixed salt — tests and fixtures only.
#[doc(hidden)]
pub fn encrypt_with_salt(plain: &[u8], password: &str, salt: [u8; 8]) -> String {
    let kv = evp_bytes_to_key(password.as_bytes(), &salt);
    let ct = cbc::Encryptor::<aes::Aes256>::new_from_slices(&kv[..32], &kv[32..48])
        .expect("fixed key/iv sizes")
        .encrypt_padded_vec_mut::<Pkcs7>(plain);
    let mut buf = Vec::with_capacity(16 + ct.len());
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&salt);
    buf.extend_from_slice(&ct);
    STANDARD.encode(buf)
}

/// v1 writer (old default, random salt) — tests and fixtures only.
#[doc(hidden)]
pub fn encrypt_v1(plain: &[u8], password: &str) -> String {
    let mut salt = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    encrypt_with_salt(plain, password, salt)
}

fn decrypt_v1(text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    let raw: String = strip_lead(text)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let data = STANDARD
        .decode(&raw)
        .ok()
        .filter(|d| d.len() >= 16 && &d[..8] == MAGIC)
        .ok_or_else(|| anyhow!("Not a Salted__ base64 file"))?;
    let kv = evp_bytes_to_key(password.as_bytes(), &data[8..16]);
    cbc::Decryptor::<aes::Aes256>::new_from_slices(&kv[..32], &kv[32..48])
        .expect("fixed key/iv sizes")
        .decrypt_padded_vec_mut::<Pkcs7>(&data[16..])
        .map(Zeroizing::new)
        .map_err(|_| anyhow!(WRONG_PASSWORD))
}

pub fn decrypt_legacy(hex_text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    let data = hex::decode(hex_text.trim())
        .map_err(|_| anyhow!("Not an fsr-encrypted file (invalid legacy hex)"))?;
    let mut key = Zeroizing::new([0u8; 24]);
    let params = scrypt::Params::new(14, 8, 1, 24).expect("valid scrypt params");
    scrypt::scrypt(password.as_bytes(), b"salt", &params, &mut key[..])
        .map_err(|e| anyhow!("scrypt: {e}"))?;
    cbc::Decryptor::<aes::Aes192>::new_from_slices(&key[..], &[0u8; 16])
        .expect("fixed key/iv sizes")
        .decrypt_padded_vec_mut::<Pkcs7>(&data)
        .map(Zeroizing::new)
        .map_err(|_| anyhow!(WRONG_PASSWORD))
}

/// Legacy encrypt — only used by tests to produce fixtures.
#[doc(hidden)]
pub fn encrypt_legacy(plain: &[u8], password: &str) -> String {
    let mut key = [0u8; 24];
    scrypt::scrypt(
        password.as_bytes(),
        b"salt",
        &scrypt::Params::new(14, 8, 1, 24).unwrap(),
        &mut key,
    )
    .unwrap();
    let ct = cbc::Encryptor::<aes::Aes192>::new_from_slices(&key, &[0u8; 16])
        .unwrap()
        .encrypt_padded_vec_mut::<Pkcs7>(plain);
    hex::encode(ct)
}

#[cfg(test)]
#[path = "crypto_tests.rs"]
mod tests;
