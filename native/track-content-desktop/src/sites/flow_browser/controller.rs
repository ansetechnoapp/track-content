//! Software-owned browser controls and media selection; no companion extension.
#[path = "controller/downloads.rs"]
mod downloads;
use super::{cdp, media_import};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

#[derive(Clone, Deserialize)]
struct Media {
    url: String,
    name: String,
}

pub(super) enum Command {
    Project(Option<media_import::Project>),
    Picker(bool),
    Import(media_import::Project),
}

enum Event {
    Ready,
    Page(String),
    Selection(bool, usize),
    Busy(bool),
    Notice(String),
    Imported(usize, String),
    Error(String),
}

#[derive(Default)]
pub(super) struct State {
    pub connected: bool,
    pub picking: bool,
    pub selected: usize,
    pub busy: bool,
    pub page: String,
    pub notice: String,
    pub error: Option<String>,
    pub imported_project: Option<String>,
}

pub(super) struct Controller {
    sender: mpsc::SyncSender<Command>,
    receiver: mpsc::Receiver<Event>,
    stop: Arc<AtomicBool>,
    project: Arc<RwLock<Option<media_import::Project>>>,
    pub state: State,
}

impl Controller {
    pub fn start(profile: PathBuf) -> Self {
        let (sender, commands) = mpsc::sync_channel(16);
        let (events, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let project = Arc::new(RwLock::new(None));
        let worker_project = project.clone();
        std::thread::spawn(move || {
            if let Err(error) = run(profile, commands, &events, &worker_stop, worker_project) {
                let _ = events.send(Event::Error(error));
            }
        });
        Self {
            sender,
            receiver,
            stop,
            project,
            state: State::default(),
        }
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        if let Command::Project(project) = &command {
            // Capture the GUI's current project at event reception, including
            // events read during another batch's protocol requests.
            *self
                .project
                .write()
                .map_err(|_| "Contexte projet du navigateur indisponible.")? = project.clone();
        }
        self.sender.try_send(command).map_err(|_| {
            "Le navigateur traite déjà une commande; réessaie dans un instant.".to_owned()
        })
    }

    pub fn poll(&mut self) {
        loop {
            match self.receiver.try_recv() {
                Ok(Event::Ready) => {
                    self.state.connected = true;
                    self.state.error = None;
                }
                Ok(Event::Page(page)) => {
                    self.state.page = page;
                }
                Ok(Event::Selection(picking, selected)) => {
                    self.state.picking = picking;
                    self.state.selected = selected;
                }
                Ok(Event::Busy(busy)) => {
                    self.state.busy = busy;
                }
                Ok(Event::Notice(notice)) => {
                    self.state.notice = notice;
                }
                Ok(Event::Imported(count, project)) => {
                    self.state.notice = format!("{count} média(s) enregistré(s) dans le projet.");
                    self.state.imported_project = Some(project);
                }
                Ok(Event::Error(error)) => {
                    self.state.error = Some(error);
                    self.state.busy = false;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state.connected = false;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Deserialize, Serialize)]
struct Download {
    project: media_import::Project,
    name: String,
    page: String,
}

struct Worker {
    client: cdp::Client,
    events: mpsc::Sender<Event>,
    downloads_dir: PathBuf,
    downloads: HashMap<String, Download>,
    project: Option<media_import::Project>,
    session: Option<String>,
    page: String,
    selection: Vec<Media>,
    picking: bool,
}

fn run(
    profile: PathBuf,
    commands: mpsc::Receiver<Command>,
    events: &mpsc::Sender<Event>,
    stop: &AtomicBool,
    project: Arc<RwLock<Option<media_import::Project>>>,
) -> Result<(), String> {
    let deadline = Instant::now();
    let mut client = loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match cdp::endpoint(&profile).and_then(|endpoint| cdp::Client::connect(&endpoint)) {
            Ok(client) => break client,
            Err(error) if deadline.elapsed() >= Duration::from_secs(20) => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(150)),
        }
    };
    client.observe_events(move |event| {
        if event["method"] == "Browser.downloadWillBegin" {
            let context = project
                .read()
                .map_err(|_| "Cible projet du téléchargement indisponible.")?;
            event["_trackContentProject"] = serde_json::to_value(&*context)
                .map_err(|_| "Cible projet du téléchargement illisible.")?;
        }
        Ok(())
    });
    let downloads_dir = profile
        .parent()
        .ok_or("Profil navigateur invalide.")?
        .join("downloads");
    fs::create_dir_all(&downloads_dir).map_err(|error| error.to_string())?;
    let mut worker = Worker {
        client,
        events: events.clone(),
        downloads_dir,
        downloads: HashMap::new(),
        project: None,
        session: None,
        page: String::new(),
        selection: Vec::new(),
        picking: false,
    };
    // Keep ordinary download behavior until a project is explicitly bound by the GUI.
    worker.client.call(
        "Browser.setDownloadBehavior",
        json!({"behavior":"default","eventsEnabled":true}),
    )?;
    let _ = events.send(Event::Ready);
    let mut last_snapshot = Instant::now() - Duration::from_secs(1);
    while !stop.load(Ordering::Relaxed) {
        match commands.try_recv() {
            Ok(command) => {
                if let Err(error) = worker.command(command, stop) {
                    let _ = events.send(Event::Error(error));
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if last_snapshot.elapsed() >= Duration::from_millis(750) {
            last_snapshot = Instant::now();
            if let Err(error) = worker.snapshot() {
                let _ = events.send(Event::Notice(error));
                // A detached/closed tab is recovered on the next snapshot.
                worker.session = None;
            }
        }
        if let Some(event) = worker.client.next_event()? {
            if let Err(error) = worker.event(event, stop) {
                let _ = events.send(Event::Error(error));
            }
        }
    }
    // Stop page selection and restore normal downloads while Chrome remains open.
    if worker.session.is_some() {
        let _ = worker.picker("stop");
    }
    let _ = worker
        .client
        .call("Browser.setDownloadBehavior", json!({"behavior":"default"}));
    Ok(())
}

fn is_page_allowed(input: &str) -> bool {
    url::Url::parse(input).ok().is_some_and(|url| {
        matches!(url.scheme(), "http" | "https") && url.host_str() != Some("accounts.google.com")
    })
}

impl Worker {
    fn call_page(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let session = self
            .session
            .as_deref()
            .ok_or("Ouvre un site dans Chrome avant cette action.")?;
        self.client.call_in_session(method, params, Some(session))
    }

    fn attach_active_page(&mut self) -> Result<(), String> {
        let targets = self.client.call("Target.getTargets", json!({}))?;
        let pages: Vec<_> = targets["targetInfos"]
            .as_array()
            .ok_or("Liste des onglets Chrome absente.")?
            .iter()
            .filter(|target| target["type"] == "page")
            .cloned()
            .collect();
        let mut active = Vec::new();
        for page in pages {
            let url = page["url"].as_str().unwrap_or_default();
            if !is_page_allowed(url) {
                continue;
            } // No scripts in Google authentication.
            let id = page["targetId"]
                .as_str()
                .ok_or("Onglet Chrome sans identifiant.")?;
            let attached = self.client.call(
                "Target.attachToTarget",
                json!({"targetId":id,"flatten":true}),
            )?;
            let session = attached["sessionId"]
                .as_str()
                .ok_or("Contrôle de l’onglet indisponible.")?;
            let visible = self.client.call_in_session(
                "Runtime.evaluate",
                json!({"expression":"document.visibilityState === 'visible'","returnByValue":true}),
                Some(session),
            )?;
            if visible["result"]["value"] == true {
                active.push((session.to_owned(), url.to_owned()));
            } else {
                self.client
                    .call("Target.detachFromTarget", json!({"sessionId":session}))?;
            }
        }
        if active.len() == 1 {
            let (session, page) = active.pop().ok_or("Onglet actif indisponible.")?;
            self.session = Some(session);
            self.page = page;
            return Ok(());
        }
        for (session, _) in &active {
            self.client
                .call("Target.detachFromTarget", json!({"sessionId":session}))?;
        }
        self.selection.clear();
        self.picking = false;
        let _ = self.events.send(Event::Selection(false, 0));
        if active.len() > 1 {
            return Err("Plusieurs pages du navigateur sont actives. Termine la fenêtre de connexion avant de sélectionner les médias.".to_owned());
        }
        Err("La sélection attend un site HTTP/HTTPS. Pour te reconnecter à Google, utilise Connexion Google.".to_owned())
    }

    fn snapshot(&mut self) -> Result<(), String> {
        // Resolve the visible CEF page again, including an embedded login popup.
        if let Some(session) = self.session.take() {
            let _ = self
                .client
                .call("Target.detachFromTarget", json!({"sessionId":session}));
        }
        self.attach_active_page()?;
        let _ = self.events.send(Event::Page(self.page.clone()));
        let snapshot = self.picker("status")?;
        self.picking = snapshot["active"].as_bool().unwrap_or(false);
        self.selection = serde_json::from_value(snapshot["items"].clone())
            .map_err(|_| "Sélection des médias illisible.")?;
        if self.selection.len() > 100 {
            return Err("Sélection limitée à 100 médias.".to_owned());
        }
        let _ = self
            .events
            .send(Event::Selection(self.picking, self.selection.len()));
        Ok(())
    }

    fn picker(&mut self, command: &str) -> Result<Value, String> {
        let token = self
            .project
            .as_ref()
            .map(|project| project.project_id.as_str())
            .unwrap_or("");
        let expression = format!(
            "{}({}, {})",
            include_str!("picker.js"),
            serde_json::to_string(command).map_err(|error| error.to_string())?,
            serde_json::to_string(token).map_err(|error| error.to_string())?
        );
        let result = self.call_page(
            "Runtime.evaluate",
            json!({"expression":expression,"returnByValue":true}),
        )?;
        if result.get("exceptionDetails").is_some() {
            return Err("La page a refusé la sélection des médias.".to_owned());
        }
        Ok(result["result"]["value"].clone())
    }

    fn command(&mut self, command: Command, stop: &AtomicBool) -> Result<(), String> {
        match command {
            Command::Project(project) => {
                if self.session.is_some() {
                    let _ = self.picker("stop");
                }
                self.project = project;
                let params = if self.project.is_some() {
                    json!({"behavior":"allowAndName","downloadPath":self.downloads_dir,"eventsEnabled":true})
                } else {
                    json!({"behavior":"default","eventsEnabled":true})
                };
                self.client.call("Browser.setDownloadBehavior", params)?;
                self.recover_downloads(stop)?;
                self.picking = false;
                self.selection.clear();
                let _ = self.events.send(Event::Selection(false, 0));
            }
            Command::Picker(enabled) => {
                if enabled && self.project.is_none() {
                    return Err("Sélectionne un projet actif avant les médias.".to_owned());
                }
                self.snapshot()?;
                self.picker(if enabled { "start" } else { "pause" })?;
                self.snapshot()?;
            }
            Command::Import(project) => {
                self.snapshot()?;
                if self.project.as_ref().map(|bound| &bound.project_id) != Some(&project.project_id)
                {
                    return Err("Le projet a changé; sélectionne à nouveau les médias.".to_owned());
                }
                if self.selection.is_empty() {
                    return Err("Clique sur les médias à importer dans la page.".to_owned());
                }
                let _ = self.events.send(Event::Busy(true));
                let result = self.import_selection(project, stop);
                let _ = self.events.send(Event::Busy(false));
                result?;
            }
        }
        Ok(())
    }

    fn import_selection(
        &mut self,
        project: media_import::Project,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let mut batch = media_import::Batch::new(project, &self.page, "displayed_source")?;
        let selection = self.selection.clone();
        let frame =
            self.call_page("Page.getFrameTree", json!({}))?["frameTree"]["frame"]["id"].clone();
        let mut errors = 0;
        for (index, item) in selection.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err("Import interrompu.".to_owned());
            }
            let _ = self.events.send(Event::Notice(format!(
                "Import du média {} / {}…",
                index + 1,
                selection.len()
            )));
            let result = self.import_one(&mut batch, item, &frame, stop);
            if let Err(error) = result {
                errors += 1;
                batch.note_failure(index + 1, &error);
            }
        }
        if errors == selection.len() {
            return Err("Ces médias ne sont pas accessibles par leur source affichée. Utilise Télécharger dans le site; le logiciel récupère les images, vidéos et archives dans le projet cible.".to_owned());
        }
        let (count, project) = batch.commit()?;
        let _ = self.events.send(Event::Imported(count, project));
        self.picker("stop")?;
        if errors > 0 {
            return Err(format!(
                "{count} média(s) importé(s), {errors} indisponible(s). Pour les sources blob, les vidéos segmentées ou les originaux, utilise Télécharger dans le site; le logiciel récupère ces fichiers."
            ));
        }
        Ok(())
    }

    fn import_one(
        &mut self,
        batch: &mut media_import::Batch,
        item: &Media,
        frame: &Value,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let url = super::super::normalize_navigation_url(&item.url)?;
        if !is_page_allowed(url.as_str()) {
            return Err("Cette source exige le téléchargement du site.".to_owned());
        }
        let response = self.call_page(
            "Network.loadNetworkResource",
            json!({"frameId":frame,
            "url":url.as_str(),"options":{"disableCache":false,"includeCredentials":true}}),
        )?;
        let resource = &response["resource"];
        let status = resource["httpStatusCode"].as_u64().unwrap_or(200);
        if resource["success"] != true || !(200..300).contains(&status) {
            return Err("Le site a refusé ce média.".to_owned());
        }
        let stream = resource["stream"]
            .as_str()
            .ok_or("Le site n’a pas transmis le fichier média.")?
            .to_owned();
        let session = self
            .session
            .clone()
            .ok_or("Onglet fermé pendant l’import.")?;
        let reader = ProtocolReader {
            client: &mut self.client,
            session: &session,
            stream: &stream,
            buffer: Vec::new(),
            offset: 0,
            eof: false,
        };
        let result = batch.stage(reader, &item.name, stop);
        let closed =
            self.client
                .call_in_session("IO.close", json!({"handle":stream}), Some(&session));
        match (result, closed) {
            (Ok(Some(_)), Ok(_)) => Ok(()),
            (Ok(None), _) => {
                Err("La source affichée n’est pas un fichier média reconnu.".to_owned())
            }
            (Err(error), _) => Err(error),
            (_, Err(error)) => Err(error),
        }
    }
}

fn valid_guid(guid: &str) -> bool {
    uuid::Uuid::parse_str(guid).is_ok() && guid.len() == 36
}

struct ProtocolReader<'a> {
    client: &'a mut cdp::Client,
    session: &'a str,
    stream: &'a str,
    buffer: Vec<u8>,
    offset: usize,
    eof: bool,
}

impl Read for ProtocolReader<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        if self.offset >= self.buffer.len() {
            if self.eof {
                return Ok(0);
            }
            let result = self
                .client
                .call_in_session(
                    "IO.read",
                    json!({"handle":self.stream,"size":262144}),
                    Some(self.session),
                )
                .map_err(io::Error::other)?;
            let data = result["data"]
                .as_str()
                .ok_or_else(|| io::Error::other("Flux média absent."))?;
            self.buffer = if result["base64Encoded"] == true {
                base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|_| io::Error::other("Flux média illisible."))?
            } else {
                data.as_bytes().to_vec()
            };
            self.offset = 0;
            self.eof = result["eof"].as_bool().unwrap_or(false);
            if self.buffer.is_empty() && !self.eof {
                return Err(io::Error::other("Flux média vide sans fin."));
            }
        }
        let count = output.len().min(self.buffer.len() - self.offset);
        output[..count].copy_from_slice(&self.buffer[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}
