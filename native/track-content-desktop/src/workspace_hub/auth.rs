use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{HubError, HubResult};

pub fn hash_secret(secret: &str, salt: &str) -> HubResult<String> {
    validate_secret(secret)?;
    if salt.trim().is_empty() {
        return Err(HubError::new("invalid_secret", "Le sel de sécurité est requis."));
    }

    let initial = format!("{salt}:{secret}");
    let mut digest = Sha256::digest(initial.as_bytes()).to_vec();
    for _ in 1..100_000 {
        let mut hasher = Sha256::new();
        hasher.update(&digest);
        hasher.update(b":");
        hasher.update(salt.as_bytes());
        digest = hasher.finalize().to_vec();
    }
    Ok(hex_digest(&digest))
}

pub fn verify_secret(secret: &str, salt: &str, expected_hex: &str) -> bool {
    let Ok(actual) = hash_secret(secret, salt) else {
        return false;
    };
    let actual = actual.as_bytes();
    let expected = expected_hex.as_bytes();
    let mut diff = (actual.len() ^ expected.len()) as u8;
    for index in 0..64 {
        diff |= actual[index] ^ expected.get(index).copied().unwrap_or_default();
    }
    diff == 0
}

pub(crate) fn new_salt() -> String {
    Uuid::new_v4().simple().to_string()
}

pub(crate) fn validate_secret(secret: &str) -> HubResult<()> {
    let length = secret.chars().count();
    if !(4..=128).contains(&length) {
        return Err(HubError::new(
            "invalid_secret",
            "Le code PIN ou mot de passe doit contenir entre 4 et 128 caractères.",
        ));
    }
    Ok(())
}

fn hex_digest(digest: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}
