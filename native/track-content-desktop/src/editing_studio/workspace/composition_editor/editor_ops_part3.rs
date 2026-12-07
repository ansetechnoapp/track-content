impl CompositionEditorState {
    pub fn waveform_texture(&self, asset_id: &str) -> Option<&egui::TextureHandle> {
        self.waveform_textures.get(asset_id)
    }

    /// Crêtes vectorielles du média, prêtes à échantillonner par le timeline ;
    /// `None` tant que le calcul d’arrière-plan court ou s’il a échoué.
    pub fn peak_profile(&self, asset_id: &str) -> Option<&PeakProfile> {
        self.peak_profiles.get(asset_id)
    }

    pub fn asset_path_status_checked(&self, asset_id: &str, path: &str) -> bool {
        self.asset_path_statuses
            .get(asset_id)
            .is_some_and(|(checked_path, _)| checked_path == path)
    }

    pub fn asset_path_unavailable(&self, asset_id: &str, path: &str) -> Option<(bool, String)> {
        self.asset_path_statuses
            .get(asset_id)
            .filter(|(checked_path, _)| checked_path == path)
            .and_then(|(_, unavailable)| unavailable.clone())
    }

    fn media_path_check_retry_blocked(&self, path: &str) -> bool {
        self.media_path_retry_after
            .get(path)
            .is_some_and(|retry_after| *retry_after > Instant::now())
    }

    fn note_media_path_check_timeout(&mut self, path: &str) {
        self.media_path_retry_after.insert(
            path.to_owned(),
            Instant::now() + MEDIA_PATH_CHECK_RETRY_DELAY,
        );
    }

    fn poll_asset_path_scan(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.asset_path_scan_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                if message.complete {
                    self.asset_path_scan_rx = None;
                }
                if message.project_id == self.project_id
                    && self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.composition_id == message.composition_id)
                {
                    for (asset_id, path, check) in message.results {
                        let still_current = self.active.as_ref().is_some_and(|active| {
                            active.asset(&asset_id).is_some_and(|asset| {
                                asset.path == path
                                    && check.fingerprint.as_ref().is_none_or(|fingerprint| {
                                        fingerprint
                                            .expected_sha256
                                            .eq_ignore_ascii_case(&asset.sha256)
                                    })
                            })
                        });
                        if still_current {
                            let availability_changed = self
                                .asset_path_statuses
                                .get(&asset_id)
                                .filter(|(checked_path, _)| checked_path == &path)
                                .is_some_and(|(_, previous)| {
                                    previous.is_some() != check.unavailable.as_ref().is_some()
                                });
                            let fingerprint_changed = self.asset_path_fingerprints.get(&asset_id)
                                != check.fingerprint.as_ref();
                            if check.verified {
                                self.media_path_retry_after.remove(&path);
                            } else if check.retry_after_timeout {
                                self.note_media_path_check_timeout(&path);
                            }
                            self.asset_path_statuses
                                .insert(asset_id.clone(), (path.clone(), check.unavailable));
                            if let Some(fingerprint) = check.fingerprint {
                                self.asset_path_fingerprints
                                    .insert(asset_id.clone(), fingerprint);
                            } else {
                                self.asset_path_fingerprints.remove(&asset_id);
                            }
                            if availability_changed || fingerprint_changed {
                                self.invalidate_asset_previews();
                            }
                        }
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.asset_path_scan_rx = None;
                self.asset_path_scan_at = None;
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    pub fn refresh_asset_path_status(&mut self, assets: &[CompositionAsset], ctx: &egui::Context) {
        if assets.is_empty() || self.asset_path_scan_rx.is_some() {
            return;
        }
        if self
            .asset_path_scan_at
            .is_some_and(|checked_at| checked_at.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        let Some(composition) = self.active.as_ref() else {
            return;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let now = Instant::now();
        self.media_path_retry_after
            .retain(|_, retry_after| *retry_after > now);
        let mut paths = Vec::new();
        for asset in assets {
            if self.media_path_check_retry_blocked(&asset.path) {
                self.asset_path_statuses.insert(
                    asset.asset_id.clone(),
                    (
                        asset.path.clone(),
                        Some((
                            false,
                            "La vérification du chemin a expiré; nouvelle tentative différée."
                                .into(),
                        )),
                    ),
                );
                continue;
            }
            paths.push((
                asset.asset_id.clone(),
                asset.path.clone(),
                asset.sha256.clone(),
                self.asset_path_fingerprints.get(&asset.asset_id).cloned(),
            ));
        }
        if paths.is_empty() {
            self.asset_path_scan_at = Some(now);
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.asset_path_scan_rx = Some(rx);
        self.asset_path_scan_at = Some(Instant::now());
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-composition-media-path-scan".into())
            .spawn(move || {
                let next = AtomicUsize::new(0);
                let worker_count = paths.len().min(2);
                thread::scope(|scope| {
                    for _ in 0..worker_count {
                        let tx = tx.clone();
                        let ctx = ctx.clone();
                        let project_id = project_id.clone();
                        let composition_id = composition_id.clone();
                        let paths = &paths;
                        let next = &next;
                        scope.spawn(move || {
                            loop {
                                let index = next.fetch_add(1, Ordering::Relaxed);
                                let Some((asset_id, path, sha256, previous)) =
                                    paths.get(index).cloned()
                                else {
                                    break;
                                };
                                let check = inspect_media_asset(&path, &sha256, previous.as_ref());
                                if tx
                                    .send(AssetPathScanMessage {
                                        project_id: project_id.clone(),
                                        composition_id: composition_id.clone(),
                                        results: vec![(asset_id, path, check)],
                                        complete: false,
                                    })
                                    .is_err()
                                {
                                    break;
                                }
                                ctx.request_repaint();
                            }
                        });
                    }
                });
                let _ = tx.send(AssetPathScanMessage {
                    project_id,
                    composition_id,
                    results: Vec::new(),
                    complete: true,
                });
                ctx.request_repaint();
            })
        {
            self.asset_path_scan_rx = None;
            self.asset_path_scan_at = Some(Instant::now());
            self.error = Some(format!(
                "Impossible de vérifier les chemins des médias : {error}"
            ));
        }
    }

    pub fn video_preview_texture(&self, preview_id: &str) -> Option<&egui::TextureHandle> {
        self.video_preview_textures.get(preview_id)
    }

    pub fn video_preview_error(&self, preview_id: &str) -> Option<&str> {
        self.video_preview_errors
            .get(preview_id)
            .map(String::as_str)
    }

    pub fn request_video_preview(
        &mut self,
        preview_id: &str,
        path: &str,
        frame_index: u64,
        ctx: &egui::Context,
    ) {
        if self.video_preview_attempted.contains(preview_id)
            || self.video_preview_errors.contains_key(preview_id)
            || self.video_preview_rx.is_some()
        {
            return;
        }
        let preview_id = preview_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.video_preview_rx = Some(rx);
        self.video_preview_attempted.insert(preview_id.clone());
        let worker_preview_id = preview_id.clone();
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-video-thumbnail".into())
            .spawn(move || {
                let result = read_video_preview(&path, frame_index);
                let _ = tx.send(VideoPreviewMessage {
                    asset_id: worker_preview_id,
                    result,
                });
                ctx.request_repaint();
            })
        {
            self.video_preview_rx = None;
            self.video_preview_attempted.remove(&preview_id);
            self.video_preview_errors.insert(
                preview_id,
                format!("Impossible de préparer la vignette vidéo : {error}"),
            );
        }
    }

    pub fn request_image_preview(&mut self, asset_id: &str, path: &str, ctx: &egui::Context) {
        if self.video_preview_attempted.contains(asset_id)
            || self.video_preview_errors.contains_key(asset_id)
            || self.video_preview_rx.is_some()
        {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.video_preview_rx = Some(rx);
        self.video_preview_attempted.insert(asset_id.clone());
        let worker_asset_id = asset_id.clone();
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-image-thumbnail".into())
            .spawn(move || {
                let result = read_image_preview(&path);
                let _ = tx.send(VideoPreviewMessage {
                    asset_id: worker_asset_id,
                    result,
                });
                ctx.request_repaint();
            })
        {
            self.video_preview_rx = None;
            self.video_preview_attempted.remove(&asset_id);
            self.video_preview_errors.insert(
                asset_id,
                format!("Impossible de préparer la vignette image : {error}"),
            );
        }
    }

    fn poll_video_preview(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.video_preview_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                self.video_preview_rx = None;
                match message.result {
                    Ok(image) => {
                        self.video_preview_errors.remove(&message.asset_id);
                        self.video_preview_textures.insert(
                            message.asset_id,
                            ctx.load_texture(
                                "studio-video-thumbnail",
                                image,
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                    }
                    Err(error) => {
                        self.video_preview_errors.insert(message.asset_id, error);
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.video_preview_rx = None;
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    pub fn request_waveform_preview(&mut self, asset_id: &str, path: &str, ctx: &egui::Context) {
        if self.waveform_attempted.contains(asset_id) || self.waveform_rx.is_some() {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.waveform_rx = Some(rx);
        self.waveform_attempted.insert(asset_id.clone());
        let worker_asset_id = asset_id.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("studio-waveform-preview".into())
            .spawn(move || {
                let result = read_waveform_preview(&path);
                let _ = tx.send(WaveformPreviewMessage {
                    asset_id: worker_asset_id,
                    result,
                });
                ctx.request_repaint();
            })
            .map_err(|error| {
                self.waveform_rx = None;
                self.waveform_attempted.remove(&asset_id);
                self.error = Some(format!("Impossible de charger la forme d’onde : {error}"));
            })
            .ok();
    }

    fn poll_waveform(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.waveform_rx else { return };
        match rx.try_recv() {
            Ok(message) => {
                self.waveform_rx = None;
                match message.result {
                    Ok(image) => {
                        self.waveform_textures.insert(
                            message.asset_id,
                            ctx.load_texture(
                                "studio-audio-waveform",
                                image,
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                    }
                    Err(error) => self.error = Some(error),
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.waveform_rx = None;
                self.error = Some("Le chargement de la forme d’onde s’est interrompu.".into());
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    /// Demande le profil de crêtes d’un média audio. Un seul calcul court à la
    /// fois : les autres clips le réclament à la frame suivante, quand celui-ci
    /// a rendu son résultat.
    pub fn request_peak_profile(
        &mut self,
        asset_id: &str,
        path: &str,
        duration_us: i64,
        ctx: &egui::Context,
    ) {
        if self.peak_attempted.contains(asset_id)
            || self.peak_rx.is_some()
            || !(1..=peak_profile::MAX_PEAK_PROFILE_DURATION_US).contains(&duration_us)
        {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.peak_rx = Some(rx);
        self.peak_attempted.insert(asset_id.clone());
        let worker_asset_id = asset_id.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("studio-peak-profile".into())
            .spawn(move || {
                let result = peak_profile::load_or_build(&path, duration_us);
                let _ = tx.send(PeakProfileMessage {
                    asset_id: worker_asset_id,
                    result,
                });
                ctx.request_repaint();
            })
            .map_err(|error| {
                self.peak_rx = None;
                self.peak_attempted.remove(&asset_id);
                self.error = Some(format!("Impossible de calculer les crêtes : {error}"));
            })
            .ok();
    }

    fn poll_peaks(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.peak_rx else { return };
        match rx.try_recv() {
            Ok(message) => {
                self.peak_rx = None;
                // Un échec se tait : le timeline garde le corps plein du clip
                // et le média marqué n’est pas ressassé à chaque rendu.
                if let Ok(profile) = message.result {
                    self.peak_profiles.insert(message.asset_id, profile);
                    ctx.request_repaint();
                }
            }
            Err(TryRecvError::Disconnected) => self.peak_rx = None,
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn start_save(&mut self) {
        if self.saving {
            return;
        }
        let Some(composition) = self.active.clone() else {
            return;
        };
        let project_id = self.project_id.clone();
        if project_id.is_empty() || composition.project_id != project_id {
            return;
        }
        let composition_id = composition.composition_id.clone();
        let edit_revision = self.edit_revision;
        let (tx, rx) = mpsc::channel();
        self.saving = true;
        self.saving_revision = Some(edit_revision);
        self.save_rx = Some(rx);
        let spawned = thread::Builder::new()
            .name("studio-composition-save".into())
            .spawn(move || {
                let result =
                    StudioStore::open().and_then(|mut store| store.save_composition(&composition));
                let _ = tx.send(CompositionSaveMessage {
                    project_id,
                    composition_id,
                    edit_revision,
                    result,
                });
            });
        if let Err(error) = spawned {
            self.saving = false;
            self.saving_revision = None;
            self.save_rx = None;
            self.dirty = true;
            self.error = Some(format!(
                "Impossible de lancer la sauvegarde du montage : {error}"
            ));
        }
    }

    fn request_file_import(&mut self, intent: ImportIntent, ctx: &egui::Context) {
        if self.loading || self.load_failed || self.active.is_none() {
            self.error =
                Some("Attends la fin du chargement du montage avant d’importer un média.".into());
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return;
        }
        self.open_media_file_dialog(intent, self.active_track_id(), None, ctx);
    }

    fn open_media_file_dialog(
        &mut self,
        intent: ImportIntent,
        target_track_id: Option<String>,
        replacement_asset_id: Option<String>,
        ctx: &egui::Context,
    ) {
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.file_dialog_rx = Some(rx);
        self.file_dialog_intent = Some(intent);
        self.file_dialog_track_id = target_track_id;
        self.file_dialog_context = replacement_asset_id.as_ref().and_then(|asset_id| {
            let composition = self.active.as_ref()?;
            let asset = composition.asset(asset_id)?;
            Some(FileDialogContext {
                project_id: self.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                source: replacement_source_identity(asset),
            })
        });
        if replacement_asset_id.is_some() && self.file_dialog_context.is_none() {
            self.file_dialog_rx = None;
            self.file_dialog_intent = None;
            self.file_dialog_track_id = None;
            self.error =
                Some("Aucun montage actif ne peut recevoir le média de remplacement.".into());
            return;
        }
        let ctx = ctx.clone();
        let spawned = thread::Builder::new()
            .name("studio-composition-file-dialog".into())
            .spawn(move || {
                let replacing = replacement_asset_id.is_some();
                let dialog = rfd::FileDialog::new().set_title(match (replacing, intent) {
                    (false, ImportIntent::AnyMedia) => "Importer des médias dans le montage",
                    (false, ImportIntent::Image) => "Ajouter une image fixe au montage",
                    (false, ImportIntent::Video) => "Ajouter une vidéo au montage",
                    (false, ImportIntent::OpenToonzAnimation) => "Importer une animation OpenToonz",
                    (false, ImportIntent::Audio(_)) => "Ajouter un média audio au montage",
                    (true, ImportIntent::Image) => "Choisir l’image de remplacement",
                    (true, ImportIntent::Video) => "Choisir la vidéo de remplacement",
                    (true, ImportIntent::OpenToonzAnimation) => {
                        "Choisir le rendu OpenToonz de remplacement"
                    }
                    (true, ImportIntent::Audio(_)) => "Choisir le média audio de remplacement",
                    (true, ImportIntent::AnyMedia) => "Choisir le média de remplacement",
                });
                let picked: Vec<PathBuf> = match intent {
                    ImportIntent::AnyMedia => {
                        let mut extensions = super::super::media::supported_image_extensions();
                        extensions
                            .extend(["mp4", "aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"]);
                        let filtered = dialog.add_filter("Vidéos, audios et photos", &extensions);
                        if replacing {
                            filtered.pick_file().into_iter().collect()
                        } else {
                            filtered.pick_files().unwrap_or_default()
                        }
                    }
                    ImportIntent::Image => dialog
                        .add_filter(
                            "Images fixes",
                            &super::super::media::supported_image_extensions(),
                        )
                        .pick_file()
                        .into_iter()
                        .collect(),
                    ImportIntent::Video => dialog
                        .add_filter("Vidéo MP4 H.264", &["mp4"])
                        .pick_file()
                        .into_iter()
                        .collect(),
                    ImportIntent::OpenToonzAnimation => dialog
                        .add_filter("Animation OpenToonz WebM VP9 avec alpha", &["webm"])
                        .pick_file()
                        .into_iter()
                        .collect(),
                    ImportIntent::Audio(_) => dialog
                        .add_filter(
                            "Audio",
                            &["aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"],
                        )
                        .pick_file()
                        .into_iter()
                        .collect(),
                };
                let _ = tx.send(picked);
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.file_dialog_rx = None;
            self.file_dialog_intent = None;
            self.file_dialog_track_id = None;
            self.file_dialog_context = None;
            self.error = Some(format!(
                "Impossible d’ouvrir le sélecteur de médias : {error}"
            ));
        }
    }

    fn poll_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.file_dialog_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(mut paths) => {
                let intent = self.file_dialog_intent.take();
                let target_track_id = self.file_dialog_track_id.take();
                let dialog_context = self.file_dialog_context.take();
                let clip_replace_id = self.pending_clip_replace_id.take();
                self.file_dialog_rx = None;
                if paths.is_empty() {
                    ctx.request_repaint();
                    return;
                }
                let Some(intent) = intent else {
                    ctx.request_repaint();
                    return;
                };
                if paths.len() > 1 && dialog_context.is_none() && clip_replace_id.is_none() {
                    if self.active.is_none() {
                        let composition =
                            Composition::blank(&self.project_id, "Montage sans titre");
                        self.set_active(composition, false);
                    }
                    let _ = self.request_media_import_from_paths(paths, ctx);
                    ctx.request_repaint();
                    return;
                }
                let path = paths.remove(0);
                let intent = if matches!(intent, ImportIntent::AnyMedia) {
                    match media_import_intent_for_path(&path) {
                        Some(intent) => intent,
                        None => {
                            self.error =
                                Some("Le format du média choisi n’est pas pris en charge.".into());
                            ctx.request_repaint();
                            return;
                        }
                    }
                } else {
                    intent
                };
                let mut replacement_source = None;
                if let Some(context) = dialog_context {
                    let context_matches = context.project_id == self.project_id
                        && self.active.as_ref().is_some_and(|active| {
                            active.composition_id == context.composition_id
                                && active.asset(&context.source.asset_id).is_some_and(|asset| {
                                    asset_matches_identity(asset, &context.source)
                                })
                        });
                    if !context_matches {
                        self.error = Some(
                            "Le projet ou le montage actif a changé; le remplacement est annulé."
                                .into(),
                        );
                        ctx.request_repaint();
                        return;
                    }
                    replacement_source = Some(context.source);
                }
                if self.active.is_none() {
                    let composition = Composition::blank(&self.project_id, "Montage sans titre");
                    self.set_active(composition, false);
                }
                self.pending_clip_replace_id = clip_replace_id;
                self.start_asset_import_at(
                    path,
                    intent,
                    None,
                    target_track_id,
                    false,
                    replacement_source,
                    true,
                    None,
                    ctx,
                );
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.file_dialog_rx = None;
                self.file_dialog_intent = None;
                self.file_dialog_track_id = None;
                self.file_dialog_context = None;
                self.pending_clip_replace_id = None;
                self.error = Some("Le sélecteur de médias s’est interrompu.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn start_asset_import_at(
        &mut self,
        path: PathBuf,
        intent: ImportIntent,
        insert_start_us: Option<i64>,
        target_track_id: Option<String>,
        delete_source_after_import: bool,
        replacement_source: Option<ReplacementSourceIdentity>,
        insert_on_timeline: bool,
        expected_source_sha256: Option<String>,
        ctx: &egui::Context,
    ) {
        let Some(composition) = self.active.as_ref() else {
            return;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let worker_project_id = project_id.clone();
        let worker_composition_id = composition_id.clone();
        let voiceover_generation = self.pending_voiceover_generation.take();
        let replace_candidate_clip_id = self.pending_voiceover_replace_clip_id.take();
        let voiceover_track_to_create = self.pending_voiceover_track_to_create.take();
        let replace_clip_id = self.pending_clip_replace_id.take();
        let kind = match intent {
            ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
            ImportIntent::Image => CompositionAssetKind::Image,
            ImportIntent::Video | ImportIntent::OpenToonzAnimation => CompositionAssetKind::Video,
            ImportIntent::Audio(_) => CompositionAssetKind::Audio,
        };
        let (tx, rx) = mpsc::channel();
        self.import_rx = Some(rx);
        let ctx = ctx.clone();
        let source_cleanup_path = delete_source_after_import.then(|| path.clone());
        let spawned = thread::Builder::new()
            .name("studio-composition-media-import".into())
            .spawn(move || {
                let result = import_composition_asset(
                    &worker_project_id,
                    &worker_composition_id,
                    &path,
                    kind,
                );
                let replacement_source_check = replacement_source
                    .as_ref()
                    .map(|source| inspect_media_asset(&source.path, &source.sha256, None));
                let imported_asset_fingerprint =
                    result.as_ref().ok().and_then(fingerprint_imported_asset);
                if let Err(mpsc::SendError(message)) = tx.send(AssetImportMessage {
                    project_id,
                    composition_id,
                    intent,
                    insert_on_timeline,
                    expected_source_sha256,
                    insert_start_us,
                    target_track_id,
                    source_cleanup_path,
                    replacement_source,
                    replacement_source_check,
                    imported_asset_fingerprint,
                    voiceover_generation,
                    replace_candidate_clip_id,
                    voiceover_track_to_create,
                    replace_clip_id,
                    result,
                })
                    && let Ok(asset) = message.result {
                        let _ = std::fs::remove_file(&asset.path);
                        if let Some(waveform_path) = asset.waveform_path {
                            let _ = std::fs::remove_file(waveform_path);
                        }
                    }
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.import_rx = None;
            self.error = Some(format!("Impossible de lancer l’import du média : {error}"));
        }
    }

    fn poll_recording(&mut self, ctx: &egui::Context) {
        let Some(event) = self.timeline_tools.poll_recording(ctx) else {
            return;
        };
        match event {
            RecordingEvent::Started(device) => {
                self.notice = Some(format!("Enregistrement en cours · {device}"));
            }
            RecordingEvent::Finished {
                project_id,
                composition_id,
                track_id,
                start_us,
                result,
            } => match result {
                Ok(Some(path))
                    if project_id == self.project_id
                        && self
                            .active
                            .as_ref()
                            .is_some_and(|active| active.composition_id == composition_id) =>
                {
                    if self.import_rx.is_some() || self.file_dialog_rx.is_some() {
                        let _ = std::fs::remove_file(path);
                        self.error = Some(
                            "La voix off a été enregistrée, mais un autre import est en cours."
                                .into(),
                        );
                    } else {
                        self.start_asset_import_at(
                            path,
                            ImportIntent::Audio(AudioClipKind::Voiceover),
                            Some(start_us),
                            Some(track_id),
                            true,
                            None,
                            true,
                            None,
                            ctx,
                        );
                    }
                }
                Ok(Some(path)) => {
                    let _ = std::fs::remove_file(path);
                }
                Ok(None) => self.notice = None,
                Err(error) => {
                    self.notice = None;
                    self.error = Some(error);
                }
            },
        }
    }

    fn poll_asset_import(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.import_rx else { return };
        match rx.try_recv() {
            Ok(message) => {
                self.import_rx = None;
                let expected_gemini_sha256 = self.gemini_import_expected_sha256.take();
                let AssetImportMessage {
                    project_id,
                    composition_id,
                    intent,
                    insert_on_timeline,
                    expected_source_sha256,
                    insert_start_us,
                    target_track_id,
                    source_cleanup_path,
                    replacement_source,
                    replacement_source_check,
                    imported_asset_fingerprint,
                    voiceover_generation,
                    replace_candidate_clip_id,
                    voiceover_track_to_create,
                    replace_clip_id,
                    result,
                } = message;
                if let (Some(expected), Ok(asset)) = (&expected_gemini_sha256, &result)
                    && !asset.sha256.eq_ignore_ascii_case(expected) {
                        if let Ok(asset) = result {
                            remove_imported_asset(asset);
                        }
                        self.error = Some(
                            "Le rendu importé diffère de la génération vocale attendue ; insertion annulée."
                                .into(),
                        );
                        ctx.request_repaint();
                        return;
                    }
                if let (Some(expected), Ok(asset)) = (&expected_source_sha256, &result)
                    && !asset.sha256.eq_ignore_ascii_case(expected) {
                        if let Ok(asset) = result {
                            remove_imported_asset(asset);
                        }
                        self.error = Some(
                            "L’artefact SVG a changé depuis son enregistrement; son import a été annulé."
                                .into(),
                        );
                        ctx.request_repaint();
                        return;
                    }
                let context_matches = project_id == self.project_id
                    && self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.composition_id == composition_id);
                if !context_matches {
                    if let Ok(asset) = result {
                        remove_imported_asset(asset);
                    }
                    self.error = Some(if source_cleanup_path.is_some() {
                        "Le projet ou le montage actif a changé; le média importé a été écarté et l’enregistrement source a été conservé.".into()
                    } else {
                        "Le projet ou le montage actif a changé; le média importé a été écarté."
                            .into()
                    });
                    ctx.request_repaint();
                    return;
                }
                if let Some(source) = replacement_source.as_ref() {
                    match (result, replacement_source_check) {
                        (Ok(asset), Some(source_check)) => {
                            self.commit_missing_asset_replacement(
                                source,
                                asset,
                                source_check,
                                imported_asset_fingerprint,
                            );
                        }
                        (Ok(asset), None) => {
                            remove_imported_asset(asset);
                            self.error = Some(
                                "La disponibilité de la source n’a pas pu être vérifiée; le remplacement est annulé.".into(),
                            );
                        }
                        (Err(error), _) => self.error = Some(error),
                    }
                    ctx.request_repaint();
                    return;
                }
                if let Some(clip_id) = replace_clip_id {
                    match result {
                        Ok(asset) => self.commit_single_clip_replacement(asset, &clip_id),
                        Err(error) => self.error = Some(error),
                    }
                    ctx.request_repaint();
                    return;
                }
                if !insert_on_timeline {
                    match result {
                        Ok(asset) => {
                            let updated = self.active.as_ref().map(|active| {
                                let mut candidate = active.clone();
                                if candidate.asset(&asset.asset_id).is_some() {
                                    return Err(
                                        "Ce média existe déjà dans la bibliothèque du montage."
                                            .to_owned(),
                                    );
                                }
                                candidate.assets.push(asset.clone());
                                candidate.validate().map(|()| candidate)
                            });
                            match updated {
                                Some(Ok(candidate)) => {
                                    self.snapshot_undo();
                                    self.active = Some(candidate);
                                    self.asset_path_statuses
                                        .insert(asset.asset_id.clone(), (asset.path.clone(), None));
                                    if let Some(fingerprint) = imported_asset_fingerprint {
                                        self.asset_path_fingerprints
                                            .insert(asset.asset_id.clone(), fingerprint);
                                    }
                                    self.mark_changed();
                                    self.notice = Some(
                                        "Le média a été ajouté à la bibliothèque du montage; glisse-le ensuite sur la timeline.".into(),
                                    );
                                }
                                Some(Err(error)) => {
                                    self.error = Some(format!(
                                        "Le média ne peut pas être ajouté à la bibliothèque : {error}"
                                    ));
                                    remove_imported_asset(asset);
                                }
                                None => {
                                    self.error = Some(
                                        "Le montage actif a disparu avant l’ajout du média.".into(),
                                    );
                                    remove_imported_asset(asset);
                                }
                            }
                        }
                        Err(error) => self.error = Some(error),
                    }
                    ctx.request_repaint();
                    return;
                }
                match result {
                    Ok(asset) => {
                        let track_id =
                            target_track_id.unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
                        let requested_start_us = insert_start_us.unwrap_or(self.playhead_us);
                        let insertion = self.active.as_ref().map(|active| {
                            if let Some(generation) = voiceover_generation.as_ref() {
                                if let Some(clip_id) = replace_candidate_clip_id.as_deref() {
                                    build_replaced_voiceover_candidate(
                                        active,
                                        &asset,
                                        clip_id,
                                        generation,
                                    )
                                } else {
                                    let mut insertion_base = active.clone();
                                    let track_result =
                                        if let Some(track) = voiceover_track_to_create.as_ref() {
                                            if insertion_base.track_index(&track.track_id).is_some() {
                                                Err(
                                                    "La piste Voix préparée existe déjà; l’import est annulé."
                                                        .to_owned(),
                                                )
                                            } else {
                                                insertion_base.tracks.push(track.clone());
                                                insertion_base.validate()
                                            }
                                        } else {
                                            Ok(())
                                        };
                                    track_result.and_then(|()| {
                                        build_imported_asset_composition(
                                            &insertion_base,
                                            &asset,
                                            intent,
                                            &track_id,
                                            requested_start_us,
                                        )
                                    })
                                    .map(|(mut candidate, clip_id, start_us, shifted)| {
                                        if let Some(clip) = candidate
                                            .audio_clips
                                            .iter_mut()
                                            .find(|clip| clip.clip_id == clip_id)
                                        {
                                            clip.narration_text = generation.source_text.clone();
                                            clip.voiceover_generation = Some(generation.clone());
                                        }
                                        (candidate, clip_id, start_us, shifted)
                                    })
                                }
                            } else {
                                build_imported_asset_composition(
                                    active,
                                    &asset,
                                    intent,
                                    &track_id,
                                    requested_start_us,
                                )
                            }
                        });
                        match insertion {
                            Some(Ok((candidate, selected_clip_id, inserted_start_us, shifted))) => {
                                let inserted_track_id = candidate
                                    .clip_timing_on_track(&selected_clip_id)
                                    .map(|(_, _, track_id)| track_id.to_owned())
                                    .unwrap_or(track_id);
                                self.snapshot_undo();
                                self.active = Some(candidate);
                                self.asset_path_statuses
                                    .insert(asset.asset_id.clone(), (asset.path.clone(), None));
                                if let Some(fingerprint) = imported_asset_fingerprint {
                                    self.asset_path_fingerprints
                                        .insert(asset.asset_id.clone(), fingerprint);
                                }
                                self.selected_track_id = Some(inserted_track_id);
                                self.selected_clip_id = Some(selected_clip_id);
                                self.mark_changed();
                                self.notice = Some(if replace_candidate_clip_id.is_some() {
                                    if shifted {
                                        format!(
                                            "Prise régénérée et déplacée dans un intervalle libre à {:.3} s.",
                                            inserted_start_us as f64 / 1_000_000.0
                                        )
                                    } else {
                                        "Prise candidate remplacée par la nouvelle génération."
                                            .into()
                                    }
                                } else if voiceover_generation.is_some() && shifted {
                                    format!(
                                        "Prise candidate ajoutée dans un intervalle libre à {:.3} s.",
                                        inserted_start_us as f64 / 1_000_000.0
                                    )
                                } else if voiceover_generation.is_some() {
                                    "Prise candidate ajoutée à la timeline.".into()
                                } else if shifted {
                                    format!(
                                        "Le média a été placé dans un intervalle libre à {:.3} s sur cette piste.",
                                        inserted_start_us as f64 / 1_000_000.0
                                    )
                                } else {
                                    "Média ajouté au montage".into()
                                });
                                if let Some(source_path) = source_cleanup_path {
                                    let _ = std::fs::remove_file(source_path);
                                }
                            }
                            Some(Err(error)) => {
                                self.error = Some(if source_cleanup_path.is_some() {
                                    format!("{error} L’enregistrement source a été conservé.")
                                } else {
                                    error
                                });
                                remove_imported_asset(asset);
                            }
                            None => {
                                self.error = Some(
                                    "Le montage actif a disparu avant l’ajout du média.".into(),
                                );
                                remove_imported_asset(asset);
                            }
                        }
                    }
                    Err(error) => {
                        self.error = Some(if source_cleanup_path.is_some() {
                            format!("{error} L’enregistrement source a été conservé.")
                        } else {
                            error
                        });
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.import_rx = None;
                self.gemini_import_expected_sha256 = None;
                self.pending_voiceover_generation = None;
                self.pending_voiceover_replace_clip_id = None;
                self.error = Some("L’import du média s’est interrompu.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn set_active_after_load(&mut self, composition: Option<Composition>) {
        let preserve_previews =
            self.active
                .as_ref()
                .zip(composition.as_ref())
                .is_some_and(|(previous, next)| {
                    previous.composition_id == next.composition_id
                        && previous.revision == next.revision
                });
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_context_change();
            selection.take_notice()
        };
        self.timeline_drag = None;
        self.timeline_drag_history = None;
        self.pending_missing_asset_removal = None;
        self.pending_voiceover_generation = None;
        self.pending_voiceover_replace_clip_id = None;
        self.pending_voiceover_track_to_create = None;
        self.temporary_soloed_voiceover_clip_id = None;
        self.cancel_track_rename();
        self.cancel_chronology_rename();
        self.chronology_save_rx.clear();
        self.chronology_delete_rx.clear();
        self.active = composition;
        self.auto_blank_ephemeral = false;
        self.selected_clip_id = None;
        self.selected_track_id = self
            .active
            .as_ref()
            .and_then(|composition| composition.tracks.first())
            .map(|track| track.track_id.clone());
        self.playhead_us = 0;
        self.work_area = None;
        self.dirty = false;
        if share_notice.is_some() {
            self.notice = share_notice;
        }
        self.edit_revision = 0;
        self.load_failed = false;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        if !preserve_previews {
            self.video_preview_textures.clear();
            self.video_preview_attempted.clear();
            self.video_preview_errors.clear();
            self.asset_path_statuses.clear();
            self.asset_path_fingerprints.clear();
            self.asset_path_scan_at = None;
            self.waveform_textures.clear();
            self.waveform_attempted.clear();
            self.peak_profiles.clear();
            self.peak_attempted.clear();
        }
        self.video_preview_rx = None;
        self.asset_path_scan_rx = None;
        self.waveform_rx = None;
        self.peak_rx = None;
    }
}

fn limit_texture_cache<K: Eq + std::hash::Hash>(
    textures: &mut HashMap<K, egui::TextureHandle>,
    max_bytes: usize,
    preferred: Option<&K>,
) {
    let mut entries = std::mem::take(textures).into_iter().collect::<Vec<_>>();
    entries.sort_by_key(|(key, texture)| {
        let [width, height] = texture.size();
        let estimated_bytes = width.saturating_mul(height).saturating_mul(4);
        (
            !preferred.is_some_and(|preferred| preferred == key),
            estimated_bytes,
        )
    });

    let mut used_bytes = 0usize;
    for (key, texture) in entries {
        let [width, height] = texture.size();
        let estimated_bytes = width.saturating_mul(height).saturating_mul(4);
        if estimated_bytes <= max_bytes.saturating_sub(used_bytes) {
            used_bytes = used_bytes.saturating_add(estimated_bytes);
            textures.insert(key, texture);
        }
    }
}

fn timeline_clip_data(composition: &Composition, clip_id: &str) -> Option<TimelineClipData> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
        .map(TimelineClipData::Video)
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Image)
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Text)
        })
        .or_else(|| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Graphic)
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Quiz)
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Audio)
        })
        .or_else(|| {
            composition
                .image_sequencers
                .iter()
                .find(|instance| instance.instance_id == clip_id)
                .cloned()
                .map(TimelineClipData::Sequencer)
        })
}

fn timeline_clip_track_id(clip: &TimelineClipData) -> &str {
    match clip {
        TimelineClipData::Video(clip) => &clip.track_id,
        TimelineClipData::Image(clip) => &clip.track_id,
        TimelineClipData::Text(clip) => &clip.track_id,
        TimelineClipData::Graphic(clip) => &clip.track_id,
        TimelineClipData::Quiz(clip) => &clip.track_id,
        TimelineClipData::Audio(clip) => &clip.track_id,
        TimelineClipData::Sequencer(clip) => &clip.track_id,
    }
}

fn timeline_clip_id(clip: &TimelineClipData) -> &str {
    match clip {
        TimelineClipData::Video(clip) => &clip.clip_id,
        TimelineClipData::Image(clip) => &clip.clip_id,
        TimelineClipData::Text(clip) => &clip.clip_id,
        TimelineClipData::Graphic(clip) => &clip.clip_id,
        TimelineClipData::Quiz(clip) => &clip.clip_id,
        TimelineClipData::Audio(clip) => &clip.clip_id,
        TimelineClipData::Sequencer(clip) => &clip.instance_id,
    }
}

fn timeline_clip_bounds(clip: &TimelineClipData) -> (i64, i64) {
    match clip {
        TimelineClipData::Video(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Image(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Text(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Graphic(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Quiz(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Audio(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Sequencer(clip) => (clip.start_us, clip.duration_us),
    }
}

fn image_sequencer_drag_bounds(
    original_start_us: i64,
    original_duration_us: i64,
    mode: TimelineDragMode,
    delta_us: i64,
    minimum_duration_us: i64,
) -> (i64, i64) {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let minimum_duration_us = minimum_duration_us.max(1).min(original_duration_us.max(1));
    match mode {
        TimelineDragMode::Move => (
            original_start_us.saturating_add(delta_us).clamp(
                0,
                MAX_COMPOSITION_DURATION_US.saturating_sub(original_duration_us),
            ),
            original_duration_us,
        ),
        TimelineDragMode::TrimStart => {
            let actual_delta = delta_us.clamp(
                -original_start_us,
                original_duration_us.saturating_sub(minimum_duration_us),
            );
            (
                original_start_us.saturating_add(actual_delta),
                original_duration_us.saturating_sub(actual_delta),
            )
        }
        TimelineDragMode::TrimEnd => {
            let maximum_duration = MAX_COMPOSITION_DURATION_US.saturating_sub(original_start_us);
            let duration_us = if maximum_duration >= minimum_duration_us {
                original_duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original_duration_us
            };
            (original_start_us, duration_us)
        }
    }
}

fn sequence_range_conflict(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    composition.sequences.iter().any(|sequence| {
        sequence.clip_ids.iter().any(|clip_id| {
            composition.clip_timing_on_track(clip_id).is_some_and(
                |(member_start_us, member_duration_us, member_track_id)| {
                    member_track_id == track_id
                        && start_us < member_start_us.saturating_add(member_duration_us)
                        && end_us > member_start_us
                },
            )
        })
    })
}

fn timeline_drag_range_overlaps_sequence(
    composition: &Composition,
    drag: &TimelineDrag,
    delta_us: i64,
    target_track_id: Option<&str>,
    minimum_duration_us: i64,
) -> bool {
    let original_track_id = timeline_clip_track_id(&drag.original);
    let collision_track_id = if matches!(drag.mode, TimelineDragMode::Move) {
        target_track_id.unwrap_or(original_track_id)
    } else {
        original_track_id
    };
    let mut preview = drag.original.clone();
    match &mut preview {
        TimelineClipData::Video(clip) => {
            let original = clip.clone();
            let other_clips = composition
                .video_clips
                .iter()
                .filter(|candidate| {
                    candidate.clip_id != drag.clip_id && candidate.track_id == collision_track_id
                })
                .cloned()
                .collect::<Vec<_>>();
            let source_duration_us = composition
                .asset(&original.asset_id)
                .map(|asset| asset.duration_us);
            if !apply_video_timeline_change(
                clip,
                &original,
                &other_clips,
                drag.mode,
                delta_us,
                source_duration_us,
                minimum_duration_us,
            ) {
                return false;
            }
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Image(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Text(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Graphic(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Quiz(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Audio(clip) => {
            let original = clip.clone();
            let source_duration_us = composition
                .asset(&original.asset_id)
                .map(|asset| asset.duration_us);
            apply_timeline_change(
                clip,
                original.start_us,
                original.source_in_us,
                original.duration_us,
                drag.mode,
                delta_us,
                source_duration_us,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Sequencer(clip) => {
            let (start_us, duration_us) = image_sequencer_drag_bounds(
                clip.start_us,
                clip.duration_us,
                drag.mode,
                delta_us,
                minimum_duration_us,
            );
            clip.start_us = start_us;
            clip.duration_us = duration_us;
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
    }
    let (start_us, duration_us) = timeline_clip_bounds(&preview);
    if sequence_range_conflict(
        composition,
        timeline_clip_track_id(&preview),
        start_us,
        duration_us,
    ) {
        return true;
    }
    if matches!(drag.mode, TimelineDragMode::Move) {
        for linked in &drag.linked_originals {
            let (start_us, duration_us) = timeline_clip_bounds(linked);
            let start_us = start_us.saturating_add(delta_us).clamp(
                0,
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(duration_us),
            );
            if sequence_range_conflict(
                composition,
                timeline_clip_track_id(linked),
                start_us,
                duration_us,
            ) {
                return true;
            }
        }
    }
    false
}

fn snap_timeline_drag_delta(
    composition: &Composition,
    drag: &TimelineDrag,
    delta_us: i64,
    playhead_us: i64,
    tolerance_us: i64,
    additional_dragged_ids: &HashSet<String>,
) -> i64 {
    if tolerance_us <= 0 {
        return delta_us;
    }
    let (start_us, duration_us) = timeline_clip_bounds(&drag.original);
    let edges = match drag.mode {
        TimelineDragMode::Move => [Some(start_us), Some(start_us.saturating_add(duration_us))],
        TimelineDragMode::TrimStart => [Some(start_us), None],
        TimelineDragMode::TrimEnd => [Some(start_us.saturating_add(duration_us)), None],
    };
    let mut dragged_ids = additional_dragged_ids.clone();
    dragged_ids.extend(
        drag.linked_originals
            .iter()
            .map(|clip| timeline_clip_id(clip).to_owned()),
    );
    dragged_ids.insert(drag.clip_id.clone());
    let mut targets = vec![playhead_us.max(0)];
    for clip in composition
        .video_clips
        .iter()
        .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us))
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us)),
        )
    {
        if !dragged_ids.contains(clip.0) {
            targets.push(clip.1.max(0));
            targets.push(clip.1.saturating_add(clip.2).max(0));
        }
    }
    let best = edges
        .iter()
        .flatten()
        .flat_map(|source_edge| {
            targets.iter().map(move |target| {
                let edge = source_edge.saturating_add(delta_us);
                (edge.abs_diff(*target), *source_edge, *target)
            })
        })
        .filter(|(distance, _, _)| *distance <= tolerance_us as u64)
        .min_by_key(|(distance, _, target)| (*distance, *target));
    let Some((_, source_edge, target)) = best else {
        return delta_us;
    };
    let target = snap_to_frame(target, composition.fps_num, composition.fps_den);
    quantize_delta_to_frame(
        target.saturating_sub(source_edge),
        composition.fps_num,
        composition.fps_den,
    )
}

fn move_linked_group(
    composition: &mut Composition,
    drag: &TimelineDrag,
    requested_delta_us: i64,
    target_track_id: Option<&str>,
) -> bool {
    let Some(delta_us) =
        linked_group_move_delta(composition, drag, requested_delta_us, target_track_id)
    else {
        return false;
    };
    for original in std::iter::once(&drag.original).chain(drag.linked_originals.iter()) {
        let (start_us, _) = timeline_clip_bounds(original);
        let clip_id = timeline_clip_id(original);
        let new_start_us = start_us.saturating_add(delta_us);
        if let Some(clip) = composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .image_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .graphic_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .quiz_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .audio_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        }
    }
    composition.normalize_linked_clip_groups();
    true
}

fn linked_group_move_delta(
    composition: &Composition,
    drag: &TimelineDrag,
    requested_delta_us: i64,
    target_track_id: Option<&str>,
) -> Option<i64> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let members = std::iter::once(&drag.original)
        .chain(drag.linked_originals.iter())
        .collect::<Vec<_>>();
    let mut minimum_delta_us = i64::MIN;
    let mut maximum_delta_us = i64::MAX;
    for member in &members {
        let (start_us, duration_us) = timeline_clip_bounds(member);
        minimum_delta_us = minimum_delta_us.max(start_us.saturating_neg());
        maximum_delta_us = maximum_delta_us.min(
            MAX_COMPOSITION_DURATION_US
                .saturating_sub(start_us)
                .saturating_sub(duration_us),
        );
    }
    if minimum_delta_us > maximum_delta_us {
        return None;
    }
    let requested_delta_us = requested_delta_us.clamp(minimum_delta_us, maximum_delta_us);
    let frame_us = frame_duration_us(composition.fps_num, composition.fps_den);
    let linked_ids = members
        .iter()
        .map(|member| timeline_clip_id(member).to_owned())
        .collect::<HashSet<_>>();
    let mut candidates = vec![
        requested_delta_us,
        0_i64.clamp(minimum_delta_us, maximum_delta_us),
        minimum_delta_us,
        maximum_delta_us,
    ];
    for member in &members {
        let TimelineClipData::Video(video) = member else {
            continue;
        };
        let collision_track_id = if video.clip_id == drag.clip_id {
            target_track_id.unwrap_or(video.track_id.as_str())
        } else {
            video.track_id.as_str()
        };
        for obstacle in composition.video_clips.iter().filter(|obstacle| {
            obstacle.track_id == collision_track_id && !linked_ids.contains(&obstacle.clip_id)
        }) {
            let member_end_us = video.start_us.saturating_add(video.duration_us);
            let boundaries = [
                obstacle.start_us.saturating_sub(member_end_us),
                obstacle
                    .start_us
                    .saturating_add(obstacle.duration_us)
                    .saturating_sub(video.start_us),
            ];
            for boundary in boundaries {
                for frame_offset in [-frame_us, 0, frame_us] {
                    candidates.push(
                        quantize_delta_to_frame(
                            boundary.saturating_add(frame_offset),
                            composition.fps_num,
                            composition.fps_den,
                        )
                        .clamp(minimum_delta_us, maximum_delta_us),
                    );
                }
            }
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
        .into_iter()
        .filter(|delta| {
            let videos = members
                .iter()
                .filter_map(|member| match member {
                    TimelineClipData::Video(video) => Some((
                        video,
                        video.start_us.saturating_add(*delta),
                        video.duration_us,
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let group_video_ids = members
                .iter()
                .filter_map(|member| match member {
                    TimelineClipData::Video(video) => Some(video.clip_id.as_str()),
                    _ => None,
                })
                .collect::<HashSet<_>>();
            let group_videos_do_not_overlap =
                videos
                    .iter()
                    .enumerate()
                    .all(|(index, (video, start_us, duration_us))| {
                        let track_id = if video.clip_id == drag.clip_id {
                            target_track_id.unwrap_or(video.track_id.as_str())
                        } else {
                            video.track_id.as_str()
                        };
                        videos.iter().skip(index + 1).all(
                            |(other, other_start_us, other_duration_us)| {
                                let other_track_id = if other.clip_id == drag.clip_id {
                                    target_track_id.unwrap_or(other.track_id.as_str())
                                } else {
                                    other.track_id.as_str()
                                };
                                track_id != other_track_id
                                    || start_us.saturating_add(*duration_us) <= *other_start_us
                                    || other_start_us.saturating_add(*other_duration_us)
                                        <= *start_us
                            },
                        )
                    });
            group_videos_do_not_overlap
                && videos.iter().all(|(video, start_us, duration_us)| {
                    let collision_track_id = if video.clip_id == drag.clip_id {
                        target_track_id.unwrap_or(video.track_id.as_str())
                    } else {
                        video.track_id.as_str()
                    };
                    let end_us = (*start_us).saturating_add(*duration_us);
                    composition
                        .video_clips
                        .iter()
                        .filter(|obstacle| {
                            obstacle.track_id == collision_track_id
                                && !group_video_ids.contains(obstacle.clip_id.as_str())
                        })
                        .all(|obstacle| {
                            end_us <= obstacle.start_us
                                || *start_us
                                    >= obstacle.start_us.saturating_add(obstacle.duration_us)
                        })
                })
        })
        .min_by_key(|delta| (delta.abs_diff(requested_delta_us), delta.abs_diff(0)))
}

fn frame_duration_us(fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return 33_334;
    }
    (1_000_000_i64.saturating_mul(i64::from(fps_den)))
        .saturating_add(i64::from(fps_num) - 1)
        .checked_div(i64::from(fps_num))
        .unwrap_or(1)
        .max(1)
}

fn quantize_delta_to_frame(delta_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return delta_us;
    }
    let frame = (delta_us as f64 * fps_num as f64 / (1_000_000.0 * fps_den.max(1) as f64)).round();
    (frame * 1_000_000.0 * fps_den.max(1) as f64 / fps_num.max(1) as f64).round() as i64
}

trait TimelineMutableClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        mode: TimelineDragMode,
        original_start_us: i64,
        original_duration_us: i64,
    );
}

impl TimelineMutableClip for VideoClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.source_in_us = source_in_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for TextClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for GraphicClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for AudioClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.source_in_us = source_in_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for ImageClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.duration_us = duration_us;
        self.auto_timing = false;
    }
}

impl TimelineMutableClip for QuizClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        mode: TimelineDragMode,
        original_start_us: i64,
        original_duration_us: i64,
    ) {
        let mut seconds = (duration_us.max(0) + 500_000) / 1_000_000;
        if matches!(mode, TimelineDragMode::TrimStart) {
            let original_end_us = original_start_us.saturating_add(original_duration_us);
            let maximum_seconds = original_end_us / 1_000_000;
            seconds = seconds.min(maximum_seconds.max(1));
            self.start_us = original_end_us.saturating_sub(seconds * 1_000_000);
        } else {
            self.start_us = start_us;
            if matches!(mode, TimelineDragMode::TrimEnd) {
                let maximum_seconds =
                    crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                        .saturating_sub(original_start_us)
                        / 1_000_000;
                seconds = seconds.min(maximum_seconds.max(1));
            }
        }
        let seconds = seconds.clamp(
            i64::from(crate::quiz_video::MIN_DURATION_SECONDS),
            i64::from(crate::quiz_video::MAX_DURATION_SECONDS),
        ) as u32;
        self.set_duration_seconds(seconds);
    }
}

fn snap_to_frame(time_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return time_us.max(0);
    }
    let frame = (time_us.max(0) as f64 * fps_num as f64 / (1_000_000.0 * fps_den as f64)).round();
    (frame * 1_000_000.0 * fps_den as f64 / fps_num as f64).round() as i64
}

fn apply_timeline_change<T: TimelineMutableClip>(
    clip: &mut T,
    original_start_us: i64,
    original_source_in_us: i64,
    original_duration_us: i64,
    mode: TimelineDragMode,
    delta_us: i64,
    source_duration_us: Option<i64>,
    minimum_duration_us: i64,
) {
    let minimum_duration_us = minimum_duration_us.max(1).min(original_duration_us.max(1));
    let (start_us, source_in_us, duration_us) = match mode {
        TimelineDragMode::Move => (
            original_start_us.saturating_add(delta_us).clamp(
                0,
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(original_duration_us),
            ),
            original_source_in_us,
            original_duration_us,
        ),
        TimelineDragMode::TrimStart => {
            let minimum_delta = source_duration_us.map_or(-original_start_us, |_| {
                -original_start_us.min(original_source_in_us)
            });
            let actual_delta = delta_us.clamp(
                minimum_delta,
                original_duration_us.saturating_sub(minimum_duration_us),
            );
            (
                original_start_us.saturating_add(actual_delta),
                if source_duration_us.is_some() {
                    original_source_in_us.saturating_add(actual_delta)
                } else {
                    0
                },
                original_duration_us.saturating_sub(actual_delta),
            )
        }
        TimelineDragMode::TrimEnd => {
            let mut maximum_duration =
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(original_start_us);
            if let Some(source_duration_us) = source_duration_us {
                maximum_duration =
                    maximum_duration.min(source_duration_us.saturating_sub(original_source_in_us));
            }
            let duration_us = if maximum_duration >= minimum_duration_us {
                original_duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original_duration_us
            };
            (original_start_us, original_source_in_us, duration_us)
        }
    };
    clip.set_timeline_values(
        start_us,
        source_in_us,
        duration_us,
        mode,
        original_start_us,
        original_duration_us,
    );
}

fn apply_text_timeline_change(
    clip: &mut TextClip,
    original: &TextClip,
    other_clips: &[TextClip],
    mode: TimelineDragMode,
    delta_us: i64,
    minimum_duration_us: i64,
) {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let minimum_duration_us = minimum_duration_us.max(1).min(original.duration_us.max(1));
    let original_end_us = original.start_us.saturating_add(original.duration_us);
    match mode {
        TimelineDragMode::Move => {
            let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(original.duration_us);
            let start_us = original
                .start_us
                .saturating_add(delta_us)
                .clamp(0, maximum_start);
            clip.set_timeline_values(
                start_us,
                0,
                original.duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
        }
        TimelineDragMode::TrimStart => {
            let previous_end = other_clips
                .iter()
                .map(|other| other.start_us.saturating_add(other.duration_us))
                .filter(|end| *end <= original.start_us)
                .max()
                .unwrap_or(0);
            let maximum_start = original_end_us.saturating_sub(minimum_duration_us);
            let start_us = if previous_end <= maximum_start {
                original
                    .start_us
                    .saturating_add(delta_us)
                    .clamp(previous_end, maximum_start)
            } else {
                original.start_us
            };
            clip.set_timeline_values(
                start_us,
                0,
                original_end_us.saturating_sub(start_us),
                mode,
                original.start_us,
                original.duration_us,
            );
        }
        TimelineDragMode::TrimEnd => {
            let next_start = other_clips
                .iter()
                .filter(|other| other.start_us >= original.start_us)
                .map(|other| other.start_us)
                .min()
                .unwrap_or(MAX_COMPOSITION_DURATION_US);
            let maximum_duration = next_start
                .min(MAX_COMPOSITION_DURATION_US)
                .saturating_sub(original.start_us);
            let duration_us = if maximum_duration >= minimum_duration_us {
                original
                    .duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original.duration_us
            };
            clip.set_timeline_values(
                original.start_us,
                0,
                duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
        }
    }
}

fn apply_video_timeline_change(
    clip: &mut VideoClip,
    original: &VideoClip,
    other_clips: &[VideoClip],
    mode: TimelineDragMode,
    delta_us: i64,
    source_duration_us: Option<i64>,
    minimum_duration_us: i64,
) -> bool {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let minimum_duration_us = minimum_duration_us.max(1).min(original.duration_us.max(1));
    let original_end_us = original.start_us.saturating_add(original.duration_us);
    match mode {
        TimelineDragMode::Move => {
            let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(original.duration_us);
            let requested = original
                .start_us
                .saturating_add(delta_us)
                .clamp(0, maximum_start);
            let Some(start_us) = nearest_video_start(other_clips, requested, original.duration_us)
            else {
                return false;
            };
            clip.set_timeline_values(
                start_us,
                original.source_in_us,
                original.duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
            true
        }
        TimelineDragMode::TrimStart => {
            let previous_end = other_clips
                .iter()
                .map(|other| other.start_us.saturating_add(other.duration_us))
                .filter(|end| *end <= original.start_us)
                .max()
                .unwrap_or(0);
            let earliest_source_time = original.start_us.saturating_sub(original.source_in_us);
            let minimum_start = previous_end.max(earliest_source_time);
            let maximum_start = original_end_us.saturating_sub(minimum_duration_us);
            let start_us = if minimum_start <= maximum_start {
                original
                    .start_us
                    .saturating_add(delta_us)
                    .clamp(minimum_start, maximum_start)
            } else {
                original.start_us
            };
            let source_in_us = original
                .source_in_us
                .saturating_add(start_us.saturating_sub(original.start_us));
            clip.set_timeline_values(
                start_us,
                source_in_us,
                original_end_us.saturating_sub(start_us),
                mode,
                original.start_us,
                original.duration_us,
            );
            true
        }
        TimelineDragMode::TrimEnd => {
            let next_start = other_clips
                .iter()
                .filter(|other| other.start_us >= original.start_us)
                .map(|other| other.start_us)
                .min()
                .unwrap_or(MAX_COMPOSITION_DURATION_US);
            let mut maximum_end = next_start.min(MAX_COMPOSITION_DURATION_US);
            if let Some(source_duration_us) = source_duration_us {
                maximum_end = maximum_end.min(
                    original
                        .start_us
                        .saturating_add(source_duration_us.saturating_sub(original.source_in_us)),
                );
            }
            let maximum_duration = maximum_end.saturating_sub(original.start_us);
            let duration_us = if maximum_duration >= minimum_duration_us {
                original
                    .duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original.duration_us
            };
            clip.set_timeline_values(
                original.start_us,
                original.source_in_us,
                duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
            true
        }
    }
}

fn nearest_video_start(clips: &[VideoClip], requested_us: i64, duration_us: i64) -> Option<i64> {
    let blockers = clips
        .iter()
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            )
        })
        .collect::<Vec<_>>();
    nearest_unblocked_start(&blockers, requested_us, duration_us)
}

fn nearest_unblocked_start(
    blockers: &[(i64, i64)],
    requested_us: i64,
    duration_us: i64,
) -> Option<i64> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us);
    let requested_us = requested_us.clamp(0, maximum_start);
    let mut candidates = vec![requested_us, 0, maximum_start];
    for (blocker_start_us, blocker_end_us) in blockers {
        candidates.push(
            blocker_start_us
                .saturating_sub(duration_us)
                .clamp(0, maximum_start),
        );
        candidates.push((*blocker_end_us).clamp(0, maximum_start));
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
        .into_iter()
        .filter(|start_us| {
            blockers.iter().all(|(blocker_start_us, blocker_end_us)| {
                *start_us >= *blocker_end_us
                    || start_us.saturating_add(duration_us) <= *blocker_start_us
            })
        })
        .min_by_key(|start_us| (start_us.abs_diff(requested_us), *start_us))
}

fn nearest_track_insert_start(
    composition: &Composition,
    track_id: &str,
    requested_us: i64,
    duration_us: i64,
    _avoid_video_overlaps: bool,
) -> Option<i64> {
    if composition.track_index(track_id).is_none() {
        return None;
    }
    nearest_unblocked_start(
        &track_all_clip_blockers(composition, track_id),
        requested_us,
        duration_us,
    )
}

pub fn track_content_role(composition: &Composition, track_id: &str) -> TrackContentRole {
    let has_visual = composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .image_sequencers
            .iter()
            .any(|instance| instance.track_id == track_id);
    let has_text = composition
        .text_clips
        .iter()
        .any(|clip| clip.track_id == track_id);
    let has_audio = composition
        .audio_clips
        .iter()
        .any(|clip| clip.track_id == track_id);
    match (has_visual, has_text, has_audio) {
        (false, false, false) => TrackContentRole::Empty,
        (true, false, false) => TrackContentRole::Visual,
        (false, true, false) => TrackContentRole::Text,
        (false, false, true) => TrackContentRole::Audio,
        _ => TrackContentRole::Mixed,
    }
}

fn track_all_clip_blockers(composition: &Composition, track_id: &str) -> Vec<(i64, i64)> {
    let mut blockers = Vec::new();
    for clip in &composition.video_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for clip in &composition.image_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for clip in &composition.text_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for clip in &composition.audio_clips {
        if clip.track_id == track_id {
            let start_us = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            blockers.push((start_us, start_us.saturating_add(clip.duration_us)));
        }
    }
    for clip in &composition.quiz_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for instance in &composition.image_sequencers {
        if instance.track_id == track_id {
            blockers.push((
                instance.start_us,
                instance.start_us.saturating_add(instance.duration_us),
            ));
        }
    }
    for sequence in &composition.sequences {
        for clip_id in &sequence.clip_ids {
            if let Some((start_us, duration_us, member_track_id)) =
                composition.clip_timing_on_track(clip_id)
                && member_track_id == track_id
                && !blockers.iter().any(|(start, end)| {
                    *start == start_us && *end == start_us.saturating_add(duration_us)
                })
            {
                blockers.push((start_us, start_us.saturating_add(duration_us)));
            }
        }
    }
    blockers
}

fn track_range_is_free(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    !track_all_clip_blockers(composition, track_id)
        .into_iter()
        .any(|(blocker_start, blocker_end)| start_us < blocker_end && end_us > blocker_start)
}

fn track_accepts_role(actual: TrackContentRole, wanted: TrackContentRole) -> bool {
    matches!(actual, TrackContentRole::Empty) || actual == wanted
}

fn track_is_compatible(
    composition: &Composition,
    track_id: &str,
    wanted_role: TrackContentRole,
) -> bool {
    !composition.track_is_locked(track_id)
        && track_accepts_role(track_content_role(composition, track_id), wanted_role)
}

fn resolve_or_create_capcut_track(
    composition: &mut Composition,
    preferred_track_id: Option<&str>,
    wanted_role: TrackContentRole,
    requested_us: i64,
    duration_us: i64,
) -> Option<(String, i64)> {
    use crate::editing_studio::composition::{MAX_COMPOSITION_DURATION_US, MAX_COMPOSITION_TRACKS};
    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let requested_us = requested_us.clamp(0, MAX_COMPOSITION_DURATION_US - duration_us);
    let tracks = composition
        .tracks
        .iter()
        .map(|track| track.track_id.clone())
        .collect::<Vec<_>>();
    let mut ordered = Vec::with_capacity(tracks.len());
    if let Some(preferred) = preferred_track_id
        && tracks.iter().any(|track_id| track_id == preferred)
    {
        ordered.push(preferred.to_owned());
    }
    ordered.extend(
        tracks
            .into_iter()
            .filter(|track_id| Some(track_id.as_str()) != preferred_track_id),
    );

    if let Some(track_id) = ordered.iter().find(|track_id| {
        track_is_compatible(composition, track_id, wanted_role)
            && track_range_is_free(composition, track_id, requested_us, duration_us)
    }) {
        return Some((track_id.clone(), requested_us));
    }

    if wanted_role == TrackContentRole::Visual
        && let Some(preferred) = preferred_track_id
            .filter(|track_id| track_is_compatible(composition, track_id, wanted_role))
        && let Some(start_us) =
            nearest_track_insert_start(composition, preferred, requested_us, duration_us, true)
    {
        return Some((preferred.to_owned(), start_us));
    }

    if composition.tracks.len() < MAX_COMPOSITION_TRACKS {
        let track_id = composition.add_track()?;
        if wanted_role != TrackContentRole::Audio {
            let index = composition.track_index(&track_id)?;
            let new_track = composition.tracks.remove(index);
            composition.tracks.insert(0, new_track);
        }
        return Some((track_id, requested_us));
    }

    ordered
        .into_iter()
        .filter(|track_id| track_is_compatible(composition, track_id, wanted_role))
        .filter_map(|track_id| {
            nearest_track_insert_start(composition, &track_id, requested_us, duration_us, true)
                .map(|start_us| (track_id.to_owned(), start_us))
        })
        .min_by_key(|(_, start_us)| (start_us.abs_diff(requested_us), *start_us))
}

struct MediaMetadataWorkerPermit;

impl Drop for MediaMetadataWorkerPermit {
    fn drop(&mut self) {
        ACTIVE_MEDIA_METADATA_WORKERS.fetch_sub(1, Ordering::AcqRel);
    }
}

enum MediaMetadataResult {
    Found(std::fs::Metadata),
    Missing,
    Unavailable(String),
    Failed(String),
    TimedOut,
    Saturated,
}

fn acquire_media_metadata_worker() -> Option<MediaMetadataWorkerPermit> {
    let mut active = ACTIVE_MEDIA_METADATA_WORKERS.load(Ordering::Acquire);
    loop {
        if active >= MAX_ACTIVE_MEDIA_METADATA_WORKERS {
            return None;
        }
        match ACTIVE_MEDIA_METADATA_WORKERS.compare_exchange_weak(
            active,
            active + 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => return Some(MediaMetadataWorkerPermit),
            Err(current) => active = current,
        }
    }
}

fn read_media_metadata(path: &str, timeout: Duration) -> MediaMetadataResult {
    let Some(permit) = acquire_media_metadata_worker() else {
        return MediaMetadataResult::Saturated;
    };
    let path = crate::project_media_paths::resolve_existing_media_path(path);
    let (tx, rx) = mpsc::channel();
    if let Err(error) = thread::Builder::new()
        .name("studio-media-metadata-check".into())
        .spawn(move || {
            let _permit = permit;
            let result = std::fs::metadata(path).map_err(|error| (error.kind(), error.to_string()));
            let _ = tx.send(result);
        })
    {
        return MediaMetadataResult::Failed(format!(
            "Impossible de lancer la vérification du fichier : {error}"
        ));
    }
    match rx.recv_timeout(timeout) {
        Ok(Ok(metadata)) => MediaMetadataResult::Found(metadata),
        Ok(Err((std::io::ErrorKind::NotFound, _))) => MediaMetadataResult::Missing,
        Ok(Err((_, error))) => MediaMetadataResult::Unavailable(error),
        Err(mpsc::RecvTimeoutError::Timeout) => MediaMetadataResult::TimedOut,
        Err(mpsc::RecvTimeoutError::Disconnected) => MediaMetadataResult::Failed(
            "Le contrôle des métadonnées du média s’est interrompu.".into(),
        ),
    }
}

fn inspect_media_asset(
    path: &str,
    expected_sha256: &str,
    previous: Option<&AssetPathFingerprint>,
) -> AssetPathCheck {
    let metadata = match read_media_metadata(path, MEDIA_PATH_CHECK_TIMEOUT) {
        MediaMetadataResult::Found(metadata) => metadata,
        MediaMetadataResult::Missing => {
            return AssetPathCheck {
                unavailable: Some((true, "Le fichier a été déplacé ou supprimé.".to_owned())),
                fingerprint: None,
                verified: true,
                retry_after_timeout: false,
            };
        }
        MediaMetadataResult::Unavailable(error) => {
            return AssetPathCheck {
                unavailable: Some((false, format!("Le fichier est inaccessible : {error}"))),
                fingerprint: None,
                verified: true,
                retry_after_timeout: false,
            };
        }
        MediaMetadataResult::Failed(error) => {
            return AssetPathCheck {
                unavailable: Some((false, error)),
                fingerprint: None,
                verified: false,
                retry_after_timeout: false,
            };
        }
        MediaMetadataResult::TimedOut => {
            return AssetPathCheck {
                unavailable: Some((
                    false,
                    "La vérification du chemin a dépassé huit secondes.".into(),
                )),
                fingerprint: None,
                verified: false,
                retry_after_timeout: true,
            };
        }
        MediaMetadataResult::Saturated => {
            return AssetPathCheck {
                unavailable: Some((
                    false,
                    "La vérification du chemin est différée; trop de contrôles réseau sont bloqués.".into(),
                )),
                fingerprint: None,
                verified: false,
                retry_after_timeout: false,
            };
        }
    };
    if !metadata.is_file() {
        return AssetPathCheck {
            unavailable: Some((
                false,
                "Le chemin enregistré ne désigne pas un fichier.".to_owned(),
            )),
            fingerprint: None,
            verified: true,
            retry_after_timeout: false,
        };
    }

    let size = metadata.len();
    let modified = metadata.modified().ok();
    if let Some(previous) = previous
        && previous.path == path
        && previous
            .expected_sha256
            .eq_ignore_ascii_case(expected_sha256)
        && previous.size == size
        && previous.modified == modified
    {
        return AssetPathCheck {
            unavailable: previous.unavailable.clone(),
            fingerprint: Some(previous.clone()),
            verified: true,
            retry_after_timeout: false,
        };
    }

    // Keep the UI status scan responsive for multi-gigabyte media and network
    // paths. Content integrity remains the responsibility of the existing
    // media reader when it opens the source.
    let unavailable = None;
    AssetPathCheck {
        fingerprint: Some(AssetPathFingerprint {
            path: path.to_owned(),
            expected_sha256: expected_sha256.to_owned(),
            size,
            modified,
            unavailable: unavailable.clone(),
        }),
        unavailable,
        verified: true,
        retry_after_timeout: false,
    }
}

fn fingerprint_imported_asset(asset: &CompositionAsset) -> Option<AssetPathFingerprint> {
    let metadata = std::fs::metadata(&asset.path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    Some(AssetPathFingerprint {
        path: asset.path.clone(),
        expected_sha256: asset.sha256.clone(),
        size: metadata.len(),
        modified: metadata.modified().ok(),
        unavailable: None,
    })
}

fn replacement_source_identity(asset: &CompositionAsset) -> ReplacementSourceIdentity {
    ReplacementSourceIdentity {
        asset_id: asset.asset_id.clone(),
        path: asset.path.clone(),
        sha256: asset.sha256.clone(),
        kind: asset.kind,
    }
}

fn asset_matches_identity(asset: &CompositionAsset, source: &ReplacementSourceIdentity) -> bool {
    asset.asset_id == source.asset_id
        && asset.path == source.path
        && asset.sha256.eq_ignore_ascii_case(&source.sha256)
        && asset.kind == source.kind
}

#[cfg(test)]
fn video_insert_start(clips: &[VideoClip], requested_us: i64, duration_us: i64) -> Option<i64> {
    nearest_video_start(clips, requested_us, duration_us)
}

fn video_insert_start_for_track(
    composition: &Composition,
    track_id: &str,
    requested_us: i64,
    duration_us: i64,
) -> Option<i64> {
    nearest_track_insert_start(composition, track_id, requested_us, duration_us, true)
}

fn build_imported_asset_composition(
    composition: &Composition,
    asset: &CompositionAsset,
    intent: ImportIntent,
    track_id: &str,
    requested_start_us: i64,
) -> Result<(Composition, String, i64, bool), String> {
    let is_opentoonz = matches!(intent, ImportIntent::OpenToonzAnimation);
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;
    let duration_us = match intent {
        ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
        ImportIntent::Image => {
            let fps_num = i64::from(composition.fps_num.max(1));
            let fps_den = i64::from(composition.fps_den.max(1));
            let frame_duration_us = (1_000_000_i64
                .saturating_mul(fps_den)
                .saturating_add(fps_num - 1)
                / fps_num)
                .clamp(1, MAX_COMPOSITION_DURATION_US);
            DEFAULT_IMAGE_DURATION_US
                .max(frame_duration_us)
                .min(MAX_COMPOSITION_DURATION_US)
        }
        ImportIntent::Video | ImportIntent::OpenToonzAnimation | ImportIntent::Audio(_) => {
            asset.duration_us
        }
    };
    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return Err("La durée du média dépasse les six heures autorisées.".into());
    }

    let bounded_request =
        requested_start_us.clamp(0, MAX_COMPOSITION_DURATION_US.saturating_sub(1));
    let mut candidate = composition.clone();
    let normalized_request = if intent.is_video() {
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, asset);
        snap_to_frame(bounded_request, fps_num, fps_den)
    } else {
        bounded_request
    };
    let (insertion_track_id, resolved_start_us) = if is_opentoonz {
        let Some(track_id) = candidate.add_track() else {
            return Err(
                "Le montage a atteint sa limite de pistes; l’animation n’a pas été ajoutée.".into(),
            );
        };
        if let Some(track) = candidate
            .tracks
            .iter_mut()
            .find(|track| track.track_id == track_id)
        {
            track.name = "Personnage".into();
        }
        let index = candidate
            .track_index(&track_id)
            .ok_or_else(|| "La piste d’animation n’a pas pu être créée.".to_owned())?;
        let character_track = candidate.tracks.remove(index);
        candidate.tracks.insert(0, character_track);
        (track_id, normalized_request)
    } else {
        let role = match intent {
            ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
            ImportIntent::Image | ImportIntent::Video => TrackContentRole::Visual,
            ImportIntent::Audio(_) => TrackContentRole::Audio,
            ImportIntent::OpenToonzAnimation => unreachable!(),
        };
        resolve_or_create_capcut_track(
            &mut candidate,
            Some(track_id),
            role,
            normalized_request,
            duration_us,
        )
        .ok_or_else(|| {
            "Aucune piste compatible disponible; le nombre maximal de pistes est atteint."
                .to_owned()
        })?
    };
    let start_us = if matches!(intent, ImportIntent::Audio(AudioClipKind::Voiceover)) {
        nearest_voiceover_candidate_start(
            &candidate,
            &insertion_track_id,
            resolved_start_us,
            duration_us,
            None,
        )
    } else {
        nearest_track_insert_start(
            &candidate,
            &insertion_track_id,
            resolved_start_us,
            duration_us,
            true,
        )
    };
    let Some(start_us) = start_us else {
        return Err(
            "Aucun intervalle libre sur cette piste ne peut accueillir le média dans les six heures autorisées.".into(),
        );
    };

    let clip_id = uuid::Uuid::new_v4().to_string();
    if !candidate
        .assets
        .iter()
        .any(|existing| existing.asset_id == asset.asset_id)
    {
        candidate.assets.push(asset.clone());
    }
    match intent {
        ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
        ImportIntent::Image => {
            if candidate.should_adopt_first_visual_media_canvas() {
                (candidate.width, candidate.height) =
                    crate::editing_studio::composition_canvas_size(asset.width, asset.height);
            }
            candidate.image_clips.push(ImageClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id.clone(),
                track_id: insertion_track_id.clone(),
                start_us,
                duration_us,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        ImportIntent::Video | ImportIntent::OpenToonzAnimation => {
            if candidate.should_adopt_first_visual_media_canvas() {
                (candidate.width, candidate.height) =
                    crate::editing_studio::composition_canvas_size(asset.width, asset.height);
            }
            if candidate.video_clips.is_empty() {
                (candidate.fps_num, candidate.fps_den) =
                    crate::editing_studio::composition_frame_rate(asset.fps_num, asset.fps_den);
            }
            candidate
                .video_clips
                .push(crate::editing_studio::VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id.clone(),
                    track_id: insertion_track_id.clone(),
                    start_us,
                    source_in_us: 0,
                    duration_us,
                });
        }
        ImportIntent::Audio(kind) => candidate.audio_clips.push(AudioClip {
            clip_id: clip_id.clone(),
            asset_id: asset.asset_id.clone(),
            track_id: insertion_track_id,
            kind,
            start_us,
            source_in_us: 0,
            duration_us,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        }),
    }
    candidate.validate()?;

    Ok((candidate, clip_id, start_us, start_us != normalized_request))
}

fn build_replaced_voiceover_candidate(
    composition: &Composition,
    asset: &CompositionAsset,
    clip_id: &str,
    generation: &VoiceoverGenerationMetadata,
) -> Result<(Composition, String, i64, bool), String> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    if asset.duration_us <= 0 || asset.duration_us > MAX_COMPOSITION_DURATION_US {
        return Err("La durée de la nouvelle voix dépasse les six heures autorisées.".into());
    }
    let Some(original) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return Err("La prise candidate à régénérer n’existe plus.".into());
    };
    if original.kind != AudioClipKind::Voiceover
        || original
            .voiceover_generation
            .as_ref()
            .is_none_or(|metadata| metadata.status != VoiceoverCandidateStatus::Candidate)
    {
        return Err("La prise a été validée ou n’est plus une voix off candidate.".into());
    }
    if composition.track_index(&original.track_id).is_none() {
        return Err("La piste Voix n’existe plus; la régénération est annulée.".into());
    }
    if composition.track_is_locked(&original.track_id) {
        return Err("La piste Voix est verrouillée; la régénération est annulée.".into());
    }

    let requested_start_us =
        composition.effective_audio_clip_start_us(&original.clip_id, original.start_us);
    let duration_us = asset.duration_us;
    let Some(start_us) = nearest_voiceover_candidate_start(
        composition,
        &original.track_id,
        requested_start_us,
        duration_us,
        Some(clip_id),
    ) else {
        return Err(
            "Aucun intervalle libre sur la piste Voix ne peut accueillir la nouvelle prise.".into(),
        );
    };
    let mut candidate = composition.clone();
    candidate.assets.push(asset.clone());
    if start_us != requested_start_us {
        let shift_us = start_us.saturating_sub(requested_start_us);
        if let Some(anchor) = candidate
            .text_audio
            .audio
            .iter_mut()
            .find(|treatment| treatment.clip_id == clip_id)
            .and_then(|treatment| treatment.anchor.as_mut())
        {
            anchor.offset_us = anchor.offset_us.saturating_add(shift_us);
        }
    }
    let Some(replaced) = candidate
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return Err("La prise candidate a disparu pendant la régénération.".into());
    };
    replaced.asset_id = asset.asset_id.clone();
    replaced.start_us = start_us;
    replaced.source_in_us = 0;
    replaced.duration_us = duration_us;
    replaced.fade_in_us = replaced.fade_in_us.min(duration_us);
    replaced.fade_out_us = replaced.fade_out_us.min(duration_us);
    replaced.narration_text = generation.source_text.clone();
    replaced.voiceover_generation = Some(generation.clone());
    candidate.validate()?;
    Ok((
        candidate,
        clip_id.to_owned(),
        start_us,
        start_us != requested_start_us,
    ))
}

fn nearest_voiceover_candidate_start(
    composition: &Composition,
    track_id: &str,
    requested_us: i64,
    duration_us: i64,
    excluded_clip_id: Option<&str>,
) -> Option<i64> {
    let mut blockers = Vec::new();
    blockers.extend(
        composition
            .audio_clips
            .iter()
            .filter(|clip| {
                Some(clip.clip_id.as_str()) != excluded_clip_id
                    && (clip.track_id == track_id || clip.kind == AudioClipKind::Voiceover)
            })
            .map(|clip| {
                let start_us =
                    composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                (start_us, start_us.saturating_add(clip.duration_us))
            }),
    );
    blockers.extend(
        composition
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            }),
    );
    blockers.extend(
        composition
            .image_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            }),
    );
    blockers.extend(
        composition
            .text_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            }),
    );
    nearest_unblocked_start(&blockers, requested_us, duration_us)
}

fn remove_imported_asset(asset: CompositionAsset) {
    let path = PathBuf::from(asset.path);
    let peaks = peak_profile::cache_path(&path);
    let waveform = asset.waveform_path.map(PathBuf::from);
    thread::spawn(move || {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(peaks);
        if let Some(waveform) = waveform {
            let _ = std::fs::remove_file(waveform);
        }
    });
}

fn read_waveform_preview(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    const MAX_WAVEFORM_BYTES: u64 = 8 * 1024 * 1024;
    let resolved =
        crate::project_media_paths::resolve_existing_media_path(path.to_string_lossy().as_ref());
    if !resolved.is_file() {
        return Err("La forme d’onde est introuvable.".into());
    }
    if !crate::project_media_paths::is_allowed_media_path(&resolved) {
        return Err("La forme d’onde se trouve hors d'un emplacement autorisé.".into());
    }
    let metadata = std::fs::metadata(&resolved)
        .map_err(|error| format!("Impossible de vérifier la forme d’onde : {error}"))?;
    if metadata.len() > MAX_WAVEFORM_BYTES {
        return Err("La forme d’onde dépasse la limite de 8 Mio.".into());
    }
    let bytes = std::fs::read(&resolved)
        .map_err(|error| format!("Impossible de lire la forme d’onde : {error}"))?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("La forme d’onde est illisible : {error}"))?
        .thumbnail(1400, 96)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

fn read_video_preview(
    path: &std::path::Path,
    frame_index: u64,
) -> Result<egui::ColorImage, String> {
    let resolved =
        crate::project_media_paths::resolve_existing_media_path(path.to_string_lossy().as_ref());
    if !resolved.is_file() {
        return Err("Le média vidéo est introuvable.".into());
    }
    if !crate::project_media_paths::is_allowed_media_path(&resolved) {
        return Err("Le média vidéo se trouve hors d'un emplacement autorisé.".into());
    }
    let bytes = crate::editing_studio::extract_frame_png(&resolved, frame_index)?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("La vignette vidéo est illisible : {error}"))?
        .thumbnail(320, 180)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

pub(crate) fn read_image_preview_scaled(
    path: &std::path::Path,
    max_dimension: u32,
) -> Result<egui::ColorImage, String> {
    let resolved =
        crate::project_media_paths::resolve_existing_media_path(path.to_string_lossy().as_ref());
    if !resolved.is_file() {
        return Err("Le média image est introuvable.".into());
    }
    if !crate::project_media_paths::is_allowed_media_path(&resolved) {
        return Err("Le média image se trouve hors d'un emplacement autorisé.".into());
    }
    let is_svg = resolved
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if is_svg {
        const MAX_SVG_PREVIEW_BYTES: u64 = 20 * 1024 * 1024;
        let metadata = std::fs::metadata(&resolved)
            .map_err(|error| format!("Impossible de lire la taille du SVG : {error}"))?;
        if metadata.len() > MAX_SVG_PREVIEW_BYTES {
            return Err("Le SVG dépasse la limite d’aperçu de 20 Mio.".into());
        }
        let bytes = std::fs::read(&resolved)
            .map_err(|error| format!("La vignette SVG est illisible : {error}"))?;
        return crate::artifact_access::decode_svg_bytes(&bytes);
    }
    let image = image::open(&resolved)
        .map_err(|error| format!("La vignette image est illisible : {error}"))?
        .thumbnail(max_dimension, max_dimension)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

fn read_image_preview(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    read_image_preview_scaled(path, 320)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn composition_payload_matches(left: &Composition, right: &Composition) -> bool {
    let mut left = left.clone();
    let mut right = right.clone();
    left.revision = 0;
    right.revision = 0;
    left.updated_at_ms = 0;
    right.updated_at_ms = 0;
    left == right
}

fn asset_drop_frame_rate(composition: &Composition, asset: &CompositionAsset) -> (u32, u32) {
    if asset.kind == CompositionAssetKind::Video
        && composition.video_clips.is_empty()
        && composition.image_clips.is_empty()
    {
        crate::editing_studio::composition_frame_rate(asset.fps_num, asset.fps_den)
    } else {
        (composition.fps_num, composition.fps_den)
    }
}

#[cfg(test)]
#[path = "capcut_chronologies.rs"]
mod capcut_chronology_tests;

#[cfg(test)]
mod tests;
