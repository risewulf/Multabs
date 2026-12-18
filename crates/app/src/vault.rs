//! Secrets: the key that encrypts the saved sessions, and the assistant's API keys.
//! They live in the password store of the system (Windows Credential Manager, Keychain, Secret Service).

use base64::{Engine as _, engine::general_purpose::STANDARD};
use chacha20poly1305::{AeadCore, ChaCha20Poly1305, Key, KeyInit, aead::{Aead, OsRng}};
use std::path::Path;

const SERVICE: &str = "Multabs";
const NONCE: usize = 12;

fn entry(name: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, name).ok()
}

pub fn read(name: &str) -> Option<String> {
    entry(name)?.get_password().ok().filter(|s| !s.is_empty())
}

pub fn store(name: &str, secret: &str) -> bool {
    entry(name).is_some_and(|e| if secret.is_empty() { e.delete_credential().is_ok() } else { e.set_password(secret).is_ok() })
}

/// Encrypts the files that hold sessions.
pub struct Safe(ChaCha20Poly1305);

impl Safe {
    /// Some Linux systems have no password store. The key then sits next to the files, readable by
    /// its owner only, which is also what Chromium does there.
    pub fn open(folder: &Path) -> Self {
        let decode = |text: String| STANDARD.decode(text.trim()).ok().filter(|k| k.len() == 32);
        let file = folder.join("key");
        let name = format!("sessions {}", folder.display());
        let known = read(&name).and_then(decode).or_else(|| std::fs::read_to_string(&file).ok().and_then(decode));
        let key = known.unwrap_or_else(|| {
            let key = ChaCha20Poly1305::generate_key(&mut OsRng).to_vec();
            let text = STANDARD.encode(&key);
            let kept = store(&name, &text) && read(&name).as_deref() == Some(text.as_str());
            if !kept {
                let _ = crate::store::write(&file, text.as_bytes());
            }
            key
        });
        Self(ChaCha20Poly1305::new(Key::from_slice(&key)))
    }

    pub fn lock(&self, secret: &[u8]) -> Option<Vec<u8>> {
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let sealed = self.0.encrypt(&nonce, secret).ok()?;
        Some([nonce.as_slice(), &sealed].concat())
    }

    pub fn unlock(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        let (nonce, sealed) = bytes.split_at_checked(NONCE)?;
        self.0.decrypt(nonce.into(), sealed).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_locked_can_only_be_read_back_intact() {
        let safe = Safe(ChaCha20Poly1305::new(&ChaCha20Poly1305::generate_key(&mut OsRng)));
        let mut sealed = safe.lock(b"session").unwrap();
        assert!(!sealed.windows(7).any(|w| w == b"session"));
        assert_eq!(safe.unlock(&sealed).unwrap(), b"session");
        *sealed.last_mut().unwrap() ^= 1;
        assert_eq!(safe.unlock(&sealed), None);
        assert_eq!(safe.unlock(b"short"), None);
    }
}
