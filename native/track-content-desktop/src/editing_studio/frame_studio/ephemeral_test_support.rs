//! Support des tests éphémères : transport simulé, images et document de test.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};

use super::FrameCanvasDocument;
use super::cloud_http::*;
use super::creative_quota::CreativePaths;
use super::ephemeral_enhance::EnhanceFrameRequest;
use super::ephemeral_media::*;
use super::ops::{OpenFrameRequest, open_frame_document_at};
use crate::editing_studio::cloud_stt::chunker::TempDirCleanup;

/// 25 décembre 2026, 12:00 UTC.
pub(super) const NOW: i64 = 1_798_200_000;
pub(super) const DAY: i64 = 86_400;
pub(super) const SECRET: &str = "SECRET-factice-0123456789";
pub(super) const ENDPOINT: &str = "https://ik.imagekit.io/demo";

pub(super) fn temp() -> TempDirCleanup {
    TempDirCleanup::create("tc_ephemeral_test").expect("dossier temporaire")
}

pub(super) fn png(image: &RgbaImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Sujet opaque au centre d'une image transparente.
pub(super) fn cutout_png() -> Vec<u8> {
    png(&RgbaImage::from_fn(96, 54, |x, y| {
        let inside = (32..64).contains(&x) && (18..36).contains(&y);
        Rgba([220, 30, 30, if inside { 255 } else { 0 }])
    }))
}

pub(super) fn source_file(dir: &Path) -> PathBuf {
    let source = dir.join("s.png");
    std::fs::write(&source, cutout_png()).unwrap();
    source
}

pub(super) fn reply(status: u16, pending: bool, body: &[u8]) -> RemoteReply {
    RemoteReply { status, pending, detail: None, body: body.to_vec() }
}

/// Joue les réponses de téléchargement dans l'ordre et note chaque appel.
#[derive(Default)]
pub(super) struct FakeTransport {
    pub(super) replies: RefCell<VecDeque<RemoteReply>>,
    pub(super) uploads: RefCell<Vec<String>>,
    pub(super) fetched: RefCell<Vec<String>>,
    pub(super) removed: RefCell<Vec<String>>,
    pub(super) waited: Cell<u64>,
    pub(super) upload_url: Option<&'static str>,
    pub(super) lose_upload_reply: bool,
    pub(super) refuse_removal: bool,
}

impl FakeTransport {
    pub(super) fn with(replies: Vec<RemoteReply>) -> Self {
        Self { replies: RefCell::new(replies.into()), ..Self::default() }
    }
}

impl EphemeralTransport for FakeTransport {
    fn upload(&self, url: &str, auth: Option<(&str, &str)>, boundary: &str, body: Vec<u8>) -> Result<Value, String> {
        assert!(auth.is_none_or(|(user, _)| !url.contains(user)), "aucune clé dans l'URL");
        self.uploads.borrow_mut().push(url.to_owned());
        if self.lose_upload_reply {
            return Err("connexion impossible".to_owned());
        }
        let text = String::from_utf8_lossy(&body).into_owned();
        assert!(!text.contains(SECRET), "aucun secret dans le corps");
        assert!(text.starts_with(&format!("--{boundary}\r\n")));
        let field = |name: &str| {
            let (_, rest) = text.split_once(&format!("name=\"{name}\"\r\n\r\n"))?;
            rest.split("\r\n").next().map(str::to_owned)
        };
        Ok(match field("public_id") {
            Some(id) => json!({ "public_id": id }),
            None => json!({ "fileId": "file123", "url": self.upload_url.unwrap_or("https://ik.imagekit.io/demo/tc_tmp/tc_tmp_a.png") }),
        })
    }

    fn fetch(&self, url: &str) -> Result<RemoteReply, String> {
        self.fetched.borrow_mut().push(url.to_owned());
        self.replies.borrow_mut().pop_front().ok_or_else(|| "téléchargement coupé".to_owned())
    }

    fn remove(&self, file: &RemoteFile) -> Result<(), String> {
        let public_id = file.form.iter().find(|(name, _)| *name == "public_id");
        let target = public_id.map_or_else(|| file.url.clone(), |(_, id)| id.clone());
        self.removed.borrow_mut().push(target);
        if self.refuse_removal { Err("HTTP 500".to_owned()) } else { Ok(()) }
    }

    fn wait(&self, delay: Duration) {
        self.waited.set(self.waited.get() + delay.as_secs());
    }
}

pub(super) fn engines<'a>(transport: &'a FakeTransport, root: &Path, cloudinary: bool, imagekit: bool) -> EphemeralEngines<'a> {
    EphemeralEngines {
        transport,
        paths: CreativePaths::at(root),
        cloudinary: cloudinary.then(|| CloudinaryCredentials {
            cloud_name: "demo".to_owned(),
            api_key: "123456789012345".to_owned(),
            api_secret: SECRET.to_owned(),
        }),
        imagekit: imagekit
            .then(|| ImageKitCredentials { private_key: SECRET.to_owned(), url_endpoint: ENDPOINT.to_owned() }),
        now: NOW,
    }
}

pub(super) fn document(dir: &Path) -> FrameCanvasDocument {
    let source = dir.join("source_test.png");
    RgbaImage::from_pixel(96, 54, Rgba([20, 90, 200, 255])).save(&source).unwrap();
    open_frame_document_at(&OpenFrameRequest {
        project_id: "proj_ephemeral_test".to_owned(),
        composition_id: "main".to_owned(),
        timecode_sec: 1.0,
        source_path: Some(source.to_string_lossy().into_owned()),
        title: None,
    })
    .expect("document de test")
}

pub(super) fn request(value: Value) -> EnhanceFrameRequest {
    serde_json::from_value(value).expect("requête valide")
}

pub(super) fn no_poof() -> Result<Option<RgbaImage>, String> {
    panic!("aucun appel à Poof n'est attendu")
}
