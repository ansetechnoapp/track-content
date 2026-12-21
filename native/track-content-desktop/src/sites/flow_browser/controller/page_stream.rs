use super::super::cdp;
use base64::Engine;
use serde_json::{Value, json};
use std::io::{self, Read};

const CHUNK_BYTES: u64 = 256 * 1024;

pub(super) struct Reader<'a> {
    client: &'a mut cdp::Client,
    session: &'a str,
    object_id: String,
    content_length: Option<u64>,
    buffer: Vec<u8>,
    offset: usize,
    eof: bool,
    closed: bool,
}

impl<'a> Reader<'a> {
    pub(super) fn open(
        client: &'a mut cdp::Client,
        session: &'a str,
        expression: &str,
    ) -> Result<Self, String> {
        let evaluated = client.call_in_session(
            "Runtime.evaluate",
            json!({
                "expression": expression,
                "awaitPromise": true,
                "returnByValue": false,
                "userGesture": true
            }),
            Some(session),
        )?;
        if evaluated.get("exceptionDetails").is_some() {
            return Err("Cette source temporaire ne peut pas être lue; utilise le téléchargement du site ou actualise la page.".into());
        }
        let object_id = evaluated["result"]["objectId"]
            .as_str()
            .ok_or("Le flux temporaire du média a expiré.")?
            .to_owned();
        let length_result = client.call_in_session(
            "Runtime.callFunctionOn",
            json!({
                "objectId": object_id,
                "functionDeclaration": "function(){return this.contentLength}",
                "returnByValue": true
            }),
            Some(session),
        );
        let content_length = match length_result {
            Ok(result) if result.get("exceptionDetails").is_none() => {
                result["result"]["value"].as_u64()
            }
            _ => {
                let _ = client.call_in_session(
                    "Runtime.releaseObject",
                    json!({"objectId": object_id}),
                    Some(session),
                );
                return Err("La taille du flux temporaire est illisible.".into());
            }
        };
        Ok(Self {
            client,
            session,
            object_id,
            content_length,
            buffer: Vec::new(),
            offset: 0,
            eof: false,
            closed: false,
        })
    }

    pub(super) fn content_length(&self) -> Option<u64> {
        self.content_length
    }

    pub(super) fn close(&mut self) -> Result<(), String> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        let close = self.client.call_in_session(
            "Runtime.callFunctionOn",
            json!({
                "objectId": self.object_id,
                "functionDeclaration": "function(){return this.close()}",
                "awaitPromise": true,
                "returnByValue": true
            }),
            Some(self.session),
        );
        let release = self.client.call_in_session(
            "Runtime.releaseObject",
            json!({"objectId": self.object_id}),
            Some(self.session),
        );
        match (close, release) {
            (Ok(result), Ok(_)) if result.get("exceptionDetails").is_none() => Ok(()),
            _ => Err("Le navigateur n’a pas pu fermer proprement le flux média.".into()),
        }
    }

    fn next_chunk(&mut self) -> io::Result<()> {
        let response = self
            .client
            .call_in_session(
                "Runtime.callFunctionOn",
                json!({
                    "objectId": self.object_id,
                    "functionDeclaration": "function(maximum){return this.read(maximum)}",
                    "arguments": [{"value": CHUNK_BYTES}],
                    "awaitPromise": true,
                    "returnByValue": true
                }),
                Some(self.session),
            )
            .map_err(io::Error::other)?;
        if response.get("exceptionDetails").is_some() {
            return Err(io::Error::other("Lecture du flux temporaire refusée."));
        }
        let chunk = &response["result"]["value"];
        let (decoded, eof) = decode_chunk(chunk)?;
        self.eof = eof;
        self.buffer = decoded;
        self.offset = 0;
        Ok(())
    }
}

fn decode_chunk(chunk: &Value) -> io::Result<(Vec<u8>, bool)> {
    let encoded = chunk["base64"]
        .as_str()
        .ok_or_else(|| io::Error::other("Bloc du flux temporaire absent."))?;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| io::Error::other("Bloc du flux temporaire illisible."))?;
    if decoded.len() as u64 > CHUNK_BYTES {
        return Err(io::Error::other("Bloc du flux temporaire trop volumineux."));
    }
    let declared_bytes = chunk["bytes"]
        .as_u64()
        .ok_or_else(|| io::Error::other("Taille du bloc temporaire absente."))?;
    if declared_bytes != decoded.len() as u64 {
        return Err(io::Error::other("Taille du bloc temporaire incohérente."));
    }
    let eof = chunk["eof"]
        .as_bool()
        .ok_or_else(|| io::Error::other("État de fin du flux temporaire absent."))?;
    if decoded.is_empty() && !eof {
        return Err(io::Error::other(
            "Le flux temporaire a cessé sans fin de fichier.",
        ));
    }
    Ok((decoded, eof))
}

impl Read for Reader<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        if self.offset >= self.buffer.len() {
            if self.eof {
                return Ok(0);
            }
            self.next_chunk()?;
            if self.buffer.is_empty() && self.eof {
                return Ok(0);
            }
        }
        let count = output.len().min(self.buffer.len() - self.offset);
        output[..count].copy_from_slice(&self.buffer[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;
    use std::io::Cursor;
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::{atomic::AtomicBool, mpsc};
    use std::thread;
    use tungstenite::{Message, accept};

    #[test]
    fn a_page_transfer_is_read_in_chunks_and_released_after_eof() {
        let (mut client, server) = mock_client(
            vec![
                json!({"base64":"AQID","bytes":3,"eof":false}),
                json!({"base64":"BAU=","bytes":2,"eof":true}),
            ],
            5,
        );
        let mut reader = Reader::open(&mut client, "session-test", "Promise.resolve({})").unwrap();
        assert_eq!(reader.content_length(), Some(5));
        let mut contents = Vec::new();
        reader.read_to_end(&mut contents).unwrap();
        assert_eq!(contents, [1, 2, 3, 4, 5]);
        reader.close().unwrap();
        let methods = server.join().unwrap();
        assert_eq!(
            methods
                .iter()
                .filter(|method| *method == "Runtime.callFunctionOn")
                .count(),
            4
        );
        assert_eq!(
            methods.last().map(String::as_str),
            Some("Runtime.releaseObject")
        );
    }

    #[test]
    fn page_chunks_reject_invalid_base64_inconsistent_sizes_and_oversized_blocks() {
        assert_eq!(CHUNK_BYTES, 256 * 1024);
        assert_eq!(
            decode_chunk(&json!({"bytes":3,"base64":"YWJj","eof":true})).unwrap(),
            (b"abc".to_vec(), true)
        );
        assert!(decode_chunk(&json!({"bytes":4,"base64":"YWJj","eof":true})).is_err());
        assert!(decode_chunk(&json!({"bytes":1,"base64":"not-base64!","eof":true})).is_err());
        assert!(decode_chunk(&json!({"bytes":0,"base64":"","eof":false})).is_err());
        assert!(decode_chunk(&json!({"bytes":1,"base64":"YQ=="})).is_err());
        let oversized = vec![0_u8; CHUNK_BYTES as usize + 1];
        let oversized = base64::engine::general_purpose::STANDARD.encode(oversized);
        assert!(
            decode_chunk(&json!({"bytes":CHUNK_BYTES+1,"base64":oversized,"eof":true})).is_err()
        );
    }

    #[test]
    fn malformed_cdp_chunk_fails_the_reader_and_still_releases_its_remote_object() {
        let (mut client, server) =
            mock_client(vec![json!({"base64":"YWJj","bytes":4,"eof":true})], 4);
        let mut reader = Reader::open(&mut client, "session-test", "Promise.resolve({})").unwrap();
        let mut output = [0_u8; 8];
        assert!(reader.read(&mut output).is_err());
        reader.close().unwrap();
        let methods = server.join().unwrap();
        assert_eq!(
            methods.last().map(String::as_str),
            Some("Runtime.releaseObject")
        );
    }

    #[test]
    #[ignore = "fixture locale isolée : TRACK_CONTENT_DESKTOP_DATA_DIR et LOCALAPPDATA doivent être sous work/"]
    fn page_stream_import_is_project_scoped_durable_and_retry_preserves_the_batch_byte_total() {
        use super::super::super::media_import::{Batch, Project};

        let data_root = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
            .map(PathBuf::from)
            .expect("la fixture doit définir TRACK_CONTENT_DESKTOP_DATA_DIR");
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .expect("la fixture doit définir LOCALAPPDATA");
        fs::create_dir_all(&data_root).unwrap();
        fs::create_dir_all(&local_app_data).unwrap();
        let work = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work");
        let canonical_work = work.canonicalize().unwrap();
        let canonical_data = data_root.canonicalize().unwrap();
        let canonical_local = local_app_data.canonicalize().unwrap();
        assert!(canonical_data.starts_with(&canonical_work));
        assert!(canonical_local.starts_with(&canonical_work));
        assert_eq!(canonical_data, canonical_local.join("TrackContent/Desktop"));
        assert!(
            !canonical_data.join("track-content.db").exists(),
            "la base de la fixture doit être neuve"
        );

        let project_id = format!("flow-stream-fixture-{}", uuid::Uuid::new_v4().simple());
        let project_title = "Fixture locale — lot Flow CEF";
        let draft_id = "fixture-only-no-capcut-session";
        let content = json!({
            "projectId": project_id,
            "title": project_title,
            "capcutDrafts": [{"draftId": draft_id, "label": project_title}]
        });
        let database = crate::storage::Database::open().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let content_json = serde_json::to_string(&content).unwrap();
        database
            .connection
            .execute(
                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',?3,?3)",
                rusqlite::params![&project_id, project_title, now],
            )
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'native',NULL,?4)",
                rusqlite::params![&project_id, project_title, &content_json, now],
            )
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
                rusqlite::params![&project_id, draft_id, project_title, now],
            )
            .unwrap();
        drop(database);

        let project = Project {
            project_id: project_id.clone(),
            title: project_title.to_owned(),
            revision: Some(1),
            draft_id: Some(draft_id.to_owned()),
        };
        let page = "http://127.0.0.1:43123/fixture";
        let mut first_png = Vec::new();
        image::DynamicImage::new_rgba8(3, 2)
            .write_to(&mut Cursor::new(&mut first_png), image::ImageFormat::Png)
            .unwrap();
        let mut second_png = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            2,
            2,
            image::Rgba([21, 87, 143, 255]),
        ))
        .write_to(&mut Cursor::new(&mut second_png), image::ImageFormat::Png)
        .unwrap();
        let video_bytes = b"\x00\x00\x00\x18ftypmp42synthetic-video-payload";

        let mut batch = Batch::new(project.clone(), page, "displayed_source").unwrap();
        batch.set_requested_count(4);
        let operation_id = batch.operation_id().to_owned();
        let first_media = super::super::Media {
            url: String::new(),
            name: "Flow blob.png".to_owned(),
            selection_id: "fixture:first".to_owned(),
            source_scheme: "blob".to_owned(),
            selection_index: 1,
        };
        let (mut worker, server) = worker_with_stream(&project, &first_png);
        worker
            .import_page_stream(&mut batch, &first_media, "blob", &AtomicBool::new(false))
            .unwrap();
        drop(worker);
        assert_eq!(
            server.join().unwrap().last().map(String::as_str),
            Some("Runtime.releaseObject")
        );

        assert!(
            batch
                .stage(
                    Cursor::new(&first_png),
                    "Flow duplicate.png",
                    &AtomicBool::new(false),
                )
                .unwrap()
                .is_some()
        );
        batch.note_failure(3, "Flow data.png", "source temporaire expirée");
        batch.note_failure(4, "Flow clip.mp4", "source temporaire expirée");
        let partial = batch.commit().unwrap();
        assert!(partial.verified);
        assert_eq!(partial.saved_count, 1);
        assert_eq!(partial.deduplicated_count, 1);
        assert_eq!(partial.failed_count, 2);

        let receipt_path = PathBuf::from(&partial.directory).join("import-receipt.json");
        let mut legacy_receipt: Value =
            serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
        assert_eq!(
            legacy_receipt["transferred_bytes"].as_u64(),
            Some((first_png.len() * 2) as u64)
        );
        let exact_receipt = legacy_receipt.clone();
        legacy_receipt["transferred_bytes"] = json!(2_u64 * 1024 * 1024 * 1024);
        fs::write(&receipt_path, serde_json::to_vec(&legacy_receipt).unwrap()).unwrap();
        let mut over_limit_retry = Batch::retry(
            project.clone(),
            page,
            "displayed_source",
            &operation_id,
            &[3, 4],
        )
        .unwrap();
        assert!(
            over_limit_retry
                .stage(
                    Cursor::new(&second_png),
                    "Flow data.png",
                    &AtomicBool::new(false),
                )
                .is_err(),
            "a retry at the 2 GiB cumulative limit must reject another valid media file"
        );
        legacy_receipt = exact_receipt;
        legacy_receipt
            .as_object_mut()
            .unwrap()
            .remove("transferred_bytes");
        fs::write(&receipt_path, serde_json::to_vec(&legacy_receipt).unwrap()).unwrap();

        let mut retry = Batch::retry(
            project.clone(),
            page,
            "displayed_source",
            &operation_id,
            &[3, 4],
        )
        .unwrap();
        let retry_media = super::super::Media {
            url: String::new(),
            name: "Flow data.png".to_owned(),
            selection_id: "fixture:retry".to_owned(),
            source_scheme: "data".to_owned(),
            selection_index: 3,
        };
        let (mut worker, server) = worker_with_stream(&project, &second_png);
        worker
            .import_page_stream(&mut retry, &retry_media, "data", &AtomicBool::new(false))
            .unwrap();
        drop(worker);
        assert_eq!(
            server.join().unwrap().last().map(String::as_str),
            Some("Runtime.releaseObject")
        );

        let video_media = super::super::Media {
            url: String::new(),
            name: "Flow clip.mp4".to_owned(),
            selection_id: "fixture:video".to_owned(),
            source_scheme: "blob".to_owned(),
            selection_index: 4,
        };
        let (mut worker, server) = worker_with_stream(&project, video_bytes);
        worker
            .import_page_stream(&mut retry, &video_media, "blob", &AtomicBool::new(false))
            .unwrap();
        drop(worker);
        assert_eq!(
            server.join().unwrap().last().map(String::as_str),
            Some("Runtime.releaseObject")
        );

        let completed = retry.commit().unwrap();
        assert!(completed.verified);
        assert_eq!(completed.project_id, project_id);
        assert_eq!(completed.requested_count, 4);
        assert_eq!(completed.saved_count, 3);
        assert_eq!(completed.deduplicated_count, 1);
        assert_eq!(completed.failed_count, 0);
        let final_receipt: Value =
            serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
        assert_eq!(
            final_receipt["transferred_bytes"].as_u64(),
            Some((first_png.len() * 2 + second_png.len() + video_bytes.len()) as u64)
        );
        assert_eq!(final_receipt["artifacts"].as_array().unwrap().len(), 3);

        let fresh = crate::storage::Database::open().unwrap();
        let saved_artifacts = fresh.list_artifacts(&project_id).unwrap();
        assert_eq!(saved_artifacts.len(), 3);
        assert!(
            saved_artifacts
                .iter()
                .all(|artifact| artifact.project_id == project_id)
        );
        assert!(
            saved_artifacts
                .iter()
                .any(|artifact| artifact.kind == "video")
        );
        let saved_operations = fresh.list_operations(&project_id).unwrap();
        assert_eq!(
            saved_operations
                .iter()
                .find(|operation| operation.operation_id == operation_id)
                .unwrap()
                .status,
            "completed"
        );
        assert!(
            Batch::reverify(project, page, &operation_id)
                .unwrap()
                .verified
        );
    }

    fn worker_with_stream(
        project: &super::super::super::media_import::Project,
        bytes: &[u8],
    ) -> (super::super::Worker, thread::JoinHandle<Vec<String>>) {
        let chunk_size = bytes.len().div_ceil(32);
        let chunks = bytes
            .chunks(chunk_size)
            .enumerate()
            .map(|(index, chunk)| {
                json!({
                    "base64": base64::engine::general_purpose::STANDARD.encode(chunk),
                    "bytes": chunk.len(),
                    "eof": (index + 1) * chunk_size >= bytes.len(),
                })
            })
            .collect();
        let (client, server) = mock_client(chunks, bytes.len() as u64);
        let (events, _receiver) = mpsc::channel();
        let worker = super::super::Worker {
            target_id: "fixture-target".to_owned(),
            client,
            events,
            downloads_dir: PathBuf::new(),
            downloads: HashMap::new(),
            project: Some(project.clone()),
            download_origin: std::sync::Arc::new(std::sync::RwLock::new(
                super::super::DownloadOrigin::default(),
            )),
            session: Some("session-test".to_owned()),
            page: "http://127.0.0.1:43123/fixture".to_owned(),
            selection: Vec::new(),
            picking: false,
        };
        (worker, server)
    }

    fn mock_client(
        chunks: Vec<Value>,
        content_length: u64,
    ) -> (cdp::Client, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = accept(stream).unwrap();
            let mut methods = Vec::new();
            let mut chunks = chunks.into_iter();
            loop {
                let message = match socket.read() {
                    Ok(Message::Text(message)) => message,
                    Ok(Message::Close(_)) | Err(_) => break,
                    _ => continue,
                };
                let request: Value = serde_json::from_str(&message).unwrap();
                let method = request["method"].as_str().unwrap().to_owned();
                methods.push(method.clone());
                let result = match method.as_str() {
                    "Runtime.evaluate" => json!({"result":{"type":"object","objectId":"stream-1"}}),
                    "Runtime.callFunctionOn"
                        if request["params"]["functionDeclaration"]
                            == "function(){return this.contentLength}" =>
                    {
                        json!({"result":{"type":"number","value":content_length}})
                    }
                    "Runtime.callFunctionOn"
                        if request["params"]["functionDeclaration"]
                            == "function(){return this.close()}" =>
                    {
                        json!({"result":{"type":"boolean","value":true}})
                    }
                    "Runtime.callFunctionOn" => {
                        let chunk = chunks
                            .next()
                            .unwrap_or_else(|| json!({"base64":"","bytes":0,"eof":true}));
                        json!({"result":{"type":"object","value":chunk}})
                    }
                    "Runtime.releaseObject" => json!({}),
                    other => panic!("unexpected CDP method: {other}"),
                };
                let mut response = json!({"id":request["id"],"result":result});
                if let Some(session) = request.get("sessionId") {
                    response["sessionId"] = session.clone();
                }
                socket
                    .send(Message::Text(response.to_string().into()))
                    .unwrap();
                if method == "Runtime.releaseObject" {
                    break;
                }
            }
            methods
        });
        let endpoint = format!("ws://127.0.0.1:{}/devtools/browser/test", address.port());
        let client = cdp::Client::connect(&endpoint).unwrap();
        (client, server)
    }
}
