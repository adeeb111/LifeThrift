//! The lock shared with the phone web app. Browsers only offer PBKDF2 and
//! AES-GCM natively (WebCrypto), so this format uses those and nothing else:
//!
//!   "LTPH" | ver 1 | kind | iterations u32 BE | salt 16 | iv 12 | AES-256-GCM(ciphertext+tag)
//!
//! The 38-byte header is the AAD, so kind, salt and iterations can't be swapped.
//! Kind 1 = summary written by the PC, kind 2 = receipt photo sealed on the phone.
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use rand_core::{OsRng, RngCore};
use zeroize::{Zeroize, Zeroizing};

use crate::{CryptoError, Result};

pub const MAGIC: &[u8; 4] = b"LTPH";
pub const HEADER: usize = 4 + 1 + 1 + 4 + 16 + 12;
/// OWASP's 2023 figure for PBKDF2-HMAC-SHA256. About a second on a phone.
pub const ITERATIONS: u32 = 600_000;
const MIN_ITER: u32 = 100_000;
const MAX_ITER: u32 = 5_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Summary = 1,
    Receipt = 2,
}

#[derive(Clone, Zeroize)]
#[zeroize(drop)]
pub struct PhoneKey {
    pub key: [u8; 32],
    pub salt: [u8; 16],
    pub iterations: u32,
}

impl PhoneKey {
    /// A new key from a passphrase, with a fresh salt.
    pub fn new(passphrase: &str) -> Self {
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        Self::derive(passphrase, salt, ITERATIONS)
    }

    pub fn derive(passphrase: &str, salt: [u8; 16], iterations: u32) -> Self {
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<sha2::Sha256>(passphrase.as_bytes(), &salt, iterations, &mut key);
        PhoneKey { key, salt, iterations }
    }

    /// Stored in the (encrypted) vault so the PC never keeps the passphrase.
    pub fn to_hex(&self) -> Zeroizing<String> {
        let mut b = Vec::with_capacity(52);
        b.extend_from_slice(&self.key);
        b.extend_from_slice(&self.salt);
        b.extend_from_slice(&self.iterations.to_be_bytes());
        let s = Zeroizing::new(hex::encode(&b));
        b.zeroize();
        s
    }

    pub fn from_hex(s: &str) -> Result<Self> {
        let b = Zeroizing::new(hex::decode(s).map_err(|_| CryptoError::Format("phone key".into()))?);
        if b.len() != 52 {
            return Err(CryptoError::Format("phone key".into()));
        }
        let mut k = PhoneKey { key: [0; 32], salt: [0; 16], iterations: 0 };
        k.key.copy_from_slice(&b[..32]);
        k.salt.copy_from_slice(&b[32..48]);
        k.iterations = u32::from_be_bytes([b[48], b[49], b[50], b[51]]);
        Ok(k)
    }
}

pub fn seal(k: &PhoneKey, kind: Kind, plain: &[u8]) -> Result<Vec<u8>> {
    let mut iv = [0u8; 12];
    OsRng.fill_bytes(&mut iv);
    let mut out = Vec::with_capacity(HEADER + plain.len() + 16);
    out.extend_from_slice(MAGIC);
    out.push(1);
    out.push(kind as u8);
    out.extend_from_slice(&k.iterations.to_be_bytes());
    out.extend_from_slice(&k.salt);
    out.extend_from_slice(&iv);
    let ct = Aes256Gcm::new((&k.key).into())
        .encrypt(Nonce::from_slice(&iv), Payload { msg: plain, aad: &out[..HEADER] })
        .map_err(|_| CryptoError::Format("seal".into()))?;
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Header fields, so the caller can see if its key's salt matches before deriving.
pub fn peek(data: &[u8]) -> Result<(Kind, [u8; 16], u32)> {
    if data.len() < HEADER + 16 || &data[..4] != MAGIC || data[4] != 1 {
        return Err(CryptoError::Format("not a LifeThrift phone file".into()));
    }
    let kind = match data[5] {
        1 => Kind::Summary,
        2 => Kind::Receipt,
        _ => return Err(CryptoError::Format("unknown kind".into())),
    };
    let iter = u32::from_be_bytes([data[6], data[7], data[8], data[9]]);
    if !(MIN_ITER..=MAX_ITER).contains(&iter) {
        return Err(CryptoError::Format("bad iterations".into()));
    }
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&data[10..26]);
    Ok((kind, salt, iter))
}

pub fn open(k: &PhoneKey, want: Kind, data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let (kind, salt, iter) = peek(data)?;
    if kind != want {
        return Err(CryptoError::Format("wrong kind of file".into()));
    }
    if salt != k.salt || iter != k.iterations {
        return Err(CryptoError::WrongSecret);
    }
    Aes256Gcm::new((&k.key).into())
        .decrypt(Nonce::from_slice(&data[26..HEADER]), Payload { msg: &data[HEADER..], aad: &data[..HEADER] })
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::WrongSecret)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast(p: &str) -> PhoneKey {
        PhoneKey::derive(p, [7; 16], MIN_ITER)
    }

    #[test]
    fn round_trip_and_tamper() {
        let k = fast("correct horse");
        let s = seal(&k, Kind::Summary, b"hello").unwrap();
        assert_eq!(&*open(&k, Kind::Summary, &s).unwrap(), b"hello");
        assert!(open(&k, Kind::Receipt, &s).is_err());
        assert!(open(&fast("wrong"), Kind::Summary, &s).is_err());
        let mut bad = s.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(open(&k, Kind::Summary, &bad).is_err());
        let mut hdr = s.clone();
        hdr[5] = 2; // kind is bound by the AAD
        assert!(open(&k, Kind::Receipt, &hdr).is_err());
        assert_eq!(PhoneKey::from_hex(&k.to_hex()).unwrap().key, k.key);
    }

    /// Same numbers as mobile/src/lock.test: PBKDF2 has to agree across Rust and WebCrypto.
    #[test]
    fn known_key() {
        let k = PhoneKey::derive("password", *b"saltsaltsaltsalt", MIN_ITER);
        assert_eq!(hex::encode(k.key), KNOWN);
    }
    pub const KNOWN: &str = "4fbf2d122fe6afc61a81e9f2fe393ab39f906a78ddddc797763c0e784857e9b4";
}

/// Cross-check with the phone's WebCrypto code: `LT_XCHECK=<dir> cargo test -p lt-crypto xcheck -- --ignored`
/// writes a summary there and opens any receipt the phone code sealed.
#[cfg(test)]
mod xcheck {
    use super::*;
    #[test]
    #[ignore = "manual cross-check with the phone's WebCrypto code: needs LT_XCHECK=<folder> (see the comment above)"]
    fn xcheck() {
        let dir = std::path::PathBuf::from(std::env::var("LT_XCHECK").unwrap());
        let k = PhoneKey::derive("correct horse", [9; 16], 100_000);
        std::fs::write(dir.join("LifeThrift.ltphone"), seal(&k, Kind::Summary, br#"{"hello":"from rust"}"#).unwrap()).unwrap();
        if let Ok(b) = std::fs::read(dir.join("r.ltreceipt")) {
            assert_eq!(&*open(&k, Kind::Receipt, &b).unwrap(), b"\xFF\xD8\xFFphoto from the phone");
            std::fs::write(dir.join("ok"), "ok").unwrap();
        }
    }
}
