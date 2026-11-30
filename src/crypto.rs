//! File encryption for `fsr encrypt` / `fsr decrypt`.
//!
//! **v2 (what fsr writes):** one line,
//! `fsr-v2$<log2 N>$<r>$<p>$<salt>$<nonce>$<ciphertext>` (base64 fields).
//! The key is scrypt(password, 16-byte salt) and the cipher is
//! XChaCha20-Poly1305 with a 24-byte nonce, so a wrong password or a changed
//! file is detected instead of producing garbage. The header is authenticated
//! too.
//!
//! **v1 (decrypt only):** base64("Salted__" ‖ 8-byte salt ‖ AES-256-CBC(PKCS7)),
//! key/IV from OpenSSL `EVP_BytesToKey(MD5, 1 iteration)`: what the Node CLI,
//! `openssl enc -aes-256-cbc -salt -base64 -md md5` and CryptoJS produce. It
//! has no integrity check and its key derivation is one round of MD5.
//!
//! **Legacy (decrypt only):** hex AES-192-CBC, key = scrypt(pw, "salt", 24)
//! with Node's defaults (N=16384, r=8, p=1), IV = 16 zero bytes.

use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use anyhow::{Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use md5::{Digest, Md5};
use rand::RngCore;
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 8] = b"Salted__";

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

/// v1 (Node CLI compatible). Kept for the compatibility tests and for
/// reading old files; fsr itself writes v2.
#[doc(hidden)]
pub fn encrypt_v1(plain: &[u8], password: &str) -> String {
    let mut salt = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    encrypt_with_salt(plain, password, salt)
}

pub const V2_PREFIX: &str = "fsr-v2$";
/// scrypt cost for new files: N = 2^17, r = 8, p = 1 (about 128 MB and a
/// fraction of a second per guess).
pub const V2_LOG_N: u8 = 17;
const V2_R: u32 = 8;
const V2_P: u32 = 1;
const WRONG: &str = "Decryption failed — wrong password or corrupted file";

fn v2_key(password: &str, salt: &[u8], log_n: u8, r: u32, p: u32) -> Result<Zeroizing<[u8; 32]>> {
    // A hostile file must not make fsr allocate gigabytes.
    if !(10..=22).contains(&log_n) || !(1..=16).contains(&r) || !(1..=4).contains(&p) {
        bail!("Not an fsr-encrypted file (unsupported key settings)");
    }
    let params = scrypt::Params::new(log_n, r, p, 32).map_err(|e| anyhow!("scrypt: {e}"))?;
    let mut key = Zeroizing::new([0u8; 32]);
    scrypt::scrypt(password.as_bytes(), salt, &params, &mut key[..])
        .map_err(|e| anyhow!("scrypt: {e}"))?;
    Ok(key)
}

fn v2_header(log_n: u8, salt: &[u8], nonce: &[u8]) -> String {
    format!(
        "{V2_PREFIX}{log_n}${V2_R}${V2_P}${}${}$",
        STANDARD.encode(salt),
        STANDARD.encode(nonce)
    )
}

/// v2 with explicit cost, salt and nonce (tests use a low cost).
#[doc(hidden)]
pub fn encrypt_v2_with(
    plain: &[u8],
    password: &str,
    log_n: u8,
    salt: [u8; 16],
    nonce: [u8; 24],
) -> String {
    let key = v2_key(password, &salt, log_n, V2_R, V2_P).expect("valid scrypt settings");
    let header = v2_header(log_n, &salt, &nonce);
    let ct = XChaCha20Poly1305::new(key.as_slice().into())
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: header.as_bytes(),
            },
        )
        .expect("encryption cannot fail for in-memory data");
    format!("{header}{}\n", STANDARD.encode(ct))
}

/// Encrypt in the current (v2) format.
pub fn encrypt(plain: &[u8], password: &str) -> String {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    encrypt_v2_with(plain, password, V2_LOG_N, salt, nonce)
}

pub fn is_v2(text: &str) -> bool {
    text.trim_start().starts_with(V2_PREFIX)
}

fn decrypt_v2(text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    let text = text.trim();
    let fields: Vec<&str> = text[V2_PREFIX.len()..].split('$').collect();
    let [log_n, r, p, salt, nonce, ct] = fields.as_slice() else {
        bail!("Not an fsr-encrypted file (damaged v2 header)");
    };
    let bad = || anyhow!("Not an fsr-encrypted file (damaged v2 header)");
    let (log_n, r, p): (u8, u32, u32) = (
        log_n.parse().map_err(|_| bad())?,
        r.parse().map_err(|_| bad())?,
        p.parse().map_err(|_| bad())?,
    );
    let salt = STANDARD.decode(salt).map_err(|_| bad())?;
    let nonce = STANDARD.decode(nonce).map_err(|_| bad())?;
    let ct = STANDARD.decode(ct).map_err(|_| bad())?;
    if nonce.len() != 24 || salt.len() < 8 {
        return Err(bad());
    }
    let key = v2_key(password, &salt, log_n, r, p)?;
    // Everything before the ciphertext is authenticated with it.
    let header = &text[..text.len() - fields[5].len()];
    XChaCha20Poly1305::new(key.as_slice().into())
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &ct,
                aad: header.as_bytes(),
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| anyhow!(WRONG))
}

/// Decrypt any format fsr ever wrote (v2, v1, legacy hex).
pub fn decrypt(text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    if is_v2(text) {
        return decrypt_v2(text, password);
    }
    let raw: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    match STANDARD.decode(&raw) {
        Ok(data) if data.len() >= 16 && &data[..8] == MAGIC => {
            let kv = evp_bytes_to_key(password.as_bytes(), &data[8..16]);
            cbc::Decryptor::<aes::Aes256>::new_from_slices(&kv[..32], &kv[32..48])
                .expect("fixed key/iv sizes")
                .decrypt_padded_vec_mut::<Pkcs7>(&data[16..])
                .map(Zeroizing::new)
                .map_err(|_| anyhow!("Decryption failed — wrong password or corrupted file"))
        }
        _ => decrypt_legacy(text.trim(), password),
    }
}

pub fn decrypt_legacy(hex_text: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    let data = hex::decode(hex_text.trim()).map_err(|_| {
        anyhow!("Not an fsr-encrypted file (neither Salted__ base64 nor legacy hex)")
    })?;
    let mut key = Zeroizing::new([0u8; 24]);
    let params = scrypt::Params::new(14, 8, 1, 24).expect("valid scrypt params");
    scrypt::scrypt(password.as_bytes(), b"salt", &params, &mut key[..])
        .map_err(|e| anyhow!("scrypt: {e}"))?;
    cbc::Decryptor::<aes::Aes192>::new_from_slices(&key[..], &[0u8; 16])
        .expect("fixed key/iv sizes")
        .decrypt_padded_vec_mut::<Pkcs7>(&data)
        .map(Zeroizing::new)
        .map_err(|_| anyhow!("Decryption failed — wrong password or corrupted file"))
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
mod tests {
    use super::*;
    #[test]
    fn v1_roundtrip() {
        let c = encrypt_v1(b"{\"secret\":1}", "pw");
        assert!(STANDARD.decode(&c).unwrap().starts_with(MAGIC));
        assert!(!is_v2(&c));
        assert_eq!(&*decrypt(&c, "pw").unwrap(), b"{\"secret\":1}");
        assert!(
            decrypt(&c, "wrong").is_err() || &*decrypt(&c, "wrong").unwrap() != b"{\"secret\":1}"
        );
    }
    fn v2(plain: &[u8], pw: &str) -> String {
        encrypt_v2_with(plain, pw, 10, [7; 16], [9; 24])
    }
    #[test]
    fn v2_roundtrip_and_wrong_password_is_always_an_error() {
        let c = v2(b"{\"secret\":1}", "pw");
        assert!(c.starts_with("fsr-v2$10$8$1$") && is_v2(&c), "{c}");
        assert_eq!(&*decrypt(&c, "pw").unwrap(), b"{\"secret\":1}");
        assert_eq!(
            &*decrypt(&format!("\n {c}\n"), "pw").unwrap(),
            b"{\"secret\":1}"
        );
        // v1 let about 1 wrong password in 256 through; v2 never does.
        for i in 0..300 {
            let e = decrypt(&c, &format!("wrong{i}")).unwrap_err();
            assert!(e.to_string().contains("wrong password"), "{e}");
        }
        assert_eq!(&*decrypt(&v2(b"", "pw"), "pw").unwrap(), b"");
    }
    #[test]
    fn v2_detects_tampering() {
        let c = v2(b"amount=100", "pw");
        let c = c.trim();
        let (head, ct) = c.rsplit_once('$').unwrap();
        let mut bytes = STANDARD.decode(ct).unwrap();
        bytes[0] ^= 1;
        let flipped = format!("{head}${}", STANDARD.encode(&bytes));
        assert!(decrypt(&flipped, "pw").is_err(), "changed ciphertext");
        let cheaper = c.replacen("fsr-v2$10$", "fsr-v2$11$", 1);
        assert!(decrypt(&cheaper, "pw").is_err(), "changed header");
        let truncated = &c[..c.len() - 8];
        assert!(decrypt(truncated, "pw").is_err());
    }
    #[test]
    fn v2_rejects_absurd_key_settings() {
        for bad in [
            "fsr-v2$40$8$1$AAAAAAAAAAAAAAAAAAAAAA==$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA$AAAA",
            "fsr-v2$10$999$1$AAAAAAAAAAAAAAAAAAAAAA==$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA$AAAA",
            "fsr-v2$10$8$1$AAAA$AAAA$AAAA",
            "fsr-v2$not-a-number",
        ] {
            let e = decrypt(bad, "pw").unwrap_err().to_string();
            assert!(e.contains("Not an fsr-encrypted file"), "{bad}: {e}");
        }
    }
    #[test]
    fn default_format_is_v2_with_fresh_salt_and_nonce() {
        // Same input twice gives different files.
        let (a, b) = (encrypt(b"x", "pw"), encrypt(b"x", "pw"));
        assert!(a.starts_with("fsr-v2$17$8$1$") && a != b, "{a}");
        assert_eq!(&*decrypt(&a, "pw").unwrap(), b"x");
    }
    #[test]
    fn legacy_roundtrip_and_detection() {
        let c = encrypt_legacy(b"old", "pw");
        assert_eq!(&*decrypt(&c, "pw").unwrap(), b"old");
    }
}
