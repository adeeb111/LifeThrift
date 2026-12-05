//! LifeThrift key management. Only audited RustCrypto / dalek primitives are used:
//! XChaCha20-Poly1305 (AEAD), Argon2id (passphrase stretching), Ed25519 (signatures),
//! X25519 (key agreement). Nothing custom. Needs an outside review before we call
//! it production-grade; until then sync is labelled "preview" in the app.

pub mod phone;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("wrong passphrase or recovery key")]
    WrongSecret,
    #[error("data was changed or doesn't belong to this vault")]
    Tampered,
    #[error("bad signature")]
    BadSignature,
    #[error("invitation expired or already used")]
    InvitationInvalid,
    #[error("format: {0}")]
    Format(String),
}

pub type Result<T> = std::result::Result<T, CryptoError>;

/// The 32-byte key that opens the vault database. Lives in memory only while unlocked.
#[derive(Clone, Zeroize)]
#[zeroize(drop)]
pub struct VaultKey(pub [u8; 32]);

impl VaultKey {
    pub fn generate() -> Self {
        let mut k = [0u8; 32];
        OsRng.fill_bytes(&mut k);
        VaultKey(k)
    }
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KdfParams {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
    pub salt_b64: String,
}

impl KdfParams {
    /// ~0.5-1 s on a typical laptop. Stored with the wrap so it can be raised later.
    pub fn new_default() -> Self {
        KdfParams { m_kib: 64 * 1024, t: 3, p: 1, salt_b64: B64.encode(random::<16>()) }
    }

    /// Settings read from a backup or sync file are untrusted: a crafted file could
    /// ask for 4 GB of memory or a million passes and freeze the machine.
    pub fn check(&self) -> Result<()> {
        let salt_len = B64.decode(&self.salt_b64).map(|s| s.len()).unwrap_or(0);
        let ok = (8 * 1024..=1024 * 1024).contains(&self.m_kib) && (1..=10).contains(&self.t) && (1..=8).contains(&self.p) && (16..=64).contains(&salt_len);
        if ok { Ok(()) } else { Err(CryptoError::Format("key settings out of the allowed range".into())) }
    }

    fn derive(&self, secret: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
        self.check()?;
        let params = Params::new(self.m_kib, self.t, self.p, Some(32)).map_err(|e| CryptoError::Format(e.to_string()))?;
        let salt = B64.decode(&self.salt_b64).map_err(|e| CryptoError::Format(e.to_string()))?;
        let mut out = Zeroizing::new([0u8; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(secret, &salt, out.as_mut())
            .map_err(|e| CryptoError::Format(e.to_string()))?;
        Ok(out)
    }
}

/// The vault key, encrypted under a key derived from a passphrase or recovery secret.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WrappedKey {
    pub label: String,
    pub kdf: KdfParams,
    pub nonce_b64: String,
    pub ct_b64: String,
}

const WRAP_AAD: &[u8] = b"lifethrift/vault-key/v1";

pub fn wrap(key: &VaultKey, secret: &[u8], label: &str) -> Result<WrappedKey> {
    let kdf = KdfParams::new_default();
    let kek = kdf.derive(secret)?;
    let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
    let nonce = random::<24>();
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: &key.0, aad: WRAP_AAD })
        .map_err(|_| CryptoError::Format("encrypt".into()))?;
    Ok(WrappedKey { label: label.into(), kdf, nonce_b64: B64.encode(nonce), ct_b64: B64.encode(ct) })
}

pub fn unwrap(w: &WrappedKey, secret: &[u8]) -> Result<VaultKey> {
    let kek = w.kdf.derive(secret)?;
    let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
    let nonce = B64.decode(&w.nonce_b64).map_err(|e| CryptoError::Format(e.to_string()))?;
    let ct = B64.decode(&w.ct_b64).map_err(|e| CryptoError::Format(e.to_string()))?;
    if nonce.len() != 24 {
        return Err(CryptoError::Format("nonce".into()));
    }
    let pt = Zeroizing::new(
        cipher
            .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: WRAP_AAD })
            .map_err(|_| CryptoError::WrongSecret)?,
    );
    let k: [u8; 32] = pt.as_slice().try_into().map_err(|_| CryptoError::Format("key length".into()))?;
    Ok(VaultKey(k))
}

/// 160 random bits shown as 8 groups of 4 (base32, with 0/1 standing in for O/I/L): easy to write on paper.
/// e.g. "7KQ2-M9XA-..." There is no server reset: lose this and the passphrase, and the data is gone.
pub fn new_recovery_secret() -> Zeroizing<String> {
    let enc = data_encoding::BASE32_NOPAD.encode(&random::<20>());
    let s: String = enc
        .chars()
        .map(|c| match c { 'I' => '1', 'L' => '1', 'O' => '0', x => x })
        .collect::<Vec<_>>()
        .chunks(4)
        .take(8)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-");
    Zeroizing::new(s)
}

/// Accepts the secret typed loosely: lowercase, spaces, missing dashes, O/0 and I/1 confusion.
pub fn normalize_recovery(input: &str) -> Zeroizing<String> {
    let clean: String = input
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c { 'O' => '0', 'I' | 'L' => '1', x => x })
        .collect();
    Zeroizing::new(clean.chars().collect::<Vec<_>>().chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-"))
}

// ---------------------------------------------------------------- devices

/// Each device has its own identity. The private half never leaves the device.
pub struct DeviceIdentity {
    pub signing: SigningKey,
    pub agreement: x25519_dalek::StaticSecret,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DevicePublic {
    pub device_id: String,
    pub name: String,
    pub verify_b64: String,
    pub agree_b64: String,
}

impl DeviceIdentity {
    pub fn generate() -> Self {
        DeviceIdentity {
            signing: SigningKey::generate(&mut OsRng),
            agreement: x25519_dalek::StaticSecret::random_from_rng(OsRng),
        }
    }

    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut v = Zeroizing::new(Vec::with_capacity(64));
        v.extend_from_slice(&self.signing.to_bytes());
        v.extend_from_slice(self.agreement.as_bytes());
        v
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self> {
        if b.len() != 64 {
            return Err(CryptoError::Format("device key length".into()));
        }
        let s: [u8; 32] = b[..32].try_into().unwrap_or([0; 32]);
        let a: [u8; 32] = b[32..].try_into().unwrap_or([0; 32]);
        Ok(DeviceIdentity { signing: SigningKey::from_bytes(&s), agreement: x25519_dalek::StaticSecret::from(a) })
    }

    pub fn public(&self, name: &str) -> DevicePublic {
        let verify = self.signing.verifying_key().to_bytes();
        DevicePublic {
            device_id: hex::encode(&Sha256::digest(verify)[..8]),
            name: name.into(),
            verify_b64: B64.encode(verify),
            agree_b64: B64.encode(x25519_dalek::PublicKey::from(&self.agreement).as_bytes()),
        }
    }

    pub fn sign(&self, msg: &[u8]) -> String {
        B64.encode(self.signing.sign(msg).to_bytes())
    }
}

pub fn verify(public: &DevicePublic, msg: &[u8], sig_b64: &str) -> Result<()> {
    let vk_bytes: [u8; 32] = B64.decode(&public.verify_b64).ok().and_then(|v| v.try_into().ok()).ok_or(CryptoError::BadSignature)?;
    let vk = VerifyingKey::from_bytes(&vk_bytes).map_err(|_| CryptoError::BadSignature)?;
    let sig_bytes: [u8; 64] = B64.decode(sig_b64).ok().and_then(|v| v.try_into().ok()).ok_or(CryptoError::BadSignature)?;
    vk.verify(msg, &Signature::from_bytes(&sig_bytes)).map_err(|_| CryptoError::BadSignature)
}

/// Short code both screens show during pairing. If they match, no one is in the middle.
pub fn pairing_code(a: &DevicePublic, b: &DevicePublic, nonce: &[u8]) -> String {
    let (x, y) = if a.verify_b64 <= b.verify_b64 { (a, b) } else { (b, a) };
    let mut h = Sha256::new();
    h.update(b"lifethrift/pairing/v1");
    h.update(x.verify_b64.as_bytes());
    h.update(x.agree_b64.as_bytes());
    h.update(y.verify_b64.as_bytes());
    h.update(y.agree_b64.as_bytes());
    h.update(nonce);
    let d = h.finalize();
    let n = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Give an approved device the vault key: encrypted to its X25519 key, signed by the approver.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyGrant {
    pub to_device: String,
    pub from_device: String,
    pub ephemeral_b64: String,
    pub nonce_b64: String,
    pub ct_b64: String,
    pub sig_b64: String,
}

fn grant_kek(shared: &[u8; 32], to: &str, from: &str) -> Zeroizing<[u8; 32]> {
    let mut h = Sha256::new();
    h.update(b"lifethrift/grant/v1");
    h.update(shared);
    h.update(to.as_bytes());
    h.update(from.as_bytes());
    Zeroizing::new(h.finalize().into())
}

pub fn grant_key(key: &VaultKey, from: &DeviceIdentity, from_pub: &DevicePublic, to: &DevicePublic) -> Result<KeyGrant> {
    let their: [u8; 32] = B64.decode(&to.agree_b64).ok().and_then(|v| v.try_into().ok()).ok_or(CryptoError::Format("peer key".into()))?;
    let eph = x25519_dalek::EphemeralSecret::random_from_rng(OsRng);
    let eph_pub = x25519_dalek::PublicKey::from(&eph);
    let shared = eph.diffie_hellman(&x25519_dalek::PublicKey::from(their));
    let kek = grant_kek(shared.as_bytes(), &to.device_id, &from_pub.device_id);
    let nonce = random::<24>();
    let ct = XChaCha20Poly1305::new(kek.as_ref().into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: &key.0, aad: to.device_id.as_bytes() })
        .map_err(|_| CryptoError::Format("encrypt".into()))?;
    let mut g = KeyGrant {
        to_device: to.device_id.clone(),
        from_device: from_pub.device_id.clone(),
        ephemeral_b64: B64.encode(eph_pub.as_bytes()),
        nonce_b64: B64.encode(nonce),
        ct_b64: B64.encode(ct),
        sig_b64: String::new(),
    };
    g.sig_b64 = from.sign(&grant_bytes(&g));
    Ok(g)
}

fn grant_bytes(g: &KeyGrant) -> Vec<u8> {
    format!("{}|{}|{}|{}|{}", g.to_device, g.from_device, g.ephemeral_b64, g.nonce_b64, g.ct_b64).into_bytes()
}

pub fn accept_grant(g: &KeyGrant, me: &DeviceIdentity, approver: &DevicePublic) -> Result<VaultKey> {
    verify(approver, &grant_bytes(g), &g.sig_b64)?;
    let eph: [u8; 32] = B64.decode(&g.ephemeral_b64).ok().and_then(|v| v.try_into().ok()).ok_or(CryptoError::Tampered)?;
    let shared = me.agreement.diffie_hellman(&x25519_dalek::PublicKey::from(eph));
    let kek = grant_kek(shared.as_bytes(), &g.to_device, &g.from_device);
    let nonce = B64.decode(&g.nonce_b64).map_err(|_| CryptoError::Tampered)?;
    let ct = B64.decode(&g.ct_b64).map_err(|_| CryptoError::Tampered)?;
    if nonce.len() != 24 {
        return Err(CryptoError::Tampered);
    }
    let pt = Zeroizing::new(
        XChaCha20Poly1305::new(kek.as_ref().into())
            .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: g.to_device.as_bytes() })
            .map_err(|_| CryptoError::Tampered)?,
    );
    Ok(VaultKey(pt.as_slice().try_into().map_err(|_| CryptoError::Tampered)?))
}

// ---------------------------------------------------------------- envelopes

/// An encrypted, signed sync event. The header is authenticated but readable so
/// devices can order and dedupe without decrypting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub vault_id: String,
    pub device_id: String,
    pub event_id: String,
    pub schema: u32,
    /// Key epoch. Bumps when a device is removed, so it can't read anything new.
    pub epoch: u32,
    pub lamport: i64,
    pub nonce_b64: String,
    pub ct_b64: String,
    pub sig_b64: String,
}

impl Envelope {
    fn header(&self) -> Vec<u8> {
        format!("lifethrift/env/v1|{}|{}|{}|{}|{}|{}", self.vault_id, self.device_id, self.event_id, self.schema, self.epoch, self.lamport).into_bytes()
    }

    fn signed_bytes(&self) -> Vec<u8> {
        let mut v = self.header();
        v.extend_from_slice(self.nonce_b64.as_bytes());
        v.extend_from_slice(self.ct_b64.as_bytes());
        v
    }
}

fn sync_key(vk: &VaultKey) -> Zeroizing<[u8; 32]> {
    let mut h = Sha256::new();
    h.update(b"lifethrift/sync-key/v1");
    h.update(vk.0);
    Zeroizing::new(h.finalize().into())
}

#[allow(clippy::too_many_arguments)]
pub fn seal(vk: &VaultKey, me: &DeviceIdentity, vault_id: &str, device_id: &str, event_id: &str, schema: u32, epoch: u32, lamport: i64, plaintext: &[u8]) -> Result<Envelope> {
    let mut e = Envelope {
        vault_id: vault_id.into(),
        device_id: device_id.into(),
        event_id: event_id.into(),
        schema,
        epoch,
        lamport,
        nonce_b64: String::new(),
        ct_b64: String::new(),
        sig_b64: String::new(),
    };
    let nonce = random::<24>();
    let key = sync_key(vk);
    let ct = XChaCha20Poly1305::new(key.as_ref().into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plaintext, aad: &e.header() })
        .map_err(|_| CryptoError::Format("encrypt".into()))?;
    e.nonce_b64 = B64.encode(nonce);
    e.ct_b64 = B64.encode(ct);
    e.sig_b64 = me.sign(&e.signed_bytes());
    Ok(e)
}

/// Verify the sender's signature first (so unknown devices are rejected), then decrypt.
pub fn open(vk: &VaultKey, e: &Envelope, sender: &DevicePublic, expected_vault: &str) -> Result<Zeroizing<Vec<u8>>> {
    if e.vault_id != expected_vault || e.device_id != sender.device_id {
        return Err(CryptoError::Tampered);
    }
    verify(sender, &e.signed_bytes(), &e.sig_b64)?;
    let nonce = B64.decode(&e.nonce_b64).map_err(|_| CryptoError::Tampered)?;
    let ct = B64.decode(&e.ct_b64).map_err(|_| CryptoError::Tampered)?;
    if nonce.len() != 24 {
        return Err(CryptoError::Tampered);
    }
    let key = sync_key(vk);
    XChaCha20Poly1305::new(key.as_ref().into())
        .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: &e.header() })
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::Tampered)
}

/// Encrypt an attachment blob (receipt image, PDF) for the sync folder.
pub fn seal_blob(vk: &VaultKey, id: &str, data: &[u8]) -> Result<Vec<u8>> {
    let nonce = random::<24>();
    let key = sync_key(vk);
    let mut out = nonce.to_vec();
    out.extend(
        XChaCha20Poly1305::new(key.as_ref().into())
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: data, aad: id.as_bytes() })
            .map_err(|_| CryptoError::Format("encrypt".into()))?,
    );
    Ok(out)
}

pub fn open_blob(vk: &VaultKey, id: &str, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if sealed.len() < 24 + 16 {
        return Err(CryptoError::Tampered);
    }
    let key = sync_key(vk);
    XChaCha20Poly1305::new(key.as_ref().into())
        .decrypt(XNonce::from_slice(&sealed[..24]), Payload { msg: &sealed[24..], aad: id.as_bytes() })
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::Tampered)
}

/// Random id that reveals nothing (object names in a cloud folder).
pub fn opaque_id() -> String {
    hex::encode(random::<16>())
}

/// HMAC-SHA256 of `msg` under a key derived from the vault key for one purpose (`label`).
/// Lets files kept outside the vault (the audit head) be checked: without the vault key
/// nobody can write a matching one.
pub fn vault_mac(key: &VaultKey, label: &str, msg: &[u8]) -> String {
    use hmac::{Hmac, Mac};
    use sha2::{Digest, Sha256};
    let sub = Sha256::new().chain_update(b"lifethrift-mac/").chain_update(label.as_bytes()).chain_update(key.0).finalize();
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(&sub).expect("any key length");
    m.update(msg);
    hex::encode(m.finalize().into_bytes())
}
