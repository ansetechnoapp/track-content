//! Couche HTTP commune des connecteurs créatifs : client borné, multipart pur Rust, et la
//! frontière réseau [`EphemeralTransport`] que les tests remplacent.

use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use crate::editing_studio::asset_vault::b2_backup::sha1_hex;

const MAX_RESPONSE_BYTES: u64 = 64 * 1024 * 1024;
const HTTP_TIMEOUT: Duration = Duration::from_secs(60);
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(15);
pub(super) const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
pub(super) const JPEG_MAGIC: &[u8] = b"\xff\xd8\xff";

/// Une seule dépense à la fois : deux appels simultanés ne peuvent pas franchir le même plafond.
pub(super) static SPEND_LOCK: Mutex<()> = Mutex::new(());

pub(super) fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TrackContentDesktop")
        .build()
        .map_err(|error| format!("Client HTTP indisponible : {error}"))
}

pub(super) fn read_body(response: reqwest::blocking::Response) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    response
        .take(MAX_RESPONSE_BYTES)
        .read_to_end(&mut body)
        .map_err(|_| "Réponse du fournisseur interrompue.".to_owned())?;
    Ok(body)
}

/// Corps `multipart/form-data` (RFC 7578) : champs texte, puis l'image.
pub(super) fn build_multipart_body(
    boundary: &str,
    fields: &[(&str, &str)],
    file_field: &str,
    filename: &str,
    image_bytes: &[u8],
) -> Vec<u8> {
    let filename: String = filename
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '_' | '-' => c,
            _ => '_',
        })
        .collect();
    let mime = if image_bytes.starts_with(PNG_MAGIC) {
        "image/png"
    } else if image_bytes.starts_with(JPEG_MAGIC) {
        "image/jpeg"
    } else {
        "application/octet-stream"
    };
    let mut head = String::new();
    for (name, value) in fields {
        head += &format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
    }
    head += &format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
    );
    let mut body = Vec::with_capacity(head.len() + image_bytes.len() + 64);
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(image_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// Champs signés d'un appel Cloudinary : paramètres triés, puis `api_key` et `signature`
/// (SHA-1 de `a=1&b=2…` suivi de l'API Secret, qui n'est donc jamais transmis).
pub(super) fn sign_cloudinary_fields(
    params: &[(&'static str, &str)],
    timestamp: i64,
    api_key: &str,
    api_secret: &str,
) -> Vec<(&'static str, String)> {
    let mut fields: Vec<(&'static str, String)> = params
        .iter()
        .map(|(name, value)| (*name, (*value).to_owned()))
        .collect();
    fields.push(("timestamp", timestamp.to_string()));
    fields.sort_unstable();
    let canonical: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let signature = sha1_hex(format!("{}{api_secret}", canonical.join("&")).as_bytes());
    fields.push(("api_key", api_key.to_owned()));
    fields.push(("signature", signature));
    fields
}

/// Fichier temporaire à supprimer. Porte des secrets : ni `Debug` ni `Serialize`.
pub struct RemoteFile {
    pub url: String,
    /// ImageKit seulement : Cloudinary s'authentifie par la signature du formulaire.
    pub auth: Option<(String, String)>,
    /// Cloudinary : formulaire signé `image/destroy`. Vide pour ImageKit : simple `DELETE`.
    pub form: Vec<(&'static str, String)>,
}

pub struct RemoteReply {
    pub status: u16,
    /// ImageKit répond 200 avec une page d'attente tant que l'IA travaille.
    pub pending: bool,
    pub detail: Option<String>,
    pub body: Vec<u8>,
}

pub trait EphemeralTransport {
    fn upload(
        &self,
        url: &str,
        auth: Option<(&str, &str)>,
        boundary: &str,
        body: Vec<u8>,
    ) -> Result<Value, String>;
    fn fetch(&self, url: &str) -> Result<RemoteReply, String>;
    fn remove(&self, file: &RemoteFile) -> Result<(), String>;
    fn wait(&self, delay: Duration);
}

pub struct HttpTransport(reqwest::blocking::Client);

impl HttpTransport {
    pub fn new() -> Result<Self, String> {
        http_client().map(Self)
    }
}

fn network_error(error: reqwest::Error) -> String {
    format!("connexion impossible ({})", error.without_url())
}

pub(super) fn status_error(status: u16, detail: Option<&str>) -> String {
    let reason = match status {
        401 | 403 => "accès refusé, vérifiez les clés dans Paramètres → Connexions & Clés API",
        402 => "quota gratuit épuisé chez le fournisseur",
        413 => "image trop lourde",
        420 | 429 => "limite de requêtes atteinte, réessayez plus tard",
        _ => "réponse inattendue",
    };
    let detail = detail.map_or(String::new(), |text| format!(" [{text}]"));
    format!("{reason} (HTTP {status}){detail}")
}

impl EphemeralTransport for HttpTransport {
    fn upload(
        &self,
        url: &str,
        auth: Option<(&str, &str)>,
        boundary: &str,
        body: Vec<u8>,
    ) -> Result<Value, String> {
        let mut request = self.0.post(url);
        if let Some((user, password)) = auth {
            request = request.basic_auth(user, Some(password));
        }
        let response = request
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(body)
            .send()
            .map_err(network_error)?;
        if !response.status().is_success() {
            // Le corps n'est pas cité : il peut reprendre une clé.
            return Err(status_error(response.status().as_u16(), None));
        }
        serde_json::from_slice(&read_body(response)?)
            .map_err(|_| "réponse d'envoi illisible".to_owned())
    }

    fn fetch(&self, url: &str) -> Result<RemoteReply, String> {
        let response = self.0.get(url).send().map_err(network_error)?;
        let header = |name: &str| {
            let value = response.headers().get(name)?;
            value
                .to_str()
                .ok()
                .map(|text| text.chars().take(160).collect::<String>())
        };
        Ok(RemoteReply {
            status: response.status().as_u16(),
            pending: header("is-intermediate-response").as_deref() == Some("true"),
            detail: header("x-cld-error"),
            body: read_body(response)?,
        })
    }

    fn remove(&self, file: &RemoteFile) -> Result<(), String> {
        let mut request = if file.form.is_empty() {
            self.0.delete(&file.url)
        } else {
            self.0.post(&file.url).form(&file.form)
        };
        if let Some((user, password)) = &file.auth {
            request = request.basic_auth(user, Some(password));
        }
        let response = request
            .timeout(CLEANUP_TIMEOUT)
            .send()
            .map_err(network_error)?;
        match response.status().as_u16() {
            200..=299 | 404 => Ok(()),
            status => Err(status_error(status, None)),
        }
    }

    fn wait(&self, delay: Duration) {
        std::thread::sleep(delay);
    }
}
