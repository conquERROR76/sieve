use base64::{engine::general_purpose::STANDARD, Engine};
use ring::{digest, signature};
use serde::{Deserialize, Serialize};

pub const MAX_SETUP: u64 = 64 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub build: u16,
    pub bytes: u64,
    pub sha256: String,
    pub signature: String,
}

impl Release {
    pub fn filename(&self) -> String {
        "SieveSetup-v1.exe".to_string()
    }

    pub fn message(&self) -> String {
        format!(
            "Sieve-update-1\n{}\n{}\n{}\n{}\n",
            self.build,
            self.filename(),
            self.bytes,
            self.sha256
        )
    }

    pub fn verify(&self, public: &[u8]) -> Result<(), String> {
        if self.build == 0
            || !(1..=MAX_SETUP).contains(&self.bytes)
            || self.sha256.len() != 64
            || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Güncelleme bilgileri geçersiz.".into());
        }
        let sig = STANDARD
            .decode(&self.signature)
            .map_err(|_| "İmza biçimi hatalı.")?;
        signature::UnparsedPublicKey::new(&signature::ED25519, public)
            .verify(self.message().as_bytes(), &sig)
            .map_err(|_| "Sieve güncelleme imzası doğrulanamadı.".into())
    }

    #[allow(dead_code)]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        self.bytes == bytes.len() as u64 && self.sha256 == sha256(bytes)
    }
}

#[allow(dead_code)]
pub fn sha256(bytes: &[u8]) -> String {
    digest::digest(&digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
