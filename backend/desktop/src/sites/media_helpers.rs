fn capitalize_first(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn format_tags_title(raw: &str) -> Option<String> {
    let parts = raw
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    (!parts.is_empty()).then(|| capitalize_first(&parts.join(", ")))
}

fn humanize_url_slug(raw_url: &str, id: &str) -> Option<String> {
    let parsed = url::Url::parse(raw_url).ok()?;
    let slug = parsed
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .next_back()?;
    let without_id = slug
        .strip_suffix(&format!("-{id}"))
        .unwrap_or(slug)
        .trim_matches('-');
    if without_id.is_empty()
        || without_id.eq_ignore_ascii_case(&format!("id-{id}"))
        || without_id.chars().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let words = without_id
        .split(['-', '_'])
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    (!words.is_empty()).then(|| capitalize_first(&words.join(" ")))
}

fn pick_media_title(
    primary_text: Option<&str>,
    source_url: &str,
    id: &str,
    fallback: String,
) -> String {
    primary_text
        .and_then(format_tags_title)
        .or_else(|| humanize_url_slug(source_url, id))
        .unwrap_or(fallback)
}

fn pixabay_video_thumbnail(entry: &Value, variants: &Value) -> Option<String> {
    if let Some(thumbnail) = ["small", "tiny", "medium", "large"]
        .iter()
        .find_map(|quality| {
            variants
                .get(*quality)
                .and_then(|variant| variant.get("thumbnail"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|url| url.starts_with("https://"))
        })
    {
        return Some(thumbnail.to_owned());
    }
    entry
        .get("picture_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|picture_id| {
            !picture_id.is_empty()
                && picture_id
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        })
        .map(|picture_id| format!("https://i.vimeocdn.com/video/{picture_id}_640x360.jpg"))
}

fn normalize_pexels(payload: &Value, media_type: &str) -> Vec<Value> {
    payload.get(if media_type == "photos" {"photos"} else {"videos"}).and_then(Value::as_array).into_iter().flatten().filter_map(|entry| {
        let id = entry.get("id")?.as_i64()?.to_string();
        let source_url = entry.get("url")?.as_str()?;
        if media_type == "photos" {
            let src = entry.get("src")?;
            let original = src.get("original")?.as_str()?;
            let preview = src.get("medium").and_then(Value::as_str).unwrap_or(original);
            let thumbnail = src.get("small").or_else(|| src.get("medium")).or_else(|| src.get("tiny")).and_then(Value::as_str).unwrap_or(preview);
            let alt = entry.get("alt").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty());
            let title = alt.map(capitalize_first).or_else(|| humanize_url_slug(source_url, &id)).unwrap_or_else(|| format!("Photo Pexels {id}"));
            Some(json!({
                "id": id,
                "media_type": "photos",
                "title": title,
                "tags": alt,
                "source_url": source_url,
                "download_url": original,
                "download_quality": "original",
                "thumbnail_url": thumbnail,
                "preview_url": preview,
                "mime_type": "image/jpeg",
                "width": entry.get("width").and_then(Value::as_u64),
                "height": entry.get("height").and_then(Value::as_u64),
                "creator": entry.get("photographer").and_then(Value::as_str),
            }))
        } else {
            let files = entry.get("video_files")?.as_array()?;
            let selected = files.iter().filter(|file| file.get("file_type").and_then(Value::as_str).is_some_and(|kind| kind.starts_with("video/")))
                .max_by_key(|file| (quality_rank(file.get("quality").and_then(Value::as_str).unwrap_or("")), file.get("width").and_then(Value::as_u64).unwrap_or_default()))?;
            let url = selected.get("link")?.as_str()?;
            let mime = selected.get("file_type").and_then(Value::as_str).unwrap_or("video/mp4");
            let thumbnail = entry.get("image").and_then(Value::as_str);
            let title = pick_media_title(None, source_url, &id, format!("Vidéo Pexels {id}"));
            Some(json!({
                "id": id,
                "media_type": "videos",
                "title": title,
                "source_url": source_url,
                "download_url": url,
                "download_quality": "best_available",
                "thumbnail_url": thumbnail,
                "preview_url": thumbnail,
                "mime_type": mime,
                "duration_seconds": entry.get("duration").and_then(Value::as_u64),
                "width": selected.get("width").or_else(|| entry.get("width")).and_then(Value::as_u64),
                "height": selected.get("height").or_else(|| entry.get("height")).and_then(Value::as_u64),
                "creator": entry.get("user").and_then(|user| user.get("name")).and_then(Value::as_str),
            }))
        }
    }).collect()
}

fn normalize_pixabay(payload: &Value, media_type: &str) -> Vec<Value> {
    payload.get("hits").and_then(Value::as_array).into_iter().flatten().filter_map(|entry| {
        let id = entry.get("id")?.as_u64()?.to_string();
        let source_url = entry.get("pageURL")?.as_str()?;
        let tags = entry.get("tags").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty());
        if media_type == "photos" {
            let original = entry.get("largeImageURL")?.as_str()?;
            let preview = entry.get("webformatURL").and_then(Value::as_str).unwrap_or(original);
            let thumbnail = entry.get("previewURL").or_else(|| entry.get("webformatURL")).and_then(Value::as_str).unwrap_or(preview);
            let title = pick_media_title(tags, source_url, &id, format!("Image Pixabay {id}"));
            Some(json!({
                "id": id,
                "media_type": "photos",
                "title": title,
                "tags": tags,
                "source_url": source_url,
                "download_url": original,
                "download_quality": "best_available",
                "thumbnail_url": thumbnail,
                "preview_url": preview,
                "mime_type": "image/jpeg",
                "width": entry.get("imageWidth").and_then(Value::as_u64),
                "height": entry.get("imageHeight").and_then(Value::as_u64),
                "creator": entry.get("user").and_then(Value::as_str),
            }))
        } else {
            let variants = entry.get("videos")?;
            let selected_variant = ["large", "medium", "small", "tiny"].iter().find_map(|quality| {
                let variant = variants.get(*quality)?;
                variant.get("url").and_then(Value::as_str)?;
                Some(variant)
            })?;
            let best = selected_variant.get("url")?.as_str()?;
            let preview = variants.get("small").and_then(|value| value.get("url")).and_then(Value::as_str).unwrap_or(best);
            let thumbnail = pixabay_video_thumbnail(entry, variants);
            let title = pick_media_title(tags, source_url, &id, format!("Vidéo Pixabay {id}"));
            Some(json!({
                "id": id,
                "media_type": "videos",
                "title": title,
                "tags": tags,
                "source_url": source_url,
                "download_url": best,
                "download_quality": "best_available",
                "thumbnail_url": thumbnail,
                "preview_url": preview,
                "mime_type": "video/mp4",
                "duration_seconds": entry.get("duration").and_then(Value::as_u64),
                "width": selected_variant.get("width").and_then(Value::as_u64),
                "height": selected_variant.get("height").and_then(Value::as_u64),
                "creator": entry.get("user").and_then(Value::as_str),
            }))
        }
    }).collect()
}

fn quality_rank(quality: &str) -> u8 {
    match quality.to_ascii_lowercase().as_str() {
        "uhd" => 5,
        "4k" => 4,
        "hd" => 3,
        "sd" => 2,
        "medium" => 1,
        _ => 0,
    }
}

fn host_allowed(provider_id: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    match provider_id {
        "pexels" => ["images.pexels.com", "videos.pexels.com"].contains(&host.as_str()),
        "pixabay" => host == "pixabay.com" || host.ends_with(".pixabay.com"),
        _ => false,
    }
}

fn safe_media_url(provider_id: &str, raw: &str) -> Result<url::Url, String> {
    let parsed =
        url::Url::parse(raw).map_err(|_| "URL média retournée par l’API invalide.".to_owned())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "https"
        || parsed.port().is_some_and(|port| port != 443)
        || parsed.username() != ""
        || parsed.password().is_some()
        || !host_allowed(provider_id, host)
    {
        return Err("URL de média refusée : l’hôte ne fait pas partie des domaines officiels de téléchargement.".to_owned());
    }
    Ok(parsed)
}

fn safe_url_label(raw: &str) -> String {
    url::Url::parse(raw)
        .ok()
        .filter(|url| url.scheme() == "https")
        .and_then(|url| url.host_str().map(|host| format!("https://{host}/…")))
        .unwrap_or_else(|| "source HTTPS".to_owned())
}

fn read_search_result(
    database: &Database,
    project_id: &str,
    provider_id: &str,
    source_request_id: &str,
    media_id: &str,
) -> Result<Value, String> {
    let (source_project, source_provider, source_action, outputs): (
        String,
        String,
        String,
        Option<String>,
    ) = database
        .connection
        .query_row(
            "SELECT project_id,provider,action,outputs_json FROM site_jobs WHERE request_id=?1",
            [source_request_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|error| {
            format!("Résultat de recherche {source_request_id} introuvable : {error}")
        })?;
    if source_project != project_id
        || source_provider != provider_id
        || source_action != "media.search"
    {
        return Err("Le résultat source doit provenir d’une recherche du même fournisseur et du même project_id.".to_owned());
    }
    let outputs: Value = serde_json::from_str(
        &outputs.ok_or_else(|| "La recherche source n’a pas encore de résultats.".to_owned())?,
    )
    .map_err(|error| format!("Résultat de recherche enregistré invalide : {error}"))?;
    outputs
        .get("items")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(media_id))
        })
        .cloned()
        .ok_or_else(|| {
            format!("media_id {media_id} n’appartient pas aux résultats de cette recherche.")
        })
}

fn safe_filename(raw: &str, extension: &str) -> String {
    let safe = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '-'
            }
        })
        .take(100)
        .collect::<String>()
        .trim_matches(['.', '-'])
        .to_owned();
    let stem = if safe.is_empty() { "media" } else { &safe };
    format!("{stem}.{extension}")
}

fn media_category_for_mime(mime: &str) -> Result<ProjectMediaCategory, String> {
    let normalized = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if normalized.starts_with("video/") {
        Ok(ProjectMediaCategory::Broll)
    } else if normalized.starts_with("image/") {
        Ok(ProjectMediaCategory::Images)
    } else {
        Err(format!("Type média Sites non pris en charge pour le hub : {mime}"))
    }
}

fn safe_media_id(value: &str) -> String {
    let mut changed = false;
    let mut safe = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                changed = true;
                '-'
            }
        })
        .collect::<String>();
    if safe.len() > 64 {
        safe.truncate(64);
        changed = true;
    }
    let trimmed = safe.trim_matches(['.', '-']).to_owned();
    changed |= trimmed != safe;
    safe = trimmed;
    if safe.is_empty() {
        safe = "media".to_owned();
        changed |= !value.is_empty();
    }
    if changed {
        let digest = format!("{:x}", Sha256::digest(value.as_bytes()));
        safe.push('-');
        safe.push_str(&digest[..12]);
    }
    safe
}

fn site_media_filename(
    provider: &str,
    media_id: &str,
    category: ProjectMediaCategory,
    extension: &str,
) -> String {
    let prefix = if category == ProjectMediaCategory::Broll {
        "GLOBAL_BROLL"
    } else {
        "GLOBAL_IMG"
    };
    format!(
        "{prefix}_{provider}-{}_raw.{extension}",
        safe_media_id(media_id)
    )
}

fn extension_for(mime: &str) -> Result<&'static str, String> {
    match mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/jpeg" => Ok("jpg"),
        "image/png" => Ok("png"),
        "image/webp" => Ok("webp"),
        "image/avif" => Ok("avif"),
        "video/mp4" => Ok("mp4"),
        "video/webm" => Ok("webm"),
        "video/quicktime" => Ok("mov"),
        _ => Err(format!(
            "download_failed: type MIME média refusé : {}.",
            mime.split(';').next().unwrap_or("inconnu")
        )),
    }
}

fn response_for_media(
    client: &reqwest::blocking::Client,
    provider_id: &str,
    url: url::Url,
) -> Result<reqwest::blocking::Response, String> {
    let mut current = url;
    for redirect_count in 0..=5 {
        let response = client.get(current.clone()).send().map_err(|error| {
            format!(
                "download_interrupted: le téléchargement réseau du média a échoué : {}",
                error.without_url()
            )
        })?;
        if response.status().is_redirection() {
            if redirect_count == 5 {
                return Err("Trop de redirections pendant le téléchargement média.".to_owned());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Redirection média sans destination HTTP valide.".to_owned())?;
            current = safe_media_url(
                provider_id,
                current
                    .join(location)
                    .map_err(|_| "Destination de redirection média invalide.".to_owned())?
                    .as_str(),
            )?;
            continue;
        }
        return check_media_response(response);
    }
    Err("Téléchargement média interrompu après les redirections.".to_owned())
}

fn download_to_staging(
    provider_id: &str,
    url: &str,
    staging: &Path,
    check_control: impl FnMut(u64, u64) -> Result<(), String>,
) -> Result<(u64, String, String), String> {
    let validated_url = safe_media_url(provider_id, url)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TrackContentDesktop/0.1 SitesMedia/1")
        .build()
        .map_err(|error| {
            format!("Client de téléchargement média impossible à initialiser : {error}")
        })?;
    let response = response_for_media(&client, provider_id, validated_url)?;
    let declared_size = response.content_length().unwrap_or_default();
    if declared_size > MAX_DOWNLOAD_BYTES {
        return Err("Le média dépasse la limite de téléchargement de 1 Gio.".to_owned());
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned();
    extension_for(&mime)?;
    let (count, sha256) = write_stream_to_staging(response, declared_size, staging, check_control)?;
    Ok((count, sha256, mime))
}

fn write_stream_to_staging<R: Read>(
    mut reader: R,
    declared_size: u64,
    staging: &Path,
    mut check_control: impl FnMut(u64, u64) -> Result<(), String>,
) -> Result<(u64, String), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging)
        .map_err(|error| format!("Impossible de créer le fichier temporaire du média : {error}"))?;
    let mut sha = Sha256::new();
    let mut count = 0_u64;
    let mut buffer = vec![0_u8; 1024 * 1024];
    let result = (|| -> Result<(), String> {
        loop {
            check_control(count, declared_size)?;
            let read = reader.read(&mut buffer).map_err(|error| {
                format!(
                    "download_interrupted: le téléchargement du média a été interrompu pendant la lecture : {error}"
                )
            })?;
            if read == 0 {
                break;
            }
            count = count.saturating_add(read as u64);
            if count > MAX_DOWNLOAD_BYTES {
                return Err(
                    "download_failed: le média dépasse la limite de téléchargement de 1 Gio."
                        .to_owned(),
                );
            }
            file.write_all(&buffer[..read]).map_err(|error| {
                format!(
                    "download_interrupted: écriture du téléchargement média interrompue : {error}"
                )
            })?;
            sha.update(&buffer[..read]);
            check_control(count, declared_size)?;
        }
        file.sync_all().map_err(|error| {
            format!(
                "download_interrupted: synchronisation du fichier temporaire média impossible : {error}"
            )
        })?;
        if count == 0 || (declared_size > 0 && count != declared_size) {
            return Err(
                "download_interrupted: la taille reçue ne correspond pas à l’en-tête HTTP."
                    .to_owned(),
            );
        }
        Ok(())
    })();
    if let Err(error) = result {
        drop(file);
        return Err(cleanup_after_failure(
            error,
            "Nettoyage du fichier temporaire impossible.",
            fs::remove_file(staging),
        ));
    }
    Ok((count, format!("{:x}", sha.finalize())))
}

fn cleanup_partial_downloads(root: &Path) -> Result<usize, String> {
    let mut removed = 0;
    let entries = fs::read_dir(root).map_err(|error| {
        format!("Impossible de parcourir les téléchargements temporaires Sites : {error}")
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!("Entrée de téléchargement temporaire Sites illisible : {error}")
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(".download-") || !name.ends_with(".part") {
            continue;
        }
        if entry
            .file_type()
            .map_err(|error| format!("Type de fichier temporaire Sites illisible : {error}"))?
            .is_file()
        {
            fs::remove_file(entry.path()).map_err(|error| {
                format!("Nettoyage du téléchargement partiel Sites impossible : {error}")
            })?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn hash_existing_download(path: &Path) -> Result<(u64, String), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Fichier média précédemment finalisé introuvable : {error}"))?;
    if !metadata.file_type().is_file() || metadata.len() == 0 || metadata.len() > MAX_DOWNLOAD_BYTES
    {
        return Err("download_failed: le fichier finalisé existant n’est pas un fichier média régulier de taille acceptable.".to_owned());
    }
    let mut file = fs::File::open(path)
        .map_err(|error| format!("Lecture du média finalisé existant impossible : {error}"))?;
    let mut sha = Sha256::new();
    let mut count = 0_u64;
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            format!("download_failed: relecture du média finalisé interrompue : {error}")
        })?;
        if read == 0 {
            break;
        }
        count = count.saturating_add(read as u64);
        if count > MAX_DOWNLOAD_BYTES {
            return Err(
                "download_failed: le média finalisé dépasse la limite de 1 Gio.".to_owned(),
            );
        }
        sha.update(&buffer[..read]);
    }
    if count != metadata.len() {
        return Err(
            "download_failed: le média finalisé a changé pendant sa vérification.".to_owned(),
        );
    }
    Ok((count, format!("{:x}", sha.finalize())))
}

fn check_download_destination(
    project_id: &str,
    category: ProjectMediaCategory,
) -> Result<(), String> {
    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    paths.ensure_standard_tree()?;
    let destination = paths.ensure_category_directory(category)?;
    let probe = destination.join(format!(".preflight-{}.tmp", uuid::Uuid::new_v4().simple()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .and_then(|file| {
            drop(file);
            fs::remove_file(&probe)
        })
        .map_err(|error| format!("La destination du média dans medias/ n’est pas inscriptible : {error}"))
}

fn operation_for_job(
    job: &SiteJob,
    request: &SiteRequest,
    outputs: &Value,
    status: &str,
    error: Option<String>,
    completed_at: i64,
) -> OperationRecord {
    OperationRecord {
        operation_id: format!("sites-{}", job.job_id.replace('-', "")),
        project_id: job.project_id.clone(),
        draft_id: None,
        tool_id: TOOL_ID.to_owned(),
        status: status.to_owned(),
        settings: json!({"provider":job.provider,"action":job.action}),
        inputs: request.params.clone(),
        outputs: outputs.clone(),
        error,
        created_at_ms: job.created_at_ms,
        started_at_ms: job.started_at_ms,
        completed_at_ms: Some(completed_at),
        duration_ms: job
            .started_at_ms
            .map(|started| completed_at.saturating_sub(started)),
    }
}

fn execute_search(
    database: &mut Database,
    job: &SiteJob,
    request: &SiteRequest,
    params: SearchParams,
) -> Result<(), String> {
    let outputs = search_media(&request.provider, &params)?;
    let (pause, cancel) = request_flags(database, &job.job_id)?;
    if cancel {
        return Err("control_cancelled: annulation demandée.".to_owned());
    }
    if pause {
        return Err("control_paused: pause demandée.".to_owned());
    }
    let job_now = now_ms();
    let mut operation = operation_for_job(job, request, &outputs, "completed", None, job_now);
    operation.outputs = json!({"requestId":job.request_id,"provider":job.provider,"action":job.action,"count":outputs["count"],"sourceRequestId":job.request_id});
    database.finish_site_job(
        &job.job_id,
        &operation,
        &[],
        &outputs,
        "completed",
        "Recherche terminée; les originaux peuvent être téléchargés par media_id.",
        None,
    )
}

fn execute_download(
    database: &mut Database,
    job: &SiteJob,
    request: &SiteRequest,
    params: DownloadParams,
) -> Result<(), String> {
    let item = read_search_result(
        database,
        &request.project_id,
        &request.provider,
        &params.source_request_id,
        &params.media_id,
    )?;
    let download_url = item
        .get("download_url")
        .and_then(Value::as_str)
        .ok_or_else(|| "URL du média absente des résultats officiels.".to_owned())?;
    let mime_hint = item.get("mime_type").and_then(Value::as_str).unwrap_or("");
    let ext_hint = extension_for(mime_hint)?;
    let category = media_category_for_mime(mime_hint)?;
    let paths = ProjectMediaPaths::for_project_id(&request.project_id)?;
    paths.ensure_standard_tree()?;
    let root = paths.ensure_category_directory(category)?;
    let staging_root = paths.ensure_staging_directory(category, &job.job_id)?;
    let file_name = site_media_filename(&request.provider, &params.media_id, category, ext_hint);
    let destination = root.join(&file_name);
    cleanup_partial_downloads(&staging_root)?;
    let mut resumed_verified_file = destination.exists();
    let (size, sha256, mime) = if resumed_verified_file {
        let (size, sha256) = hash_existing_download(&destination)?;
        (size, sha256, mime_hint.to_owned())
    } else {
        let staging = staging_root.join(format!(".download-{}.part", uuid::Uuid::new_v4().simple()));
        let mut last_progress_bytes = 0_u64;
        let mut last_progress_at = std::time::Instant::now();
        let (size, sha256, mime) = download_to_staging(
            &request.provider,
            download_url,
            &staging,
            |received, total| {
                let (pause, cancel) = request_flags(database, &job.job_id)?;
                if cancel {
                    return Err("control_cancelled: annulation demandée.".to_owned());
                }
                if pause {
                    return Err("control_paused: pause demandée.".to_owned());
                }
                if received > 0
                    && (received.saturating_sub(last_progress_bytes) >= 8 * 1024 * 1024
                        || last_progress_at.elapsed() >= Duration::from_secs(1))
                {
                    let message = if total > 0 {
                        format!(
                            "Téléchargement média : {:.1} Mio sur {:.1} Mio reçus.",
                            received as f64 / (1024.0 * 1024.0),
                            total as f64 / (1024.0 * 1024.0)
                        )
                    } else {
                        format!(
                            "Téléchargement média : {:.1} Mio reçus.",
                            received as f64 / (1024.0 * 1024.0)
                        )
                    };
                    database.connection.execute(
                        "UPDATE site_jobs SET status_message=?2,updated_at_ms=?3 WHERE job_id=?1 AND status IN ('running','pause_requested')",
                        params![job.job_id, message, now_ms()],
                    ).map_err(|error| format!("Impossible d’actualiser la progression Sites : {error}"))?;
                    last_progress_bytes = received;
                    last_progress_at = std::time::Instant::now();
                }
                Ok(())
            },
        )?;
        let extension = extension_for(&mime)?;
        if extension != ext_hint || media_category_for_mime(&mime)? != category {
            return Err(cleanup_after_failure(
                "download_failed: type MIME reçu différent du type annoncé dans le résultat de recherche.".to_owned(),
                "Nettoyage du téléchargement temporaire impossible.",
                fs::remove_file(&staging),
            ));
        }
        if let Err(error) = fs::rename(&staging, &destination) {
            let matching_existing = destination.exists()
                && hash_existing_download(&destination).is_ok_and(
                    |(existing_size, existing_sha)| existing_size == size && existing_sha == sha256,
                );
            if matching_existing {
                resumed_verified_file = true;
                fs::remove_file(&staging).map_err(|cleanup| {
                    format!("Le média partagé est valide, mais le fichier temporaire ne peut être nettoyé : {cleanup}")
                })?;
            } else {
                return Err(cleanup_after_failure(
                    format!("Finalisation du téléchargement média impossible : {error}"),
                    "Nettoyage du téléchargement temporaire impossible.",
                    fs::remove_file(&staging),
                ));
            }
        }
        (size, sha256, mime)
    };
    let completed_at = now_ms();
    let download_quality = item
        .get("download_quality")
        .and_then(Value::as_str)
        .unwrap_or("best_available");
    let outputs = json!({"schema_version":1,"request_id":job.request_id,"project_id":job.project_id,"provider":job.provider,"source_request_id":params.source_request_id,"media_id":params.media_id,"download_quality":download_quality,"resumed_verified_file":resumed_verified_file,"file_name":file_name,"path":destination.display().to_string(),"size_bytes":size,"sha256":sha256,"source_url":item["source_url"],"mime_type":mime});
    let operation = operation_for_job(job, request, &outputs, "completed", None, completed_at);
    let artifact = ArtifactRecord {
        artifact_id: format!("sites-{}-media", job.job_id.replace('-', "")),
        project_id: job.project_id.clone(),
        tool_id: TOOL_ID.to_owned(),
        kind: if mime.starts_with("video/") {
            "video"
        } else {
            "image"
        }
        .to_owned(),
        name: file_name,
        mime_type: mime,
        storage_ref: destination.display().to_string(),
        sha256: sha256.clone(),
        prompt: None,
        metadata: json!({"operationId":operation.operation_id,"provider":job.provider,"sourceRequestId":params.source_request_id,"mediaId":params.media_id,"sourceUrl":item["source_url"],"sizeBytes":size,"downloadQuality":download_quality,"original":download_quality == "original","storage":"media-hub"}),
        created_at_ms: completed_at,
        updated_at_ms: completed_at,
    };
    if let Err(error) = database.finish_site_job(
        &job.job_id,
        &operation,
        std::slice::from_ref(&artifact),
        &outputs,
        "completed",
        "Fichier original vérifié et inscrit aux artefacts du projet.",
        None,
    ) {
        return Err(cleanup_after_failure(
            error,
            "Retrait du fichier média non inscrit impossible.",
            fs::remove_file(&destination),
        ));
    }
    Ok(())
}

pub fn run_job(job_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    let job = database.connection.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [job_id], row_to_site_job,
    ).map_err(|error| format!("Tâche Sites à exécuter introuvable : {error}"))?;
    if job.status != "running" {
        return Err(format!(
            "La tâche Sites {} n’est pas au statut running.",
            job.request_id
        ));
    }
    let request = load_job_request(&database, job_id)?;
    let action = validate_action(&request)?;
    let execution = match action {
        ValidatedAction::Search(params) => execute_search(&mut database, &job, &request, params),
        ValidatedAction::Download(params) => {
            execute_download(&mut database, &job, &request, params)
        }
        ValidatedAction::Unsupported => {
            Err("unavailable_adapter_not_verified: ce parcours n’est pas activé.".to_owned())
        }
    };
    match execution {
        Ok(()) => Ok(()),
        Err(error) => {
            let (pause, cancel) = request_flags(&database, job_id).map_err(|secondary| {
                combine_secondary_error(
                    &error,
                    "Lecture des indicateurs pause/annulation impossible.",
                    &secondary,
                )
            })?;
            if cancel {
                stop_job(
                    &mut database,
                    job_id,
                    "cancelled",
                    "Tâche annulée après la fin du bloc réseau courant.",
                )
                .map_err(|secondary| {
                    combine_secondary_error(
                        &error,
                        "Enregistrement de l’annulation impossible.",
                        &secondary,
                    )
                })?;
                return Ok(());
            }
            if pause {
                stop_job(
                    &mut database,
                    job_id,
                    "paused",
                    "Tâche mise en pause après la fin du bloc réseau courant; elle peut reprendre sans double soumission.",
                )
                .map_err(|secondary| {
                    combine_secondary_error(
                        &error,
                        "Enregistrement de la pause impossible.",
                        &secondary,
                    )
                })?;
                return Ok(());
            }
            let code = SiteJobFailureCode::from_error_message(&error);
            let completed = now_ms();
            let outputs = json!({"schema_version":1,"failure_code":code.as_str(),"message":error});
            let operation = operation_for_job(
                &job,
                &request,
                &outputs,
                "failed",
                Some(error.clone()),
                completed,
            );
            let save = database.finish_site_job(
                job_id,
                &operation,
                &[],
                &outputs,
                "failed",
                &error,
                Some(code.as_str()),
            );
            save.map_err(|save_error| {
                format!("{error} Enregistrement du statut en échec impossible : {save_error}")
            })
        }
    }
}

pub fn run_job_under_shared_scheduler(job_id: &str) -> Result<(), String> {
    validate_id(job_id, "job_id", 80)?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("Binaire Desktop introuvable pour le worker Sites : {error}"))?;
    let root = executable
        .ancestors()
        .find(|candidate| {
            candidate.join("tools/resource-scheduler.mjs").is_file()
                && crate::runtime_paths::desktop_path(candidate, "sites-resource-supervisor.mjs")
                    .is_file()
        })
        .ok_or_else(|| {
            format!(
                "Le scheduler partagé ou son superviseur Sites manque près de {}.",
                executable.display()
            )
        })?;
    // Même dossier que les autres moteurs : dans le dépôt, Node vit sous backend/desktop/runtime.
    let node = crate::runtime_paths::resolve_runtime_dir(root)
        .unwrap_or_else(|| root.join("runtime"))
        .join("node.exe");
    let mut command = if node.is_file() {
        crate::system_command::background_command(node)
    } else if cfg!(debug_assertions) {
        crate::system_command::background_command("node")
    } else {
        return Err(format!(
            "Runtime Desktop incomplet : Node.js embarqué absent de {}.",
            node.display()
        ));
    };
    let output = command
        .arg(crate::runtime_paths::desktop_path(
            root,
            "sites-resource-supervisor.mjs",
        ))
        .arg("--binary")
        .arg(executable.as_os_str())
        .arg("--job-id")
        .arg(job_id)
        .current_dir(root)
        .output()
        .map_err(|error| format!("Impossible de démarrer le scheduler partagé Sites : {error}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() {
            format!(
                "Le worker Sites supervisé a échoué avec le code {}.",
                output.status
            )
        } else {
            message
        });
    }
    Ok(())
}

pub struct Workspace {
    pub selected_provider: String,
    bookmarks_sync: bookmarks::SyncController,
    legacy_bookmarks_migration: bookmarks::LegacyMigrationController,
    migration_import_pending: Option<String>,
    migration_request_to_submit: Option<bookmarks::ImportRequest>,
    migration_next_import_requested: bool,
    migration_next_import_retry_at: std::time::Instant,
    migration_pending_accept: VecDeque<(String, Option<String>, Option<String>)>,
    migration_accept_in_flight: Option<u64>,
    migration_accept_retry_at: std::time::Instant,
    migration_pending_verify: Option<(i64, Value)>,
    migration_last_verified_success_ms: Option<i64>,
    migration_verify_retry_at: std::time::Instant,
    favorite_add_to_submit: Option<bookmarks::ImportRequest>,
    favorite_add_in_flight: Option<bookmarks::ImportRequest>,
    favorite_folder_ensure_pending: Option<String>,
    favorite_folder_ensure_in_flight: Option<String>,
    address: String,
    address_edited: bool,
    open_requested: bool,
    sites_screen_requested: bool,
    pending_navigation: Option<String>,
    jobs: Vec<SiteJob>,
    jobs_project_id: String,
    jobs_generation: u64,
    jobs_refresh_pending: bool,
    worker: Option<(String, jobs_poll::Task<SitesJobRunResult>)>,
    job_failure_pending: Option<(String, String)>,
    job_failure_worker: Option<(String, jobs_poll::Task<SupervisorFailurePersist>)>,
    job_failure_retry_at: std::time::Instant,
    database_poll: Option<jobs_poll::Task<SitesPollResult>>,
    last_poll: std::time::Instant,
    last_job_refresh: std::time::Instant,
    last_database_error: Option<(String, String, std::time::Instant)>,
    last_notice: Option<String>,
    last_error: Option<String>,
    database_error_message: Option<String>,
    rail_preference: rail_preference::RailPreference,
    workspace_browser_dirty: bool,
    last_bookmarks_sync_revision: u64,
    last_bookmarks_migration_revision: u64,
    #[cfg(windows)]
    browser: EmbeddedBrowser,
    #[cfg(windows)]
    flow_browser: flow_browser::FlowBrowser,
    #[cfg(windows)]
    browser_dock_overlay_open: bool,
    #[cfg(windows)]
    browser_principal_view: bool,
    #[cfg(windows)]
    flow_mode: bool,
    #[cfg(windows)]
    browser_was_visible: bool,
    #[cfg(windows)]
    restore_snapshot_requested: bool,
    #[cfg(windows)]
    pending_address_navigation: Option<(i32, String)>,
    #[cfg(windows)]
    pending_address_page_selection: Option<i32>,
    #[cfg(windows)]
    pending_address_new_page: bool,
    #[cfg(windows)]
    pending_detach_session_id: Option<(String, std::time::Instant)>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            selected_provider: "meta-ai".to_owned(),
            bookmarks_sync: bookmarks::SyncController::default(),
            legacy_bookmarks_migration: bookmarks::LegacyMigrationController::default(),
            migration_import_pending: None,
            migration_request_to_submit: None,
            migration_next_import_requested: false,
            migration_next_import_retry_at: std::time::Instant::now(),
            migration_pending_accept: VecDeque::new(),
            migration_accept_in_flight: None,
            migration_accept_retry_at: std::time::Instant::now(),
            migration_pending_verify: None,
            migration_last_verified_success_ms: None,
            migration_verify_retry_at: std::time::Instant::now(),
            favorite_add_to_submit: None,
            favorite_add_in_flight: None,
            favorite_folder_ensure_pending: None,
            favorite_folder_ensure_in_flight: None,
            address: String::new(),
            address_edited: false,
            open_requested: false,
            sites_screen_requested: false,
            pending_navigation: None,
            jobs: Vec::new(),
            jobs_project_id: String::new(),
            jobs_generation: 0,
            jobs_refresh_pending: true,
            worker: None,
            job_failure_pending: None,
            job_failure_worker: None,
            job_failure_retry_at: std::time::Instant::now(),
            database_poll: None,
            last_poll: std::time::Instant::now(),
            last_job_refresh: std::time::Instant::now(),
            last_database_error: None,
            last_notice: None,
            last_error: None,
            database_error_message: None,
            rail_preference: rail_preference::RailPreference::default(),
            workspace_browser_dirty: false,
            last_bookmarks_sync_revision: 0,
            last_bookmarks_migration_revision: 0,
            #[cfg(windows)]
            browser: EmbeddedBrowser::default(),
            #[cfg(windows)]
            flow_browser: flow_browser::FlowBrowser::default(),
            #[cfg(windows)]
            browser_dock_overlay_open: false,
            #[cfg(windows)]
            browser_principal_view: false,
            #[cfg(windows)]
            flow_mode: false,
            #[cfg(windows)]
            browser_was_visible: false,
            #[cfg(windows)]
            restore_snapshot_requested: false,
            #[cfg(windows)]
            pending_address_navigation: None,
            #[cfg(windows)]
            pending_address_page_selection: None,
            #[cfg(windows)]
            pending_address_new_page: false,
            #[cfg(windows)]
            pending_detach_session_id: None,
        }
    }
}

impl Workspace {
    pub fn browser_presentation_phase(&self) -> &'static str {
        #[cfg(windows)]
        {
            self.flow_browser.presentation_phase_label()
        }
        #[cfg(not(windows))]
        {
            "hidden"
        }
    }

    pub fn is_cef_running(&self) -> bool {
        #[cfg(windows)]
        {
            self.flow_browser.is_process_running()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn is_busy_for_idle_reaper(&self) -> bool {
        #[cfg(windows)]
        {
            self.flow_browser.is_busy_for_idle_reaper() || self.restore_snapshot_requested
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn idle_timeout_override(&self) -> Option<std::time::Duration> {
        #[cfg(windows)]
        {
            if self.restore_snapshot_requested {
                None
            } else {
                self.flow_browser.idle_timeout_override()
            }
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn sleep_idle_browser(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) -> bool {
        #[cfg(windows)]
        let closed_flow = self.flow_browser.sleep_idle_session();
        #[cfg(not(windows))]
        let closed_flow = false;
        let closed_host = host.close_cef(crate::webview_host::Surface::Sites);
        if closed_flow || closed_host {
            self.restore_snapshot_requested = true;
            true
        } else {
            false
        }
    }

    /// À appeler une fois par l’hôte réel; `default()` n’ouvre jamais la base.
    pub(crate) fn restore_rail_preference(&mut self) {
        if let Err(error) =
            Database::open().and_then(|database| self.rail_preference.load(&database))
        {
            self.last_error = Some(format!("Préférence du rail illisible : {error}"));
        }
    }

    #[cfg(windows)]
    fn open_native_bookmark_manager(&mut self) -> Result<(), String> {
        self.flow_mode = true;
        self.browser_principal_view = false;
        self.address = "chrome://bookmarks/".to_owned();
        self.address_edited = false;
        self.last_error = None;
        self.flow_browser
            .open_page_in_session("chrome://bookmarks/", "default", false)
    }

    #[cfg(windows)]
    fn poll_legacy_bookmark_migration(&mut self) {
        if let Err(error) = self.legacy_bookmarks_migration.ensure_started() {
            self.last_error = Some(format!(
                "Impossible de préparer le transfert des favoris : {error}"
            ));
            return;
        }
        if self.legacy_bookmarks_migration.take_worker_restart_notice() {
            self.migration_accept_in_flight = None;
            self.migration_accept_retry_at = std::time::Instant::now();
            self.migration_next_import_requested = false;
            self.migration_next_import_retry_at = std::time::Instant::now();
        }

        let snapshot = self.bookmarks_sync.snapshot();
        if let (Some(last_success_ms), Some(tree)) =
            (snapshot.last_success_ms, snapshot.tree.as_ref())
            && self.migration_last_verified_success_ms != Some(last_success_ms)
            && self
                .migration_pending_verify
                .as_ref()
                .is_none_or(|(pending_ms, _)| *pending_ms != last_success_ms)
        {
            self.migration_pending_verify = Some((last_success_ms, tree.clone()));
            self.migration_verify_retry_at = std::time::Instant::now();
        }

        for result in self.flow_browser.take_bookmark_operation_results() {
            if self
                .favorite_add_in_flight
                .as_ref()
                .is_some_and(|request| request.request_id == result.request_id)
            {
                if let Some(request) = self.favorite_add_in_flight.take() {
                    let error = result.error.map(bookmark_operation_error).or_else(|| {
                        result
                            .item_id
                            .is_none()
                            .then(|| "Le Navigateur n’a pas confirmé le favori.".to_owned())
                    });
                    if let Some(error) = error {
                        self.last_error = Some(error);
                    }
                    let _ = request;
                    self.bookmarks_sync.retry();
                    self.sites_screen_requested = true;
                }
            } else if self.favorite_folder_ensure_in_flight.as_deref()
                == Some(result.request_id.as_str())
            {
                self.favorite_folder_ensure_in_flight = None;
                let error = result.error.map(bookmark_operation_error).or_else(|| {
                    result
                        .item_id
                        .is_none()
                        .then(|| "Chromium n’a pas confirmé le dossier.".to_owned())
                });
                if let Some(error) = error {
                    self.last_error = Some(error);
                }
                self.bookmarks_sync.retry();
            } else if result.request_id.starts_with("site-content-") {
                self.last_error = Some(
                    "Résultat Chromium reçu pour une préparation de favoris obsolète.".to_owned(),
                );
            } else {
                if self.migration_import_pending.as_deref() == Some(result.request_id.as_str()) {
                    self.migration_import_pending = None;
                }
                self.migration_pending_accept.push_back((
                    result.request_id,
                    result.item_id,
                    result.error.map(bookmark_operation_error),
                ));
            }
        }

        match self.legacy_bookmarks_migration.take_accept_ack() {
            Ok(Some((command_id, result))) => {
                if self.migration_accept_in_flight == Some(command_id) {
                    self.migration_accept_in_flight = None;
                    match result {
                        Ok(()) => {
                            self.migration_pending_accept.pop_front();
                        }
                        Err(error) => {
                            self.last_error = Some(format!(
                                "Le résultat du favori n’a pas été confirmé dans SQLite : {error}"
                            ));
                            self.migration_accept_retry_at =
                                std::time::Instant::now() + Duration::from_secs(1);
                        }
                    }
                } else {
                    self.last_error = Some(
                        "Confirmation de migration reçue pour une commande obsolète; le résultat sera repris.".to_owned(),
                    );
                    self.migration_accept_in_flight = None;
                    self.migration_accept_retry_at = std::time::Instant::now();
                }
            }
            Ok(None) => {}
            Err(error) => {
                if self.migration_accept_in_flight.take().is_some() {
                    self.migration_accept_retry_at =
                        std::time::Instant::now() + Duration::from_secs(1);
                }
                self.last_error = Some(error);
            }
        }

        if self.migration_accept_in_flight.is_none()
            && std::time::Instant::now() >= self.migration_accept_retry_at
            && let Some((request_id, bookmark_id, error)) =
                self.migration_pending_accept.front().cloned()
        {
            match self.legacy_bookmarks_migration.accept_result(
                &request_id,
                bookmark_id.as_deref(),
                error.as_deref(),
            ) {
                Ok(command_id) => self.migration_accept_in_flight = Some(command_id),
                Err(error) => {
                    self.last_error = Some(error);
                    self.migration_accept_retry_at =
                        std::time::Instant::now() + Duration::from_secs(1);
                }
            }
        }

        let migration_summary = self.legacy_bookmarks_migration.summary();
        let migration_state = migration_summary["state"].as_str().unwrap_or("not_started");
        if migration_state == "complete"
            && let Some((last_success_ms, _)) = self.migration_pending_verify.take()
        {
            self.migration_last_verified_success_ms = Some(last_success_ms);
        } else if migration_state == "verifying"
            && std::time::Instant::now() >= self.migration_verify_retry_at
            && let Some((_, tree)) = self.migration_pending_verify.as_ref()
        {
            match self.legacy_bookmarks_migration.verify_persisted_tree(tree) {
                Ok(()) => {
                    self.migration_verify_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
                Err(error) => {
                    self.last_error = Some(error);
                    self.migration_verify_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
            }
        }

        let on_bookmarks_page = matches!(
            self.flow_browser.current_page(),
            Some("chrome://bookmarks/" | "chrome://bookmarks")
        ) && self.flow_browser.active_session_id() == Some("default");
        if !on_bookmarks_page {
            return;
        }

        if let Some(request_id) = self.favorite_folder_ensure_pending.clone() {
            match self
                .flow_browser
                .ensure_site_content_folder(request_id.clone())
            {
                Ok(true) => {
                    self.favorite_folder_ensure_pending = None;
                    self.favorite_folder_ensure_in_flight = Some(request_id);
                }
                Ok(false) => {}
                Err(error) => {
                    self.favorite_folder_ensure_pending = None;
                    self.last_error = Some(error);
                }
            }
        }

        if let Some(request) = self.favorite_add_to_submit.clone() {
            match self.flow_browser.import_bookmark(&request) {
                Ok(true) => {
                    self.favorite_add_to_submit = None;
                    self.favorite_add_in_flight = Some(request);
                }
                Ok(false) => {}
                Err(error) => {
                    self.favorite_add_to_submit = None;
                    self.last_error = Some(error);
                    self.sites_screen_requested = true;
                }
            }
        }

        if migration_state == "running"
            && std::time::Instant::now() >= self.migration_next_import_retry_at
            && self.migration_request_to_submit.is_none()
            && self.migration_import_pending.is_none()
            && self.migration_pending_accept.is_empty()
            && !self.migration_next_import_requested
        {
            match self.legacy_bookmarks_migration.request_next_import() {
                Ok(()) => self.migration_next_import_requested = true,
                Err(error) => {
                    self.last_error = Some(error);
                    self.migration_next_import_retry_at =
                        std::time::Instant::now() + Duration::from_secs(1);
                }
            }
        }

        if self.migration_next_import_requested {
            match self.legacy_bookmarks_migration.take_import_result() {
                Ok(Some(Ok(request))) => {
                    self.migration_next_import_requested = false;
                    self.migration_request_to_submit = request;
                }
                Ok(Some(Err(error))) => {
                    self.migration_next_import_requested = false;
                    self.last_error = Some(error);
                    self.migration_next_import_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
                Ok(None) => {}
                Err(error) => {
                    self.migration_next_import_requested = false;
                    self.last_error = Some(error);
                    self.migration_next_import_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
            }
        }

        let Some(request) = self.migration_request_to_submit.clone() else {
            return;
        };
        match self.flow_browser.import_bookmark(&request) {
            Ok(true) => {
                self.migration_import_pending = Some(request.request_id.clone());
                self.migration_request_to_submit = None;
            }
            Ok(false) => {}
            Err(error) => {
                let request_id = request.request_id.clone();
                self.migration_request_to_submit = None;
                self.migration_pending_accept
                    .push_back((request_id, None, Some(error.clone())));
                self.last_error = Some(error);
            }
        }
    }

    fn report_database_error(&mut self, category: &str, error: impl std::fmt::Display) {
        let detail = error.to_string();
        let message = format!("Base Sites · {category} : {detail}");
        self.database_error_message = Some(message.clone());
        let should_report = self.last_database_error.as_ref().is_none_or(
            |(last_category, last_detail, last_reported)| {
                last_category != category
                    || last_detail != &detail
                    || last_reported.elapsed() >= Duration::from_secs(15)
            },
        );
        if should_report {
            self.last_error = Some(message);
            self.last_database_error =
                Some((category.to_owned(), detail, std::time::Instant::now()));
        }
    }

    fn clear_database_error(&mut self, category: &str) {
        if self
            .last_database_error
            .as_ref()
            .is_some_and(|(last_category, _, _)| last_category == category)
        {
            self.database_error_message = None;
            if let Some((last_category, last_detail, _)) = self.last_database_error.take() {
                let message = format!("Base Sites · {last_category} : {last_detail}");
                if self.last_error.as_deref() == Some(message.as_str()) {
                    self.last_error = None;
                }
            }
        }
    }

    fn queue_job_failure_persistence(&mut self, job_id: &str, failure: &str, reason: String) {
        self.job_failure_pending = Some((job_id.to_owned(), failure.to_owned()));
        self.job_failure_retry_at = std::time::Instant::now();
        self.last_error = Some(format!(
            "Tâche Sites {job_id} · statut durable incertain; nouvel essai de persistance prévu : {reason}"
        ));
    }

    pub fn poll(&mut self, ctx: &crate::host_window::HostWakeup, project_id: &str) -> Option<String> {
        #[cfg(windows)]
        {
            if let Err(error) = self.flow_browser.poll(ctx, project_id) {
                self.last_error = Some(error);
            }
            clear_recovered_flow_poll_error(
                &mut self.last_error,
                self.flow_browser.take_recovered_project_poll_error(),
            );
            if let Some((target_session, started_at)) = self.pending_detach_session_id.clone() {
                if started_at.elapsed() >= Duration::from_secs(10) {
                    self.pending_detach_session_id = None;
                } else if !self.flow_browser.tab_actions_locked()
                    && let Some(page_id) = self
                        .flow_browser
                        .pages()
                        .iter()
                        .rev()
                        .find(|page| page.session_id == target_session && !page.detached)
                        .map(|page| page.id)
                {
                    self.pending_detach_session_id = None;
                    if let Err(error) = self.flow_browser.detach_page(page_id) {
                        self.flow_browser.set_error_feedback(error);
                    }
                }
            }
            if let Err(error) = self
                .flow_browser
                .sleep_other_sessions_if_needed(self.browser_principal_view)
            {
                self.last_error = Some(error);
            }
        }
        let rail_before = self.rail_preference.collapsed();
        if let Some(error) = self.rail_preference.poll(ctx, Database::open) {
            #[cfg(windows)]
            self.flow_browser.set_error_feedback(error.clone());
            self.workspace_browser_dirty = true;
            self.last_error = Some(error);
        }
        if self.rail_preference.collapsed() != rail_before {
            self.workspace_browser_dirty = true;
        }
        #[cfg(windows)]
        self.poll_legacy_bookmark_migration();
        #[cfg(windows)]
        if !self.address_edited
            && self.pending_navigation.is_none()
            && !self.open_requested
            && let Some(page) = self.flow_browser.current_page()
        {
            self.address = page.to_owned();
        }
        let project_changed =
            reset_jobs_for_project_change(&mut self.jobs, &mut self.jobs_project_id, project_id);
        if project_changed {
            self.jobs_generation = self.jobs_generation.wrapping_add(1);
            self.jobs_refresh_pending = true;
        }

        let mut opened_provider = None;
        let completed_job = self
            .worker
            .as_mut()
            .map(|(job_id, task)| (job_id.clone(), task.try_take()));
        if let Some((job_id, result)) = completed_job {
            match result {
                Ok(Some(Ok(result))) => {
                    if let Some(error) = result.failure {
                        match result.failure_persist_result {
                            Some(Ok(
                                SupervisorFailurePersist::Recorded
                                | SupervisorFailurePersist::AlreadyRecorded,
                            )) => {
                                self.last_error = Some(format!(
                                    "Tâche Sites {job_id} · runner en échec; statut durable confirmé dans SQLite : {error}"
                                ));
                            }
                            Some(Ok(SupervisorFailurePersist::AlreadyTransitioned(status))) => {
                                self.last_error = Some(format!(
                                    "Tâche Sites {job_id} · runner en échec ({error}); SQLite avait déjà fait passer la tâche à « {status} », statut conservé."
                                ));
                            }
                            Some(Ok(SupervisorFailurePersist::Missing)) => {
                                self.last_error = Some(format!(
                                    "Tâche Sites {job_id} · runner en échec ({error}); aucune ligne SQLite n’existe pour enregistrer cet échec."
                                ));
                            }
                            Some(Err(persist_error)) => {
                                self.queue_job_failure_persistence(&job_id, &error, persist_error);
                            }
                            None => {
                                self.queue_job_failure_persistence(
                                    &job_id,
                                    &error,
                                    "le runner n’a retourné aucune confirmation SQLite".to_owned(),
                                );
                            }
                        }
                    } else {
                        self.last_notice = Some(format!("Tâche Sites {job_id} terminée."));
                        let task_error_prefix = format!("Tâche Sites {job_id} ·");
                        if self
                            .last_error
                            .as_deref()
                            .is_some_and(|message| message.starts_with(&task_error_prefix))
                        {
                            self.last_error = None;
                        }
                    }
                    self.worker = None;
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.job_failure_pending = Some((job_id.clone(), error.clone()));
                    self.job_failure_retry_at = std::time::Instant::now();
                    self.last_error = Some(format!(
                        "Tâche Sites {job_id} · arrêt du worker; statut durable incertain, nouvel essai de persistance prévu : {error}"
                    ));
                    self.worker = None;
                }
                Ok(None) => {}
            }
        }

        let completed_job_failure = self
            .job_failure_worker
            .as_mut()
            .map(|(job_id, task)| (job_id.clone(), task.try_take()));
        if let Some((job_id, result)) = completed_job_failure {
            match result {
                Ok(Some(Ok(outcome))) => {
                    self.job_failure_worker = None;
                    self.job_failure_pending = None;
                    self.last_error = Some(match outcome {
                        SupervisorFailurePersist::Recorded
                        | SupervisorFailurePersist::AlreadyRecorded => format!(
                            "Tâche Sites {job_id} · runner indisponible; l’échec a été enregistré dans SQLite."
                        ),
                        SupervisorFailurePersist::AlreadyTransitioned(status) => format!(
                            "Tâche Sites {job_id} · runner indisponible; SQLite avait déjà fait passer la tâche à « {status} », statut conservé."
                        ),
                        SupervisorFailurePersist::Missing => format!(
                            "Tâche Sites {job_id} · runner indisponible; ligne SQLite absente, aucun échec n’a pu être enregistré."
                        ),
                    });
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.job_failure_worker = None;
                    self.job_failure_retry_at = std::time::Instant::now() + Duration::from_secs(2);
                    self.last_error = Some(format!(
                        "Tâche Sites {job_id} · statut durable incertain; nouvelle tentative prévue : {error}"
                    ));
                }
                Ok(None) => {}
            }
        }

        let completed_poll = self.database_poll.as_mut().map(jobs_poll::Task::try_take);
        if let Some(result) = completed_poll {
            match result {
                Ok(Some(Ok(result))) => {
                    self.database_poll = None;
                    let result_is_current =
                        sites_poll_matches_project(&result, project_id, self.jobs_generation);
                    match result.data {
                        Err(error) => self.report_database_error("open", error),
                        Ok(data) => {
                            self.clear_database_error("open");
                            match data.open_request {
                                Ok(Some(provider_id)) => {
                                    self.clear_database_error("open-request");
                                    self.selected_provider = provider_id.clone();
                                    self.address = provider(&provider_id)
                                        .map(|entry| entry.url.to_owned())
                                        .unwrap_or_default();
                                    self.address_edited = false;
                                    self.open_requested = true;
                                    opened_provider = Some(provider_id);
                                }
                                Ok(None) => self.clear_database_error("open-request"),
                                Err(error) => self.report_database_error("open-request", error),
                            }
                            match data.claimed_job {
                                Some(Ok(Some(job))) => {
                                    self.clear_database_error("claim-job");
                                    let job_id = job.job_id.clone();
                                    let worker_job_id = job_id.clone();
                                    let task = jobs_poll::Task::spawn(
                                        "sites-job-runner",
                                        ctx.clone(),
                                        move || {
                                            let run_result = std::panic::catch_unwind(
                                                std::panic::AssertUnwindSafe(|| {
                                                    run_job_under_shared_scheduler(&worker_job_id)
                                                }),
                                            )
                                            .unwrap_or_else(|_| {
                                                Err("Le runner Sites s’est arrêté après une panique."
                                                    .to_owned())
                                            });
                                            match run_result {
                                                Ok(()) => Ok(SitesJobRunResult {
                                                    failure: None,
                                                    failure_persist_result: None,
                                                }),
                                                Err(error) => Ok(SitesJobRunResult {
                                                    failure: Some(error.clone()),
                                                    failure_persist_result: Some(
                                                        fail_supervisor_job(&worker_job_id, &error),
                                                    ),
                                                }),
                                            }
                                        },
                                    );
                                    match task {
                                        Ok(task) => self.worker = Some((job_id, task)),
                                        Err(error) => {
                                            self.job_failure_pending = Some((
                                                job_id.clone(),
                                                format!(
                                                    "Le runner réclamé n’a pas démarré : {error}"
                                                ),
                                            ));
                                            self.job_failure_retry_at = std::time::Instant::now();
                                            self.last_error = Some(format!(
                                                "Tâche Sites {job_id} · {error} · statut durable incertain; nouvel essai de persistance prévu."
                                            ));
                                        }
                                    }
                                }
                                Some(Ok(None)) => self.clear_database_error("claim-job"),
                                Some(Err(error)) => self.report_database_error("claim-job", error),
                                None => {}
                            }
                            if let Some(jobs) = data.jobs
                                && result_is_current
                            {
                                match jobs {
                                    Ok(jobs) => {
                                        self.jobs = jobs;
                                        self.clear_database_error("list-jobs");
                                    }
                                    Err(error) => self.report_database_error("list-jobs", error),
                                }
                            }
                        }
                    }
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.database_poll = None;
                    self.report_database_error("worker", error);
                }
                Ok(None) => {}
            }
        }

        if self.job_failure_worker.is_none()
            && std::time::Instant::now() >= self.job_failure_retry_at
            && let Some((job_id, failure)) = self.job_failure_pending.clone()
        {
            let worker_job_id = job_id.clone();
            match jobs_poll::Task::spawn("sites-job-failure-persist", ctx.clone(), move || {
                fail_supervisor_job(&worker_job_id, &failure)
            }) {
                Ok(task) => self.job_failure_worker = Some((job_id, task)),
                Err(error) => {
                    self.job_failure_retry_at = std::time::Instant::now() + Duration::from_secs(2);
                    self.last_error = Some(format!(
                        "Tâche Sites {job_id} · statut durable incertain; démarrage de la persistance échoué, nouvel essai prévu : {error}"
                    ));
                }
            }
        }

        if self.database_poll.is_none() && self.last_poll.elapsed() >= Duration::from_millis(800) {
            let now = std::time::Instant::now();
            let should_refresh_jobs = self.jobs_refresh_pending
                || self.last_job_refresh.elapsed() >= Duration::from_millis(1200);
            let should_claim_job = sites_job_claim_allowed(
                self.worker.is_some(),
                self.job_failure_pending.is_some(),
                self.job_failure_worker.is_some(),
            );
            let worker_project_id = project_id.to_owned();
            let worker_generation = self.jobs_generation;
            self.last_poll = now;
            let task = jobs_poll::Task::spawn("sites-database-poll", ctx.clone(), move || {
                Ok(poll_sites_database(
                    worker_project_id,
                    worker_generation,
                    should_claim_job,
                    should_refresh_jobs,
                ))
            });
            match task {
                Ok(task) => {
                    self.database_poll = Some(task);
                    if should_refresh_jobs {
                        self.last_job_refresh = now;
                        self.jobs_refresh_pending = false;
                    }
                }
                Err(error) => self.report_database_error("worker", error),
            }
        }
        ctx.request_repaint_after(Duration::from_millis(350));
        opened_provider
    }

    pub fn browser_favicons(&self) -> std::sync::Arc<std::collections::HashMap<String, String>> {
        #[cfg(windows)]
        {
            self.flow_browser.favicons()
        }
        #[cfg(not(windows))]
        std::sync::Arc::default()
    }

    /// Lecture seule : l’état peut être relu par l’interface et par les agents
    /// sans consommer les demandes en attente.
    pub fn browser_snapshot(&self) -> Value {
        #[cfg(windows)]
        {
            let sessions = self
                .flow_browser
                .sessions()
                .iter()
                .map(|session| serde_json::json!({
                    "id": session.id,
                    "name": session.name
                }))
                .collect::<Vec<_>>();
            let preview = self.flow_browser.preview_pages_for_snapshot();
            let using_preview = preview.is_some();
            let (source_pages, active_page_id) = match preview.as_ref() {
                Some((preview_pages, preview_active)) => (preview_pages.as_slice(), *preview_active),
                None => (self.flow_browser.pages(), self.flow_browser.active_page_id()),
            };
            let pages = source_pages
                .iter()
                .map(|page| serde_json::json!({
                    "id": page.id,
                    "url": page.url,
                    "title": page.title,
                    "sessionId": page.session_id,
                    "targetId": page.target_id,
                    "subtitle": page.url,
                    "discarded": page.discarded,
                    "detached": page.detached,
                    "faviconKey": page.favicon_key
                }))
                .collect::<Vec<_>>();
            let flow = self.flow_browser.diagnostic_state();
            let bm = self.bookmarks_sync.snapshot();
            let migration = self.legacy_bookmarks_migration.summary();
            let bookmark_items = bm
                .tree
                .as_ref()
                .map(|tree| bookmarks::flatten_items(tree, 128))
                .unwrap_or_default();
            let footer_messages = self
                .flow_browser
                .retry_error_feedback_messages()
                .into_iter()
                .enumerate()
                .map(|(idx, message)| {
                    serde_json::json!({
                        "source": "browser",
                        "key": format!("browser-error-{idx}"),
                        "message": message
                    })
                })
                .collect::<Vec<_>>();
            serde_json::json!({
                "surface": "navigator",
                "railCollapsed": self.rail_preference.collapsed(),
                "dockOverlayOpen": self.browser_dock_overlay_open,
                "principalView": self.browser_principal_view,
                "tabsLocked": self.flow_browser.tab_actions_locked() || using_preview,
                "manualSessionActive": self.flow_browser.manual_session_active(),
                "humanVerificationGate": self.flow_browser.active_human_verification_kind(),
                "activeSessionId": self.flow_browser.active_session_id(),
                "catalogNeedsRetry": self.flow_browser.browser_sessions_need_retry(),
                "catalogBusy": self.flow_browser.browser_sessions_busy(),
                "catalogWriteBlocked": self.flow_browser.browser_sessions_need_retry(),
                "sessions": sessions,
                "pages": pages,
                "activePageId": active_page_id,
                "flow": flow,
                "bookmarks": {
                    "state": bm.state,
                    "lastError": bm.last_error,
                    "retryAvailable": bm.state != "synchronized",
                    "migrationState": migration["state"],
                    "migrationTransferred": migration["transferred"],
                    "migrationTotal": migration["total"],
                    "migrationError": migration["error"],
                    "items": bookmark_items
                },
                "extensions": self.flow_browser.extensions_snapshot(),
                "footerErrors": {
                    "messages": footer_messages,
                    "showRetryBrowser": self.flow_browser.can_retry_open()
                },
                "signals": self.flow_browser.ui_signals()
            })
        }
        #[cfg(not(windows))]
        {
            serde_json::json!({
                "surface": "navigator",
                "railCollapsed": false,
                "dockOverlayOpen": false,
                "principalView": false,
                "tabsLocked": false,
                "manualSessionActive": false,
                "humanVerificationGate": null,
                "activeSessionId": null,
                "catalogNeedsRetry": false,
                "catalogBusy": false,
                "catalogWriteBlocked": false,
                "sessions": [],
                "pages": [],
                "activePageId": null,
                "flow": {
                    "active": false,
                    "controlled": false,
                    "nativeNavigationReady": false,
                    "navigationReady": false,
                    "navigationLocked": false,
                    "controlsReady": false,
                    "captureArming": false,
                    "picking": false,
                    "selectedCount": 0,
                    "downloadRetryAvailable": false,
                    "presentationPhase": "hidden",
                    "presentationError": null,
                    "closingTimedOut": false,
                    "lastError": null,
                    "status": "Navigateur indisponible hors Windows",
                    "controllerNotice": null,
                    "controllerError": null,
                    "targetProject": null,
                    "projectWarning": null,
                    "importBlockReason": null,
                    "pendingImport": null,
                    "importReport": null
                },
                "bookmarks": {
                    "state": "unavailable",
                    "lastError": null,
                    "retryAvailable": false,
                    "migrationState": "idle",
                    "migrationTransferred": 0,
                    "migrationTotal": 0,
                    "migrationError": null,
                    "items": []
                },
                "extensions": {
                    "items": [],
                    "pendingRestart": false,
                    "busy": false,
                    "lastError": null
                },
                "footerErrors": {"messages": [], "showRetryBrowser": false},
                "signals": {"projectSelector": 0, "mediaImported": 0, "importedProjectId": ""}
            })
        }
    }

    pub fn take_browser_state_push_pending(&mut self) -> bool {
        let bookmarks_rev = self.bookmarks_sync.revision();
        let bookmarks_changed = bookmarks_rev != self.last_bookmarks_sync_revision;
        self.last_bookmarks_sync_revision = bookmarks_rev;
        let migration_rev = self.legacy_bookmarks_migration.revision();
        let migration_changed = migration_rev != self.last_bookmarks_migration_revision;
        self.last_bookmarks_migration_revision = migration_rev;
        let workspace_dirty = std::mem::take(&mut self.workspace_browser_dirty);
        #[cfg(windows)]
        let flow_dirty = self.flow_browser.take_state_push_pending();
        #[cfg(not(windows))]
        let flow_dirty = false;
        flow_dirty || workspace_dirty || bookmarks_changed || migration_changed
    }

    /// Applique une commande de l’interface; tout refus devient visible dans
    /// `footerErrors` au lieu de disparaître.
    pub fn execute_browser_ui_command(
        &mut self,
        ctx: &crate::host_window::HostWakeup,
        command: crate::ui_bridge::browser::BrowserUiCommand,
    ) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.try_browser_ui_command(ctx, command).inspect_err(|error| {
                self.flow_browser.set_error_feedback(error.clone());
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (ctx, command);
            Err("Le navigateur intégré CEF est disponible uniquement sous Windows.".into())
        }
    }

    #[cfg(windows)]
    fn try_browser_ui_command(
        &mut self,
        ctx: &crate::host_window::HostWakeup,
        command: crate::ui_bridge::browser::BrowserUiCommand,
    ) -> Result<(), String> {
        use crate::ui_bridge::browser::BrowserUiCommand;
        // Pas de branche « _ » : une nouvelle commande doit être traitée ici.
        match command {
            // Réveil seul : le rectangle voyage dans l’état partagé du pont.
            BrowserUiCommand::ViewportSync => Ok(()),
            BrowserUiCommand::RailToggle => {
                self.rail_preference.toggle();
                self.workspace_browser_dirty = true;
                Ok(())
            }
            BrowserUiCommand::DockOverlaySet(open) => {
                self.browser_dock_overlay_open = open;
                self.workspace_browser_dirty = true;
                Ok(())
            }
            BrowserUiCommand::SessionSelect(view, session_id) => match (view.as_str(), session_id) {
                ("principal", _) => {
                    self.browser_principal_view = true;
                    self.workspace_browser_dirty = true;
                    self.flow_browser.clear_pending_session_switch();
                    Ok(())
                }
                ("session", Some(session_id)) => {
                    self.flow_browser
                        .switch_browser_session_with_auto_extensions(&session_id)?;
                    if std::mem::replace(&mut self.browser_principal_view, false) {
                        self.workspace_browser_dirty = true;
                    }
                    Ok(())
                }
                _ => Err("Session de navigation inconnue.".to_owned()),
            },
            BrowserUiCommand::SessionCreate(name) => {
                self.flow_browser.create_browser_session(&name, ctx)?;
                if std::mem::replace(&mut self.browser_principal_view, false) {
                    self.workspace_browser_dirty = true;
                }
                Ok(())
            }
            BrowserUiCommand::SessionRename(session_id, name) => self
                .flow_browser
                .rename_browser_session(&session_id, &name, ctx)
                .map(|_| ()),
            BrowserUiCommand::SessionDelete(session_id) => {
                if self
                    .pending_detach_session_id
                    .as_ref()
                    .is_some_and(|(sid, _)| sid == &session_id)
                {
                    self.pending_detach_session_id = None;
                }
                if self.flow_browser.delete_browser_session(&session_id, ctx)?
                    && std::mem::replace(&mut self.browser_principal_view, false)
                {
                    self.workspace_browser_dirty = true;
                }
                Ok(())
            }
            BrowserUiCommand::SessionDetach(session_id) => {
                let detached_now = self.flow_browser.detach_browser_session(&session_id)?;
                if std::mem::replace(&mut self.browser_principal_view, false) {
                    self.workspace_browser_dirty = true;
                }
                self.pending_detach_session_id =
                    (!detached_now).then(|| (session_id, std::time::Instant::now()));
                Ok(())
            }
            BrowserUiCommand::SessionRetryCatalog => {
                self.flow_browser.retry_browser_sessions_catalog();
                Ok(())
            }
            BrowserUiCommand::PageCreate => self.flow_browser.new_page(),
            BrowserUiCommand::PageActivate(page_id) => self
                .flow_browser
                .activate_page_with_auto_extensions(page_id),
            BrowserUiCommand::PageClose(page_id) => self.flow_browser.close_page(page_id),
            BrowserUiCommand::PageDiscard(page_id) => self.flow_browser.discard_page(page_id),
            BrowserUiCommand::PageDetach(page_id) => self.flow_browser.detach_page(page_id),
            BrowserUiCommand::PageReattach(page_id) => self.flow_browser.reattach_page(page_id),
            BrowserUiCommand::PageOpenInSession(url, session_id) => {
                self.flow_browser
                    .open_page_in_session_with_auto_extensions(&url, &session_id, false)
            }
            BrowserUiCommand::Nav(action, url) => match (action.as_str(), url) {
                ("open_bookmarks", _) => self.open_native_bookmark_manager(),
                ("open_url" | "navigate", Some(url)) => self.flow_browser.open(&url, false),
                ("back" | "forward" | "reload", _) => self.flow_browser.navigation(&action),
                _ => Err(format!("Navigation inconnue : {action}.")),
            },
            BrowserUiCommand::BookmarksRetry => {
                self.bookmarks_sync.retry();
                Ok(())
            }
            BrowserUiCommand::BookmarksRetryMigration => {
                let now = std::time::Instant::now();
                self.migration_next_import_retry_at = now;
                self.migration_accept_retry_at = now;
                self.migration_verify_retry_at = now;
                self.legacy_bookmarks_migration.ensure_started()
            }
            BrowserUiCommand::ExtensionsSync => self.flow_browser.sync_extensions(ctx),
            BrowserUiCommand::ExtensionsInstallLocal(path) => {
                self.flow_browser.install_local_extension(&path, ctx)
            }
            BrowserUiCommand::ExtensionsSetEnabled(id, enabled) => {
                self.flow_browser.set_extension_enabled(&id, enabled)
            }
            BrowserUiCommand::ExtensionsRemove(id) => self.flow_browser.remove_extension(&id),
            BrowserUiCommand::ExtensionsApplyRestart => {
                self.flow_browser.apply_extensions_restart()
            }
            BrowserUiCommand::ExtensionsUpdate(id, accept_permissions) => {
                self.flow_browser.update_extensions(id, accept_permissions, ctx)
            }
            BrowserUiCommand::MediaTogglePicker => {
                self.flow_browser.toggle_media_picker_for_user().map(|_| ())
            }
            BrowserUiCommand::MediaImport => self.flow_browser.trigger_media_import(),
            BrowserUiCommand::MediaReverify => self.flow_browser.reverify_pending_import(),
            BrowserUiCommand::MediaRetryFailures => self.flow_browser.retry_failed_media_imports(),
            BrowserUiCommand::MediaOpenFolder => self.flow_browser.open_media_import_folder(),
            BrowserUiCommand::MediaReleasePending => self.flow_browser.release_pending_import(),
            BrowserUiCommand::MediaRetryDownloads => self.flow_browser.retry_downloads_for_user(),
            BrowserUiCommand::PresentationRetry | BrowserUiCommand::ErrorsRetry => {
                self.flow_browser.retry_presentation_for_user()
            }
            BrowserUiCommand::CloseRetry => self.flow_browser.retry_close_transition(),
            BrowserUiCommand::ErrorsDismiss => {
                self.flow_browser.clear_error_feedback();
                Ok(())
            }
        }
    }

    pub fn execute_agent_browser_command(
        &mut self,
        ctx: &crate::host_window::HostWakeup,
        command: &crate::agent_runtime::contract::Command,
    ) -> Result<serde_json::Value, String> {
        #[cfg(not(windows))]
        {
            let _ = (ctx, command);
            return Err("Le navigateur intégré CEF est disponible uniquement sous Windows.".into());
        }
        #[cfg(windows)]
        {
            use crate::agent_runtime::contract::{BrowserControlOperation, BrowserNavDirection, Command};
            use serde_json::json;
            match command {
                Command::BrowserNavigate { url } => {
                    self.flow_mode = true;
                    self.flow_browser.ensure_controlled_for_agent(Some(url))?;
                    Ok(json!({ "disposition": "applied", "url": url, "controlled": self.flow_browser.is_controlled() }))
                }
                Command::BrowserNavigateInSession {
                    url,
                    browser_session_id,
                    background,
                } => {
                    if *background && self.flow_browser.manual_session_active() {
                        return Err("MANUAL_SESSION_ACTIVE: Le Navigateur est utilisé à la main ; la sonde s’arrête sans le fermer ni changer son mode. Recommence quand il est fermé ou confié à l’agent.".into());
                    }
                    self.flow_mode = true;
                    self.flow_browser.mark_agent_activity();
                    if let Some(kind) = self.flow_browser.active_human_verification_kind() {
                        return Err(format!(
                            "BROWSER_HUMAN_VERIFICATION_ACTIVE:{kind}: Une vérification humaine ou une connexion est active dans le navigateur. Terminez-la avant le pilotage agent."
                        ));
                    }
                    if !self.flow_browser.is_controlled() {
                        if !self.flow_browser.is_process_running() && !self.flow_browser.is_closing() {
                            self.flow_browser.set_controlled_flag(true);
                        } else {
                            self.flow_browser.switch_mode(true)?;
                        }
                    }
                    self.flow_browser
                        .open_page_in_session(url, browser_session_id, *background)
                        .map_err(|error| {
                            if error == flow_browser::TABS_BUSY {
                                format!("BROWSER_BUSY: {error}")
                            } else {
                                error
                            }
                        })?;
                    Ok(json!({
                        "disposition": "applied",
                        "url": url,
                        "browser_session_id": browser_session_id,
                        "background": background,
                        "controlled": self.flow_browser.is_controlled(),
                        "known_page_ids": self.flow_browser.kept_page_ids()
                    }))
                }
                Command::BrowserMode { controlled } => {
                    if *controlled {
                        self.flow_browser.mark_agent_activity();
                    }
                    self.flow_browser.switch_mode(*controlled)?;
                    Ok(json!({ "disposition": "applied", "controlled": controlled }))
                }
                Command::BrowserControl { operation } => {
                    self.flow_browser.mark_agent_activity();
                    match operation {
                        BrowserControlOperation::NewTab {} => self.flow_browser.new_page()?,
                        BrowserControlOperation::ActivateTab { page_id } => {
                            let id = page_id
                                .parse::<i32>()
                                .map_err(|_| format!("Identifiant d'onglet invalide : {page_id}"))?;
                            self.flow_browser.activate_page(id)?;
                        }
                        BrowserControlOperation::CloseTab { page_id } => {
                            let id = page_id
                                .parse::<i32>()
                                .map_err(|_| format!("Identifiant d'onglet invalide : {page_id}"))?;
                            self.flow_browser.close_page(id)?;
                        }
                        BrowserControlOperation::Navigation { direction } => {
                            let dir = match direction {
                                BrowserNavDirection::Back => "back",
                                BrowserNavDirection::Forward => "forward",
                                BrowserNavDirection::Reload => "reload",
                            };
                            self.flow_browser.navigation(dir)?;
                        }
                        BrowserControlOperation::CreateSession { name } => {
                            self.flow_browser.create_browser_session(name, ctx)?;
                        }
                        BrowserControlOperation::RenameSession { session_id, name } => {
                            self.flow_browser
                                .rename_browser_session(session_id, name, ctx)?;
                        }
                        BrowserControlOperation::SwitchSession { session_id } => {
                            self.flow_browser.switch_browser_session(session_id)?;
                        }
                        BrowserControlOperation::FocusAddress {} => {
                            self.flow_browser.focus_address()?;
                        }
                        BrowserControlOperation::EnsureBookmarkFolder { request_id } => {
                            let ensured = self
                                .flow_browser
                                .ensure_site_content_folder(request_id.clone())?;
                            return Ok(json!({
                                "disposition": "applied",
                                "ensured": ensured,
                                "request_id": request_id
                            }));
                        }
                    }
                    Ok(json!({ "disposition": "applied" }))
                }
                _ => Err("Commande navigateur non supportée.".into()),
            }
        }
    }

    #[cfg(windows)]
    fn ensure_browser_home_on_entry(&mut self) {
        if self.browser_was_visible {
            return;
        }
        self.browser_was_visible = true;
        if !self.open_requested && self.flow_browser.pending_open_url().is_none() {
            self.flow_browser.request_background_start();
        }
        self.request_browser_home_if_missing();
    }

    #[cfg(windows)]
    fn request_browser_home_if_missing(&mut self) {
        if self.flow_browser.background_requested() {
            // Opening the Browser route reveals the session prepared by the
            // application loop; it must not be mistaken for a missing page and
            // replaced with another startup request.
            self.flow_mode = true;
            return;
        }
        if let Some(pending_url) = self.flow_browser.pending_open_url().map(str::to_owned) {
            self.flow_mode = true;
            if !self.open_requested {
                self.address = pending_url.clone();
                self.address_edited = false;
                self.restore_snapshot_requested = pending_url == BROWSER_HOME_URL
                    && self.flow_browser.restore_tabs_enabled();
                self.open_requested = true;
                return;
            }
        }
        if self.browser.was_opened
            || !self.flow_browser.pages().is_empty()
            || self.flow_browser.has_page_view()
            || self.pending_navigation.is_some()
        {
            return;
        }
        if self.open_requested {
            if !self.address_edited
                && (self.address.trim().is_empty() || self.address == BROWSER_HOME_URL)
                && self.flow_browser.restore_tabs_enabled()
            {
                self.restore_snapshot_requested = true;
            }
            return;
        }
        self.flow_mode = true;
        if self.address_edited && !self.address.trim().is_empty() {
            self.restore_snapshot_requested = false;
        } else {
            self.address = BROWSER_HOME_URL.to_owned();
            self.address_edited = false;
            self.restore_snapshot_requested = true;
        }
        self.open_requested = true;
    }

    #[cfg(windows)]
    pub fn sync_browser(
        &mut self,
        wakeup: &crate::host_window::HostWakeup,
        window: &dyn wry::raw_window_handle::HasWindowHandle,
        pixels_per_point: f32,
        visible: bool,
        rect: Option<crate::host_window::HostRect>,
        primary_section_popup_open: bool,
        host: &mut EmbeddedWebViewHost,
    ) {
        let (local_tools_menu_open, trigger_rect, popup_rect) = (false, None, None);
        self.flow_browser
            .set_local_tools_menu_mouse_capture(visible && local_tools_menu_open);
        if visible {
            self.ensure_browser_home_on_entry();
        }
        let previous_error = self.last_error.clone();
        let restore_snapshot = self.restore_snapshot_requested
            && self.open_requested
            && self.pending_navigation.is_none();
        let request = self
            .pending_navigation
            .as_deref()
            .or_else(|| self.open_requested.then_some(self.address.as_str()));
        if let Some(request) = request {
            self.restore_snapshot_requested = false;
            let destination = flow_browser::destination(request);
            if let Some(destination) = destination {
                let previous_page = self
                    .flow_browser
                    .has_page_view()
                    .then(|| {
                        self.flow_browser
                            .active_page_id()
                            .zip(self.flow_browser.current_page().map(str::to_owned))
                    })
                    .flatten();
                self.pending_navigation = None;
                self.open_requested = false;
                self.flow_mode = true;
                self.address = destination;
                self.address_edited = false;
                self.pending_address_page_selection = None;
                self.pending_address_new_page = false;
                host.suspend(Surface::Sites);
                self.last_error = self
                    .flow_browser
                    .open(&self.address, restore_snapshot)
                    .err();
                self.pending_address_navigation = if self.last_error.is_none() {
                    previous_page
                } else {
                    None
                };
            } else {
                if let Err(error) = normalize_navigation_url(request) {
                    self.pending_navigation = None;
                    self.open_requested = false;
                    self.last_error = Some(error);
                    wakeup.request_repaint();
                    return;
                }
                self.flow_mode = false;
            }
        }
        if !visible {
            self.browser_was_visible = false;
            self.browser.sync(false, None, host, false);
            if let Err(error) = self
                .flow_browser
                .sync(
                    wakeup,
                    window,
                    pixels_per_point,
                    true,
                    false,
                    false,
                    None,
                    false,
                    None,
                    None,
                )
            {
                self.last_error = Some(error);
            }
            return;
        }
        let popup_open = primary_section_popup_open;
        let hide_viewport_for_overlay = self.browser_dock_overlay_open;
        if let Err(error) = self.flow_browser.sync(
            wakeup,
            window,
            pixels_per_point,
            true,
            self.flow_mode,
            self.flow_mode && !popup_open && !hide_viewport_for_overlay,
            rect,
            local_tools_menu_open,
            popup_rect,
            trigger_rect,
        ) {
            self.last_error = Some(error);
        }
        if self.flow_mode {
            self.browser.sync(false, None, host, false);
            if self.last_error != previous_error {
                wakeup.request_repaint();
            }
            return;
        }
        if self.browser.was_opened
            && !host.has_view(Surface::Sites)
            && !self.open_requested
            && self.pending_navigation.is_none()
        {
            self.address = if self.browser.current_url.is_empty() {
                provider(&self.selected_provider)
                    .map(|entry| entry.url.to_owned())
                    .unwrap_or_default()
            } else {
                self.browser.current_url.clone()
            };
            self.address_edited = false;
            self.open_requested = true;
        }
        if let Some(url) = self.pending_navigation.take() {
            let result = if host.has_view(Surface::Sites) {
                self.browser.navigate(&url, host)
            } else if let Some(rect) = rect {
                self.browser.open(window, &url, rect, host)
            } else {
                Err("La zone de la vue intégrée n’a pas pu être calculée.".to_owned())
            };
            match result {
                Ok(()) => {
                    self.address_edited = false;
                    self.last_error = None;
                }
                Err(error) => {
                    self.last_error = Some(error);
                }
            }
        }
        if self.open_requested {
            self.open_requested = false;
            if let Some(rect) = rect {
                let result = if host.has_view(Surface::Sites) {
                    self.browser.navigate(&self.address, host)
                } else {
                    self.browser.open(window, &self.address, rect, host)
                };
                if let Err(error) = result {
                    self.last_error = Some(error);
                } else {
                    self.last_error = None;
                }
            } else {
                self.last_error =
                    Some("La zone de la vue intégrée n’a pas pu être calculée.".to_owned());
            }
        }
        self.browser.sync(
            !hide_viewport_for_overlay,
            rect,
            host,
            hide_viewport_for_overlay,
        );
        if !self.address_edited && !self.browser.current_url.is_empty() {
            self.address = self.browser.current_url.clone();
        }
        if self.last_error != previous_error {
            wakeup.request_repaint();
        }
    }

    #[cfg(not(windows))]
    pub fn sync_browser(
        &mut self,
        _wakeup: &crate::host_window::HostWakeup,
        _window: &dyn wry::raw_window_handle::HasWindowHandle,
        _pixels_per_point: f32,
        _visible: bool,
        _rect: Option<crate::host_window::HostRect>,
        _primary_section_popup_open: bool,
        _host: &mut EmbeddedWebViewHost,
    ) {
    }
}


include!("workspace_routing.rs");
