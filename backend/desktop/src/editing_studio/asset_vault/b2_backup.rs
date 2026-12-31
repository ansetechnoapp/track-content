//! Sauvegarde de `track-content.db` vers Backblaze B2 (API native v3).
//!
//! La copie locale est cohérente même pendant une écriture (`rusqlite::backup`), puis contrôlée
//! par `PRAGMA integrity_check`. En simulation, rien ne quitte la machine.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chacha20poly1305::{
    ChaCha20Poly1305, Nonce,
    aead::{Aead, AeadCore, KeyInit, OsRng},
};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use rusqlite::Connection;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::downloader::{http_client, parse_https_url};
use super::keyring::B2Credentials;
use super::manifest::percent_encode_path;

const AUTHORIZE_URL: &str = "https://api.backblazeb2.com/b2api/v3/b2_authorize_account";
const API_TIMEOUT: Duration = Duration::from_secs(120);
/// Débit d'envoi minimal supposé, pour borner la durée d'un envoi sans couper une ligne lente.
const MIN_UPLOAD_BYTES_PER_SEC: u64 = 64 * 1024;
/// B2 demande une nouvelle adresse d'envoi après un 401, 408, 429 ou 503.
const MAX_UPLOAD_ATTEMPTS: usize = 3;
pub const MAX_BACKUP_BYTES: u64 = 512 * 1024 * 1024;
pub const BACKUP_ENVELOPE_MAGIC: &[u8; 8] = b"TCB2ENC1";
const BACKUP_NONCE_LEN: usize = 12;
const BACKUP_TAG_LEN: usize = 16;

/// Chiffre un flux de sauvegarde SQLite en enveloppe AEAD ChaCha20-Poly1305 :
/// `TCB2ENC1 (8) || nonce (12) || ciphertext + tag (16)`.
pub fn encrypt_backup_bytes(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = ChaCha20Poly1305::new(key.into());
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| "Chiffrement de la sauvegarde B2 impossible.".to_owned())?;
    let mut envelope = Vec::with_capacity(BACKUP_ENVELOPE_MAGIC.len() + BACKUP_NONCE_LEN + ciphertext.len());
    envelope.extend_from_slice(BACKUP_ENVELOPE_MAGIC);
    envelope.extend_from_slice(&nonce);
    envelope.extend_from_slice(&ciphertext);
    Ok(envelope)
}

/// Déchiffre et authentifie une enveloppe AEAD `TCB2ENC1`.
pub fn decrypt_backup_bytes(key: &[u8; 32], envelope: &[u8]) -> Result<Vec<u8>, String> {
    let min_len = BACKUP_ENVELOPE_MAGIC.len() + BACKUP_NONCE_LEN + BACKUP_TAG_LEN;
    if envelope.len() < min_len {
        return Err("Enveloppe de sauvegarde B2 tronquée ou invalide.".to_owned());
    }
    if &envelope[..BACKUP_ENVELOPE_MAGIC.len()] != BACKUP_ENVELOPE_MAGIC {
        return Err("Format d'enveloppe de sauvegarde B2 inconnu.".to_owned());
    }
    let nonce_start = BACKUP_ENVELOPE_MAGIC.len();
    let body_start = nonce_start + BACKUP_NONCE_LEN;
    let nonce = Nonce::from_slice(&envelope[nonce_start..body_start]);
    let cipher = ChaCha20Poly1305::new(key.into());
    cipher
        .decrypt(nonce, &envelope[body_start..])
        .map_err(|_| "Déchiffrement de la sauvegarde B2 refusé (clé incorrecte ou données altérées).".to_owned())
}

/// SHA-1 (RFC 3174), exigé par B2 comme simple contrôle d'intégrité du transfert.
pub struct Sha1 {
    state: [u32; 5],
    pending: Vec<u8>,
    total_bytes: u64,
}

impl Default for Sha1 {
    fn default() -> Self {
        Self {
            state: [
                0x6745_2301,
                0xEFCD_AB89,
                0x98BA_DCFE,
                0x1032_5476,
                0xC3D2_E1F0,
            ],
            pending: Vec::with_capacity(64),
            total_bytes: 0,
        }
    }
}

impl Sha1 {
    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bytes += data.len() as u64;
        if !self.pending.is_empty() {
            let take = data.len().min(64 - self.pending.len());
            self.pending.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.pending.len() < 64 {
                return;
            }
            Self::compress(&mut self.state, &self.pending);
            self.pending.clear();
        }
        let blocks = data.chunks_exact(64);
        self.pending.extend_from_slice(blocks.remainder());
        for block in blocks {
            Self::compress(&mut self.state, block);
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_length = self.total_bytes.wrapping_mul(8);
        self.pending.push(0x80);
        while self.pending.len() % 64 != 56 {
            self.pending.push(0);
        }
        self.pending.extend_from_slice(&bit_length.to_be_bytes());
        for block in self.pending.chunks_exact(64) {
            Self::compress(&mut self.state, block);
        }
        self.state
            .iter()
            .map(|word| format!("{word:08x}"))
            .collect()
    }

    fn compress(state: &mut [u32; 5], block: &[u8]) {
        let mut words = [0u32; 80];
        for (word, bytes) in words.iter_mut().zip(block.chunks_exact(4)) {
            *word = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        for i in 16..80 {
            words[i] = (words[i - 3] ^ words[i - 8] ^ words[i - 14] ^ words[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = *state;
        for (round, word) in words.iter().enumerate() {
            let (mix, constant) = match round {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6_u32),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(mix)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = next;
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e]) {
            *slot = slot.wrapping_add(value);
        }
    }
}

pub fn sha1_hex(data: &[u8]) -> String {
    let mut hasher = Sha1::default();
    hasher.update(data);
    hasher.finalize_hex()
}

/// Copie locale prête à partir.
#[derive(Debug, Clone)]
pub struct BackupSnapshot {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub sha1: String,
}

/// `backups/track-content-YYYYMMDD-HHMMSS.sqlite`, en heure UTC.
pub fn backup_file_name(epoch_sec: i64) -> String {
    let at = time::OffsetDateTime::from_unix_timestamp(epoch_sec)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!(
        "backups/track-content-{:04}{:02}{:02}-{:02}{:02}{:02}.sqlite",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

fn ensure_backup_size(size_bytes: u64) -> Result<(), String> {
    if size_bytes > MAX_BACKUP_BYTES {
        return Err(format!(
            "La base pèse {} Mio, au-delà des 512 Mio autorisés. Lancez d'abord « storage compact ».",
            size_bytes / (1024 * 1024)
        ));
    }
    Ok(())
}

pub fn backup_sqlite_from_conn(
    conn: &Connection,
    dir: &Path,
    epoch_sec: i64,
) -> Result<BackupSnapshot, String> {
    backup_sqlite_from_conn_with_key(conn, dir, epoch_sec, None)
}

pub fn backup_sqlite_from_conn_with_key(
    conn: &Connection,
    dir: &Path,
    epoch_sec: i64,
    encryption_key: Option<&[u8; 32]>,
) -> Result<BackupSnapshot, String> {
    let sql = |error: rusqlite::Error| format!("Copie de la base impossible : {error}");
    let pragma = |name: &str| -> Result<u64, String> {
        conn.pragma_query_value(None, name, |row| row.get::<_, i64>(0))
            .map(|value| value.max(0) as u64)
            .map_err(sql)
    };
    ensure_backup_size(pragma("page_count")?.saturating_mul(pragma("page_size")?))?;

    let plain_path = dir.join("track-content.sqlite");
    let mut copy = Connection::open(&plain_path).map_err(sql)?;
    rusqlite::backup::Backup::new(conn, &mut copy)
        .and_then(|backup| backup.run_to_completion(2_000, Duration::from_millis(2), None))
        .map_err(sql)?;
    // La copie hérite du mode WAL : on revient à un fichier unique et complet.
    copy.pragma_update_and_check(None, "journal_mode", "DELETE", |row| {
        row.get::<_, String>(0)
    })
    .map_err(sql)?;
    let verdict: String = copy
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(sql)?;
    if verdict != "ok" {
        return Err(format!("La copie de la base est invalide : {verdict}"));
    }
    copy.close().map_err(|(_, error)| sql(error))?;

    let (path, file_name) = if let Some(key) = encryption_key {
        let plaintext = std::fs::read(&plain_path)
            .map_err(|error| format!("Lecture de la copie impossible : {error}"))?;
        let envelope = encrypt_backup_bytes(key, &plaintext)?;
        ensure_backup_size(envelope.len() as u64)?;
        let enc_path = dir.join("track-content.sqlite.tcenc");
        std::fs::write(&enc_path, &envelope)
            .map_err(|error| format!("Écriture de la copie chiffrée impossible : {error}"))?;
        let _ = std::fs::remove_file(&plain_path);
        (enc_path, format!("{}.tcenc", backup_file_name(epoch_sec)))
    } else {
        (plain_path, backup_file_name(epoch_sec))
    };

    let read = |error: std::io::Error| format!("Lecture de la copie impossible : {error}");
    let mut file = File::open(&path).map_err(read)?;
    let (mut sha256, mut sha1) = (Sha256::new(), Sha1::default());
    let mut size_bytes = 0u64;
    let mut block = vec![0u8; 64 * 1024];
    loop {
        let count = file.read(&mut block).map_err(read)?;
        if count == 0 {
            break;
        }
        size_bytes += count as u64;
        sha256.update(&block[..count]);
        sha1.update(&block[..count]);
    }
    ensure_backup_size(size_bytes)?;
    Ok(BackupSnapshot {
        path,
        file_name,
        size_bytes,
        sha256: format!("{:x}", sha256.finalize()),
        sha1: sha1.finalize_hex(),
    })
}

/// Adresse et jeton renvoyés par `b2_authorize_account` ou `b2_get_upload_url`.
pub struct B2Endpoint {
    pub url: String,
    pub token: String,
}

/// Les adresses viennent d'une réponse HTTP : elles doivent rester chez Backblaze. L'envoi se
/// fait sur `pod-….backblaze.com`, hors de la liste blanche des actifs.
fn backblaze_endpoint(url: Option<&str>, token: Option<&str>) -> Result<B2Endpoint, String> {
    let (Some(url), Some(token)) = (url, token) else {
        return Err("Réponse Backblaze B2 incomplète.".to_owned());
    };
    let (_, host) = parse_https_url(url)?;
    if !host.ends_with(".backblazeb2.com") && !host.ends_with(".backblaze.com") {
        return Err(format!("Adresse d'envoi Backblaze inattendue : {host}"));
    }
    Ok(B2Endpoint {
        url: url.trim_end_matches('/').to_owned(),
        token: token.to_owned(),
    })
}

pub fn parse_authorize_response(body: &Value) -> Result<B2Endpoint, String> {
    let api_url = body
        .pointer("/apiInfo/storageApi/apiUrl")
        .or_else(|| body.get("apiUrl"))
        .and_then(Value::as_str);
    backblaze_endpoint(
        api_url,
        body.get("authorizationToken").and_then(Value::as_str),
    )
}

pub fn parse_upload_url_response(body: &Value) -> Result<B2Endpoint, String> {
    backblaze_endpoint(
        body.get("uploadUrl").and_then(Value::as_str),
        body.get("authorizationToken").and_then(Value::as_str),
    )
}

/// Message actionnable, sans recopier la réponse brute du fournisseur.
pub fn classify_b2_error(status: u16, body: &str) -> String {
    let code = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value.get("code")?.as_str().map(str::to_owned))
        .filter(|code| code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .unwrap_or_default();
    if status == 403 && code.ends_with("cap_exceeded") {
        return format!(
            "Plafond gratuit Backblaze B2 atteint ({code}) : l'envoi est bloqué, sans facturation. Supprimez d'anciennes sauvegardes du bucket ou attendez minuit UTC."
        );
    }
    match status {
        401 | 403 => format!(
            "Accès refusé par Backblaze B2 (HTTP {status} {code}) : vérifiez keyId, appKey et bucketId dans Clés Coffre Cloud."
        ),
        _ => format!("Backblaze B2 a répondu HTTP {status} {code}."),
    }
}

fn is_retryable_upload(status: u16) -> bool {
    matches!(status, 401 | 408 | 429 | 500..=599)
}

fn read_json(response: reqwest::blocking::Response) -> Result<Value, String> {
    let status = response.status().as_u16();
    let body = response
        .text()
        .map_err(|error| format!("Réponse Backblaze B2 illisible : {}", error.without_url()))?;
    if status != 200 {
        return Err(classify_b2_error(status, &body));
    }
    serde_json::from_str(&body).map_err(|_| "Réponse Backblaze B2 illisible.".to_owned())
}

/// Envoie la copie. Renvoie l'identifiant B2 du fichier créé.
pub fn upload_snapshot(
    snapshot: &BackupSnapshot,
    credentials: &B2Credentials,
) -> Result<String, String> {
    let offline =
        |error: reqwest::Error| format!("Backblaze B2 injoignable : {}", error.without_url());
    let api = http_client(API_TIMEOUT)?;
    let basic = BASE64.encode(format!("{}:{}", credentials.key_id, credentials.app_key));
    let account = parse_authorize_response(&read_json(
        api.get(AUTHORIZE_URL)
            .header(AUTHORIZATION, format!("Basic {basic}"))
            .send()
            .map_err(offline)?,
    )?)?;

    let upload_budget =
        API_TIMEOUT + Duration::from_secs(snapshot.size_bytes / MIN_UPLOAD_BYTES_PER_SEC);
    let uploader = http_client(upload_budget)?;
    let mut last_error = String::new();
    for _ in 0..MAX_UPLOAD_ATTEMPTS {
        let target = parse_upload_url_response(&read_json(
            api.get(format!(
                "{}/b2api/v3/b2_get_upload_url?bucketId={}",
                account.url, credentials.bucket_id
            ))
            .header(AUTHORIZATION, &account.token)
            .send()
            .map_err(offline)?,
        )?)?;
        let file = File::open(&snapshot.path)
            .map_err(|error| format!("Lecture de la copie impossible : {error}"))?;
        let content_type = if snapshot.file_name.ends_with(".tcenc") {
            "application/octet-stream"
        } else {
            "application/x-sqlite3"
        };
        let sent = uploader
            .post(&target.url)
            .header(AUTHORIZATION, &target.token)
            .header("X-Bz-File-Name", percent_encode_path(&snapshot.file_name))
            .header(CONTENT_TYPE, content_type)
            .header("X-Bz-Content-Sha1", &snapshot.sha1)
            .header("X-Bz-Info-sha256", &snapshot.sha256)
            .body(reqwest::blocking::Body::sized(file, snapshot.size_bytes))
            .send();
        match sent {
            Ok(response) => {
                let retryable = is_retryable_upload(response.status().as_u16());
                match read_json(response) {
                    Ok(body) => {
                        return Ok(body
                            .get("fileId")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned());
                    }
                    Err(message) if retryable => last_error = message,
                    Err(message) => return Err(message),
                }
            }
            Err(error) => last_error = offline(error),
        }
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn sha1_pure_rust_matches_rfc3174_standard_test_vectors() {
        for (input, expected) in [
            ("", "da39a3ee5e6b4b0d3255bfef95601890afd80709"),
            ("abc", "a9993e364706816aba3e25717850c26c9cd0d89d"),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "84983e441c3bd26ebaae4aa1f95129e5e54670f1",
            ),
        ] {
            assert_eq!(sha1_hex(input.as_bytes()), expected);
        }
        let mut streamed = Sha1::default();
        [b'a'; 1_000_000]
            .chunks(37)
            .for_each(|chunk| streamed.update(chunk));
        assert_eq!(
            streamed.finalize_hex(),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
    }

    #[test]
    fn b2_authorize_and_upload_parsers_and_cap_exceeded_error_classification() {
        let v3 = json!({
            "authorizationToken": "jeton-compte",
            "apiInfo": { "storageApi": { "apiUrl": "https://api001.backblazeb2.com" } }
        });
        let account = parse_authorize_response(&v3).unwrap();
        assert_eq!(account.url, "https://api001.backblazeb2.com");
        assert_eq!(account.token, "jeton-compte");

        let upload = json!({
            "authorizationToken": "jeton-envoi",
            "uploadUrl": "https://pod-000-1005-03.backblaze.com/b2api/v3/b2_upload_file/abc"
        });
        assert_eq!(
            parse_upload_url_response(&upload).unwrap().token,
            "jeton-envoi"
        );
        let hijacked =
            json!({ "authorizationToken": "t", "uploadUrl": "https://pirate.example/x" });
        assert!(parse_upload_url_response(&hijacked).is_err());
        assert!(parse_authorize_response(&json!({})).is_err());

        for code in [
            "cap_exceeded",
            "storage_cap_exceeded",
            "transaction_cap_exceeded",
        ] {
            let message = classify_b2_error(403, &json!({ "code": code }).to_string());
            assert!(message.contains("Plafond gratuit"), "{message}");
        }
        let denied = classify_b2_error(401, r#"{"code":"unauthorized","message":"cle-secrete"}"#);
        assert!(denied.contains("Accès refusé") && !denied.contains("cle-secrete"));
    }

    #[test]
    fn b2_backup_aead_roundtrip_and_tamper_rejection() {
        let key = [0x42_u8; 32];
        let wrong_key = [0x24_u8; 32];
        let plaintext = b"SQLite format 3\0donnees-sensibles-workspace";

        let enc_a = encrypt_backup_bytes(&key, plaintext).expect("encrypt A");
        let enc_b = encrypt_backup_bytes(&key, plaintext).expect("encrypt B");
        assert!(enc_a.starts_with(BACKUP_ENVELOPE_MAGIC));
        assert_ne!(enc_a, enc_b, "chaque sauvegarde doit utiliser un nonce unique");
        assert_eq!(decrypt_backup_bytes(&key, &enc_a).expect("decrypt"), plaintext);
        assert_eq!(
            decrypt_backup_bytes(&key, &encrypt_backup_bytes(&key, b"").expect("empty")).expect("dec empty"),
            b""
        );

        let mut tampered = enc_a.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decrypt_backup_bytes(&key, &tampered).is_err());
        assert!(decrypt_backup_bytes(&wrong_key, &enc_a).is_err());

        let mut bad_magic = enc_a.clone();
        bad_magic[0] ^= 0xFF;
        assert!(decrypt_backup_bytes(&key, &bad_magic).is_err());
        assert!(decrypt_backup_bytes(&key, &enc_a[..16]).is_err());
    }

    #[test]
    fn backup_sqlite_from_conn_with_key_encrypts_and_roundtrips_snapshot() {
        let key = [0xA5_u8; 32];
        let src = Connection::open_in_memory().expect("in-memory sqlite");
        src.execute_batch("CREATE TABLE secrets (v TEXT); INSERT INTO secrets VALUES ('protege');")
            .expect("seed");
        let temp_dir = std::env::temp_dir().join(format!("tc_b2_aead_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).expect("mkdir");
        let snapshot = backup_sqlite_from_conn_with_key(&src, &temp_dir, 1_798_106_400, Some(&key))
            .expect("encrypted backup");
        assert!(snapshot.file_name.ends_with(".sqlite.tcenc"));
        assert_eq!(std::fs::read_dir(&temp_dir).expect("readdir").count(), 1);
        let encrypted = std::fs::read(&snapshot.path).expect("read enc");
        assert!(encrypted.starts_with(BACKUP_ENVELOPE_MAGIC));
        assert_eq!(snapshot.size_bytes, encrypted.len() as u64);
        assert_eq!(snapshot.sha1, sha1_hex(&encrypted));
        let decrypted = decrypt_backup_bytes(&key, &encrypted).expect("decrypt sqlite");
        let plain_check = temp_dir.join("restored.sqlite");
        std::fs::write(&plain_check, &decrypted).expect("write restored");
        let restored: String = Connection::open(&plain_check)
            .expect("open restored")
            .query_row("SELECT v FROM secrets", [], |row| row.get(0))
            .expect("query");
        assert_eq!(restored, "protege");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
