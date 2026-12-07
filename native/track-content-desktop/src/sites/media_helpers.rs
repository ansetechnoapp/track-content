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
                && candidate
                    .join("native/track-content-desktop/sites-resource-supervisor.mjs")
                    .is_file()
        })
        .ok_or_else(|| {
            format!(
                "Le scheduler partagé ou son superviseur Sites manque près de {}.",
                executable.display()
            )
        })?;
    let node = root.join("runtime/node.exe");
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
        .arg(root.join("native/track-content-desktop/sites-resource-supervisor.mjs"))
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
    favorite_add_form: favorites_panel::AddFormState,
    favorite_add_to_submit: Option<bookmarks::ImportRequest>,
    favorite_add_in_flight: Option<bookmarks::ImportRequest>,
    favorite_folder_ensure_pending: Option<String>,
    favorite_folder_ensure_in_flight: Option<String>,
    address: String,
    address_edited: bool,
    address_focus_requested: bool,
    search_query: String,
    search_media_type: String,
    api_key_input: String,
    open_requested: bool,
    browser_screen_requested: bool,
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
    integrated_browser_errors: Vec<BrowserErrorMessage>,
    dismissed_browser_errors: Vec<BrowserErrorMessage>,
    database_error_message: Option<String>,
    browser_workspace_rail_collapsed: bool,
    #[cfg(windows)]
    browser: EmbeddedBrowser,
    #[cfg(windows)]
    flow_browser: flow_browser::FlowBrowser,
    #[cfg(windows)]
    browser_tab_rail: browser_tab_rail::BrowserTabRail,
    #[cfg(windows)]
    flow_mode: bool,
    #[cfg(windows)]
    browser_was_visible: bool,
    #[cfg(windows)]
    restore_snapshot_requested: bool,
    #[cfg(windows)]
    address_page_id: Option<i32>,
    #[cfg(windows)]
    pending_address_navigation: Option<(i32, String)>,
    #[cfg(windows)]
    pending_address_page_selection: Option<i32>,
    #[cfg(windows)]
    pending_address_new_page: bool,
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
            favorite_add_form: favorites_panel::AddFormState::default(),
            favorite_add_to_submit: None,
            favorite_add_in_flight: None,
            favorite_folder_ensure_pending: None,
            favorite_folder_ensure_in_flight: None,
            address: String::new(),
            address_edited: false,
            address_focus_requested: false,
            search_query: String::new(),
            search_media_type: "videos".to_owned(),
            api_key_input: String::new(),
            open_requested: false,
            browser_screen_requested: false,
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
            integrated_browser_errors: Vec::new(),
            dismissed_browser_errors: Vec::new(),
            database_error_message: None,
            browser_workspace_rail_collapsed: false,
            #[cfg(windows)]
            browser: EmbeddedBrowser::default(),
            #[cfg(windows)]
            flow_browser: flow_browser::FlowBrowser::default(),
            #[cfg(windows)]
            browser_tab_rail: browser_tab_rail::BrowserTabRail::default(),
            #[cfg(windows)]
            flow_mode: false,
            #[cfg(windows)]
            browser_was_visible: false,
            #[cfg(windows)]
            restore_snapshot_requested: false,
            #[cfg(windows)]
            address_page_id: None,
            #[cfg(windows)]
            pending_address_navigation: None,
            #[cfg(windows)]
            pending_address_page_selection: None,
            #[cfg(windows)]
            pending_address_new_page: false,
        }
    }
}

impl Workspace {
    pub(crate) fn browser_workspace_rail_collapsed(&self) -> bool {
        self.browser_workspace_rail_collapsed
    }

    pub(crate) fn toggle_browser_workspace_rail(&mut self) {
        self.browser_workspace_rail_collapsed = !self.browser_workspace_rail_collapsed;
        #[cfg(windows)]
        self.browser_tab_rail.close_workspace_popovers();
    }

    #[cfg(feature = "gui-diagnostics")]
    pub(crate) fn set_browser_workspace_rail_collapsed_for_diagnostic(&mut self) {
        self.browser_workspace_rail_collapsed = true;
    }

    pub fn push_integrated_browser_error_event(
        &mut self,
        source: IntegratedBrowserErrorSource,
        message: impl Into<String>,
    ) -> bool {
        let message = message.into();
        let source = BrowserErrorSource::from(source);
        if self.integrated_browser_errors.iter().any(|existing| {
            existing.source == source
                && existing.message == message
                && existing.persistence == BrowserErrorPersistence::Active
        }) {
            return false;
        }
        let before = self.integrated_browser_errors.len();
        append_browser_error(
            &mut self.integrated_browser_errors,
            source,
            message.clone(),
            &message,
            BrowserErrorPersistence::Event,
        );
        if self.integrated_browser_errors.len() == before {
            return false;
        }
        if self.integrated_browser_errors.len() > 24 {
            while self.integrated_browser_errors.len() > 24 {
                let Some(index) = self
                    .integrated_browser_errors
                    .iter()
                    .position(|entry| entry.persistence == BrowserErrorPersistence::Event)
                else {
                    break;
                };
                self.integrated_browser_errors.remove(index);
            }
        }
        true
    }

    pub fn replace_integrated_browser_error_state(
        &mut self,
        source: IntegratedBrowserErrorSource,
        messages: impl IntoIterator<Item = String>,
    ) -> bool {
        let source = BrowserErrorSource::from(source);
        let previous = self
            .integrated_browser_errors
            .iter()
            .filter(|entry| {
                entry.source == source && entry.persistence == BrowserErrorPersistence::Active
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut current = Vec::new();
        for message in messages {
            append_browser_error(
                &mut current,
                source,
                message.clone(),
                &message,
                BrowserErrorPersistence::Active,
            );
        }
        self.integrated_browser_errors.retain(|entry| {
            entry.source != source || entry.persistence != BrowserErrorPersistence::Active
        });
        for active in &current {
            self.integrated_browser_errors.retain(|entry| {
                !(entry.source == source
                    && entry.persistence == BrowserErrorPersistence::Event
                    && entry.message == active.message)
            });
        }
        self.integrated_browser_errors
            .extend(current.iter().cloned());
        self.prune_dismissed_browser_errors();
        previous != current
    }

    fn dismiss_browser_errors(&mut self, messages: &[BrowserErrorMessage]) {
        for message in messages {
            match message.persistence {
                BrowserErrorPersistence::Event => self
                    .integrated_browser_errors
                    .retain(|entry| entry != message),
                BrowserErrorPersistence::Active => {
                    if !self.dismissed_browser_errors.contains(message) {
                        self.dismissed_browser_errors.push(message.clone());
                    }
                }
            }
        }
        self.prune_dismissed_browser_errors();
    }

    fn browser_error_messages(&self) -> Vec<BrowserErrorMessage> {
        let mut messages = Vec::new();
        if let Some(error) = self.last_error.as_deref() {
            #[cfg(windows)]
            let flow_owned = self
                .flow_browser
                .error_feedback_messages()
                .iter()
                .any(|flow_error| flow_error == error);
            #[cfg(not(windows))]
            let flow_owned = false;
            if !flow_owned {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Navigator,
                    format!("navigator:last-error:{error}"),
                    error,
                    BrowserErrorPersistence::Active,
                );
            }
        }
        for error in &self.integrated_browser_errors {
            append_browser_error(
                &mut messages,
                error.source,
                error.key.clone(),
                &error.message,
                error.persistence,
            );
        }
        let bookmarks = self.bookmarks_sync.snapshot();
        if let Some(error) = bookmarks.last_error.as_deref() {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmarks".to_owned(),
                error,
                BrowserErrorPersistence::Active,
            );
        } else if matches!(bookmarks.state, "stale" | "unavailable") {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmarks".to_owned(),
                "Les favoris du navigateur sont en retard ou indisponibles.",
                BrowserErrorPersistence::Active,
            );
        }

        let migration = self.legacy_bookmarks_migration.summary();
        let migration_state = migration["state"].as_str().unwrap_or("not_started");
        if matches!(migration_state, "running" | "verifying" | "needs_attention")
            && let Some(error) = migration["error"].as_str()
            && !error.trim().is_empty()
        {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmark-migration".to_owned(),
                error,
                BrowserErrorPersistence::Active,
            );
        } else if migration_state == "needs_attention" {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmark-migration".to_owned(),
                "Le transfert des anciens favoris demande une intervention.",
                BrowserErrorPersistence::Active,
            );
        }
        #[cfg(windows)]
        {
            for error in self.flow_browser.error_feedback_messages() {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Flow,
                    format!("flow:{error}"),
                    &error,
                    BrowserErrorPersistence::Active,
                );
            }
            if let Some(error) = self.browser.status_problem.as_deref() {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Navigator,
                    "navigator:browser-status".to_owned(),
                    error,
                    BrowserErrorPersistence::Active,
                );
            }
            if self.browser.automation_suspended {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Navigator,
                    "navigator:automation-suspended".to_owned(),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                    BrowserErrorPersistence::Active,
                );
            }
        }
        messages
    }

    fn prune_dismissed_browser_errors(&mut self) {
        let active = self
            .browser_error_messages()
            .into_iter()
            .filter(|message| message.persistence == BrowserErrorPersistence::Active)
            .collect::<Vec<_>>();
        self.dismissed_browser_errors
            .retain(|dismissed| active.contains(dismissed));
    }

    fn visible_browser_error_messages(&mut self) -> (Vec<BrowserErrorMessage>, bool) {
        let messages = self.browser_error_messages();
        self.dismissed_browser_errors.retain(|dismissed| {
            messages.iter().any(|message| {
                message.persistence == BrowserErrorPersistence::Active && message == dismissed
            })
        });
        let visible = messages
            .into_iter()
            .filter(|message| !self.dismissed_browser_errors.contains(message))
            .collect::<Vec<_>>();
        #[cfg(windows)]
        let show_retry_browser = should_show_browser_retry(
            self.flow_browser.can_retry_open(),
            &self.flow_browser.retry_error_feedback_messages(),
            &visible,
        );
        #[cfg(not(windows))]
        let show_retry_browser = false;
        (visible, show_retry_browser)
    }

    #[cfg(windows)]
    fn retry_browser_after_feedback(&mut self) {
        let flow_errors = self.flow_browser.retry_error_feedback_messages();
        if self
            .last_error
            .as_ref()
            .is_some_and(|error| flow_errors.iter().any(|flow_error| flow_error == error))
        {
            self.last_error = None;
        }
        self.dismissed_browser_errors.retain(|dismissed| {
            dismissed.source != BrowserErrorSource::Flow
                || !flow_errors.iter().any(|error| error == &dismissed.message)
        });
        if self.flow_browser.retry_pending_startup() {
            self.open_requested = false;
            self.restore_snapshot_requested = false;
            return;
        }
        self.request_browser_open();
    }

    /// Shows integrated browser errors in a dismissible footer that also
    /// reserves space below the native CEF child window.
    pub fn browser_error_panel_ui(&mut self, ctx: &egui::Context) {
        let (visible, show_retry_browser) = self.visible_browser_error_messages();
        if visible.is_empty() && !show_retry_browser {
            return;
        }
        let visible_text = visible
            .iter()
            .map(BrowserErrorMessage::display_text)
            .collect::<Vec<_>>();

        let mut dismiss = false;
        #[cfg(windows)]
        let mut retry_browser = false;
        egui::TopBottomPanel::bottom("navigator-error-feedback")
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(255, 244, 230))
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    #[cfg(windows)]
                    if show_retry_browser {
                        retry_browser = ui
                            .add(
                                egui::Button::new("Réessayer")
                                    .fill(egui::Color32::WHITE)
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        egui::Color32::from_rgb(229, 212, 190),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(6)),
                            )
                            .on_hover_text("Réessayer l’ouverture de la page Flow dans Navigateur.")
                            .clicked();
                        ui.add_space(6.0);
                    }
                    if !visible.is_empty() {
                        dismiss = ui
                            .add(
                                egui::Button::new("Fermer")
                                    .fill(egui::Color32::WHITE)
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        egui::Color32::from_rgb(229, 212, 190),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(6)),
                            )
                            .on_hover_text("Fermer les notifications et masquer les erreurs actives jusqu’à leur résolution.")
                            .clicked();
                    }
                    egui::ScrollArea::vertical()
                        .max_height(80.0)
                        .show(ui, |ui| {
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.horizontal(|row| {
                                        let (badge, _) = row.allocate_exact_size(
                                            egui::vec2(20.0, 20.0),
                                            egui::Sense::hover(),
                                        );
                                        row.painter().circle_filled(
                                            badge.center(),
                                            10.0,
                                            egui::Color32::from_rgb(245, 226, 198),
                                        );
                                        row.painter().text(
                                            badge.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "!",
                                            egui::FontId::proportional(12.0),
                                            egui::Color32::from_rgb(165, 106, 42),
                                        );
                                        row.add_space(8.0);
                                        row.vertical(|messages_ui| {
                                            for message in &visible_text {
                                                messages_ui.colored_label(
                                                    egui::Color32::from_rgb(144, 83, 29),
                                                    message,
                                                );
                                            }
                                        });
                                    });
                                },
                            );
                        });
                });
            });
        if dismiss {
            self.dismiss_browser_errors(&visible);
        }
        #[cfg(windows)]
        if retry_browser {
            self.retry_browser_after_feedback();
        }
    }

    fn navigation_controls_enabled(&self) -> bool {
        #[cfg(windows)]
        {
            navigation_controls_enabled(self.flow_browser.navigation_locked())
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    fn request_browser_open(&mut self) {
        #[cfg(windows)]
        {
            if !self.open_requested {
                self.restore_snapshot_requested = false;
            }
        }
        if self.address.trim().is_empty() {
            self.address = BROWSER_HOME_URL.to_owned();
            self.address_edited = false;
            #[cfg(windows)]
            {
                if !self.flow_browser.restore_tabs_enabled() {
                    self.open_home_browser_tab();
                    return;
                }
                self.restore_snapshot_requested = true;
            }
        }
        self.open_requested = true;
    }

    fn open_native_bookmark_manager(&mut self) {
        #[cfg(windows)]
        {
            self.restore_snapshot_requested = false;
        }
        self.address = "chrome://bookmarks/".to_owned();
        self.address_edited = false;
        self.open_requested = true;
        self.last_error = None;
    }

    fn open_home_browser_tab(&mut self) {
        #[cfg(windows)]
        {
            self.restore_snapshot_requested = false;
            self.flow_mode = true;
            self.address = BROWSER_HOME_URL.to_owned();
            self.address_edited = false;
            self.address_focus_requested = true;
            self.address_page_id = self.flow_browser.active_page_id();
            self.pending_address_new_page = true;
            self.pending_address_page_selection = None;
            self.pending_address_navigation = None;
            self.last_error = self.flow_browser.new_page().err();
            if self.last_error.is_some() {
                self.pending_address_new_page = false;
            }
        }
    }

    #[cfg(windows)]
    fn sync_address_from_active_page(
        &mut self,
        pages: &[flow_browser::PageInfo],
        active_page_id: Option<i32>,
    ) {
        let active_url = active_page_id.and_then(|page_id| {
            pages
                .iter()
                .find(|page| page.id == page_id)
                .map(|page| page.url.as_str())
        });
        if let Some((expected_page_id, old_url)) = self.pending_address_navigation.clone() {
            if active_page_id != Some(expected_page_id) {
                self.pending_address_navigation = None;
            } else if active_url.is_none() || active_url == Some(old_url.as_str()) {
                return;
            } else {
                self.pending_address_navigation = None;
            }
        }
        if let Some(expected_page_id) = self.pending_address_page_selection {
            if active_page_id != Some(expected_page_id) {
                return;
            }
            self.pending_address_page_selection = None;
        }
        if self.pending_address_new_page {
            if active_page_id.is_none() || active_page_id == self.address_page_id {
                return;
            }
            self.pending_address_new_page = false;
        }
        if self.address_edited || self.address_focus_requested {
            return;
        }
        let (Some(page_id), Some(url)) = (active_page_id, active_url) else {
            return;
        };
        self.address_page_id = Some(page_id);
        self.address = if url == "about:blank" {
            String::new()
        } else {
            url.to_owned()
        };
    }

    pub fn set_restore_browser_tabs_enabled(&mut self, enabled: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.flow_browser.set_restore_tabs_enabled(enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            Ok(())
        }
    }

    #[cfg(windows)]
    fn browser_navigation_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        compact: bool,
    ) {
        let size = if compact {
            egui::vec2(28.0, 28.0)
        } else {
            egui::vec2(32.0, 32.0)
        };
        for (icon, action, tooltip) in [
            (crate::shell_icons::Icon::Back, "back", "Retour"),
            (crate::shell_icons::Icon::Forward, "forward", "Avancer"),
            (crate::shell_icons::Icon::Refresh, "reload", "Recharger"),
        ] {
            let response = crate::shell_icons::icon_button(
                ui,
                icon,
                false,
                !self.flow_mode || self.flow_browser.navigation_ready(),
                tooltip,
                size,
                None,
            );
            if response.clicked() {
                let result = match (action, self.flow_mode) {
                    ("back", true) => self.flow_browser.navigation("back"),
                    ("forward", true) => self.flow_browser.navigation("forward"),
                    (_, true) => self.flow_browser.navigation("reload"),
                    ("back", false) => self.browser.back(host),
                    ("forward", false) => self.browser.forward(host),
                    (_, false) => self.browser.reload(host),
                };
                if let Err(error) = result {
                    self.last_error = Some(error);
                }
            }
        }
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_flow_toolbar(&mut self) {
        self.flow_browser.prepare_diagnostic_flow_toolbar();
        self.flow_mode = true;
        self.address = "https://flow.google.com/".to_owned();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_browser(&mut self, url: &str) {
        self.flow_browser.prepare_diagnostic_controlled();
        self.address = url.to_owned();
        self.request_browser_open();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_dock_overlay(&mut self) {
        self.browser_tab_rail.prepare_diagnostic_dock_overlay();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_browser_placement(&self) -> Result<Option<Value>, String> {
        self.flow_browser.diagnostic_placement()
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_flow_browser_state(&self) -> Value {
        serde_json::json!({
            "flow": self.flow_browser.diagnostic_state(),
            "last_error": self.last_error
        })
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
                    self.favorite_add_form
                        .finish_submission(&request.url, error);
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
                self.favorite_add_form.folder_ensure_result(error);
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
                    self.favorite_add_form.folder_ensure_result(Some(error));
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
                    self.favorite_add_form
                        .finish_submission(&request.url, Some(error));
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

    fn browser_bookmark_status_ui(
        &mut self,
        ui: &mut egui::Ui,
        move_errors_to_footer: bool,
    ) -> bool {
        let snapshot = self.bookmarks_sync.snapshot();
        let label = match snapshot.state {
            "synchronized" => "État persistant des favoris CEF lu",
            "stale" => "Lecture CEF en retard · dernier état valide conservé",
            "reading" => "Lecture des favoris CEF…",
            _ => "Favoris CEF · profil en attente ou indisponible",
        };
        let needs_attention = matches!(snapshot.state, "stale" | "unavailable");
        let mut has_visible_status = false;
        if needs_attention && (!move_errors_to_footer || snapshot.retry_available) {
            ui.horizontal_wrapped(|ui| {
                if !needs_attention || !move_errors_to_footer {
                    ui.small(label);
                }
                if snapshot.retry_available && ui.small_button("Réessayer").clicked() {
                    self.bookmarks_sync.retry();
                }
            });
            has_visible_status = true;
        }
        if !move_errors_to_footer
            && let Some(error) = snapshot.last_error.as_deref()
            && needs_attention
        {
            ui.small(error);
            has_visible_status = true;
        }
        #[cfg(windows)]
        {
            let migration = self.legacy_bookmarks_migration.summary();
            match migration["state"].as_str().unwrap_or("not_started") {
                "running" | "verifying" => {
                    ui.small(format!(
                        "Transfert initial · {} / {} favoris",
                        migration["transferred"].as_u64().unwrap_or(0),
                        migration["total"].as_u64().unwrap_or(0)
                    ));
                    has_visible_status = true;
                    if !move_errors_to_footer && let Some(error) = migration["error"].as_str() {
                        ui.colored_label(crate::ui_theme::warning(ui), error);
                    }
                }
                "needs_attention" => {
                    if !move_errors_to_footer {
                        let color = crate::ui_theme::warning(ui);
                        ui.colored_label(
                            color,
                            migration["error"]
                                .as_str()
                                .unwrap_or("Transfert en attente d’intervention."),
                        );
                    }
                    if ui.small_button("Reprendre le transfert").clicked() {
                        match self.legacy_bookmarks_migration.retry() {
                            Ok(()) => self.open_native_bookmark_manager(),
                            Err(error) => self.last_error = Some(error),
                        }
                    }
                    has_visible_status = true;
                }
                _ => {}
            }
        }
        has_visible_status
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

    pub fn poll(&mut self, ctx: &egui::Context, project_id: &str) -> Option<String> {
        #[cfg(windows)]
        {
            if let Err(error) = self.flow_browser.poll(ctx, project_id) {
                self.last_error = Some(error);
            }
            clear_recovered_flow_poll_error(
                &mut self.last_error,
                self.flow_browser.take_recovered_project_poll_error(),
            );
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

    pub fn unified_panel_ui(&mut self, ui: &mut egui::Ui, project_id: &str) {
        if project_id.trim().is_empty() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Sélectionne un projet natif avant de rechercher ou d’enregistrer des médias.",
            );
            ui.add_space(6.0);
        }

        self.search_panel(ui, project_id, false);
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        self.favorites_panel(ui);
        ui.add_space(8.0);
        self.tasks_panel(ui, project_id);
    }

    fn favorites_panel(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.bookmarks_sync.snapshot();
        match favorites_panel::show(ui, &snapshot, &mut self.favorite_add_form) {
            Some(favorites_panel::Action::Manage) => {
                self.open_native_bookmark_manager();
                self.favorite_add_form.begin_folder_ensure();
                self.favorite_folder_ensure_pending = Some(format!(
                    "site-content-folder-{}",
                    uuid::Uuid::new_v4().simple()
                ));
                self.favorite_folder_ensure_in_flight = None;
                self.browser_screen_requested = true;
            }
            Some(favorites_panel::Action::Retry) => self.bookmarks_sync.retry(),
            Some(favorites_panel::Action::Open(url)) => match normalize_navigation_url(&url) {
                Ok(url) => {
                    self.address = url.to_string();
                    self.address_edited = false;
                    self.open_requested = true;
                    self.pending_navigation = None;
                    #[cfg(windows)]
                    {
                        self.restore_snapshot_requested = false;
                        self.pending_address_page_selection = None;
                        self.pending_address_new_page = false;
                    }
                    self.last_error = None;
                    self.last_notice =
                        Some("Le site sera ouvert dans le Navigateur intégré.".to_owned());
                    self.browser_screen_requested = true;
                }
                Err(error) => self.last_error = Some(error),
            },
            Some(favorites_panel::Action::Submit { title, url }) => {
                if self.favorite_add_to_submit.is_some() || self.favorite_add_in_flight.is_some() {
                    self.favorite_add_form
                        .validation_error("Un ajout de favori est déjà en cours.".to_owned());
                } else {
                    match bookmarks::ImportRequest::for_site_content(&title, &url) {
                        Ok(request) => {
                            self.favorite_add_form.begin_submission();
                            self.favorite_add_to_submit = Some(request);
                            self.open_native_bookmark_manager();
                            self.browser_screen_requested = true;
                        }
                        Err(error) => self.favorite_add_form.validation_error(error),
                    }
                }
            }
            None => {}
        }
    }

    pub fn take_browser_screen_request(&mut self) -> bool {
        std::mem::take(&mut self.browser_screen_requested)
    }

    pub fn take_sites_screen_request(&mut self) -> bool {
        std::mem::take(&mut self.sites_screen_requested)
    }

    pub fn browser_snapshot(&mut self) -> Value {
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
            let pages = self
                .flow_browser
                .pages()
                .iter()
                .map(|page| serde_json::json!({
                    "id": page.id,
                    "url": page.url,
                    "title": page.title,
                    "sessionId": page.session_id,
                    "subtitle": page.url
                }))
                .collect::<Vec<_>>();
            let flow = self.flow_browser.diagnostic_state();
            serde_json::json!({
                "surface": "navigator",
                "railCollapsed": self.browser_workspace_rail_collapsed,
                "dockOverlayOpen": self.browser_tab_rail.dock_overlay_is_open(),
                "principalView": self.browser_tab_rail.principal_view_is_open(),
                "tabsLocked": self.flow_browser.tab_actions_locked(),
                "activeSessionId": self.flow_browser.active_session_id(),
                "catalogNeedsRetry": self.flow_browser.browser_sessions_need_retry(),
                "catalogBusy": self.flow_browser.browser_sessions_busy(),
                "catalogWriteBlocked": self.flow_browser.browser_sessions_need_retry(),
                "sessions": sessions,
                "pages": pages,
                "activePageId": self.flow_browser.active_page_id(),
                "flow": flow,
                "bookmarks": {
                    "state": "idle",
                    "lastError": null,
                    "retryAvailable": false,
                    "migrationState": "idle",
                    "migrationTransferred": 0,
                    "migrationTotal": 0,
                    "migrationError": null
                },
                "footerErrors": {
                    "messages": self.integrated_browser_errors
                        .iter()
                        .map(|error| serde_json::json!({
                            "source": error.source,
                            "key": error.key,
                            "message": error.message
                        }))
                        .collect::<Vec<_>>(),
                    "showRetryBrowser": self.flow_browser.can_retry_open()
                        || !self.flow_browser.retry_error_feedback_messages().is_empty()
                },
                "pendingSignals": {
                    "openProjectSelector": self.take_project_selection_request(),
                    "openProjectMedia": self.take_project_media_request().map(|(project_id, operation_id)| serde_json::json!({
                        "projectId": project_id,
                        "operationId": operation_id
                    })),
                    "switchToScreen": null
                }
            })
        }
        #[cfg(not(windows))]
        {
            serde_json::json!({
                "surface": "navigator",
                "railCollapsed": false,
                "dockOverlayOpen": false,
                "principalView": true,
                "tabsLocked": false,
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
                "footerErrors": {"messages": [], "showRetryBrowser": false},
                "pendingSignals": {"openProjectSelector": false, "openProjectMedia": null, "switchToScreen": null}
            })
        }
    }

    pub fn execute_browser_ui_command(
        &mut self,
        ctx: &egui::Context,
        command: crate::ui_bridge::browser::BrowserUiCommand,
    ) {
        use crate::ui_bridge::browser::BrowserUiCommand;
        match command {
            BrowserUiCommand::ViewportSync => {}
            BrowserUiCommand::SurfaceSelect(surface) => {
                if surface == "hyperframes_studio" {
                    self.sites_screen_requested = true;
                }
            }
            BrowserUiCommand::RailToggle => self.toggle_browser_workspace_rail(),
            BrowserUiCommand::DockOverlaySet(open) => {
                #[cfg(windows)]
                self.browser_tab_rail.set_dock_overlay_open(open);
            }
            BrowserUiCommand::SessionSelect(view, session_id) => {
                #[cfg(windows)]
                {
                    self.browser_tab_rail.set_principal_view(view == "principal");
                    if view == "session"
                        && let Some(session_id) = session_id
                    {
                        let _ = self.flow_browser.switch_browser_session(&session_id);
                    }
                }
            }
            BrowserUiCommand::SessionCreate(name) => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.create_browser_session(&name, ctx);
                }
            }
            BrowserUiCommand::SessionRename(session_id, name) => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.rename_browser_session(&session_id, &name, ctx);
                }
            }
            BrowserUiCommand::SessionRetryCatalog => {
                #[cfg(windows)]
                self.flow_browser.retry_browser_sessions_catalog();
            }
            BrowserUiCommand::PageCreate => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.new_page();
                }
            }
            BrowserUiCommand::PageActivate(page_id) => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.activate_page(page_id);
                }
            }
            BrowserUiCommand::PageClose(page_id) => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.close_page(page_id);
                }
            }
            BrowserUiCommand::PageOpenInSession(url, session_id) => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.open_page_in_session(&url, &session_id);
                }
            }
            BrowserUiCommand::Nav(action, url) => {
                #[cfg(windows)]
                {
                    if action == "open_bookmarks" {
                        self.open_native_bookmark_manager();
                    } else if action == "open_url"
                        && let Some(url) = url
                    {
                        let _ = self.flow_browser.open(&url, false);
                    } else {
                        let _ = self.flow_browser.navigation(&action);
                    }
                }
            }
            BrowserUiCommand::MediaTogglePicker => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.toggle_media_picker();
                }
            }
            BrowserUiCommand::MediaRetryDownloads => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.retry_downloads();
                }
            }
            BrowserUiCommand::PresentationRetry => {
                #[cfg(windows)]
                if self.flow_browser.can_retry_open() {
                    let _ = self.flow_browser.retry_pending_startup();
                }
            }
            BrowserUiCommand::CloseRetry => {
                #[cfg(windows)]
                {
                    let _ = self.flow_browser.retry_close_transition();
                }
            }
            BrowserUiCommand::ErrorsDismiss => self.integrated_browser_errors.clear(),
            BrowserUiCommand::ErrorsRetry => {
                #[cfg(windows)]
                if self.flow_browser.can_retry_open() {
                    let _ = self.flow_browser.retry_pending_startup();
                }
            }
            _ => {}
        }
    }

    fn browser_panel_header_ui(
        &mut self,
        ui: &mut egui::Ui,
        inline_flow_context: bool,
        flow_context_enabled: bool,
        move_errors_to_footer: bool,
        show_return_to_previous: bool,
    ) -> bool {
        let navigation_enabled = self.navigation_controls_enabled();
        let mut return_to_previous = false;
        let return_action_width = if show_return_to_previous {
            BROWSER_RETURN_BUTTON_WIDTH
                + ui.spacing().item_spacing.x
                + BROWSER_RETURN_BUTTON_RIGHT_PADDING
        } else {
            0.0
        };
        let action_width = (if inline_flow_context {
            BROWSER_HEADER_ACTIONS_WITH_FLOW_WIDTH
        } else {
            216.0
        }) + return_action_width;
        let inline_actions = ui.available_width() >= action_width + 224.0;
        ui.horizontal(|ui| {
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
            ui.painter().rect_filled(
                icon_rect,
                egui::CornerRadius::same(9),
                crate::ui_theme::accent(ui),
            );
            crate::shell_icons::paint(
                ui.painter(),
                icon_rect.shrink(9.0),
                crate::shell_icons::Icon::Sites,
                crate::ui_theme::accent_text(ui),
            );
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("SOURCES · NAVIGATION")
                        .size(9.0)
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.heading("Navigateur intégré");
            });
            if inline_actions {
                if inline_flow_context {
                    ui.add_space(BROWSER_RETURN_BUTTON_RIGHT_PADDING);
                    let context_width = (ui.available_width() - action_width - 24.0).max(0.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(context_width, 36.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |context| {
                            #[cfg(windows)]
                            context.add_enabled_ui(flow_context_enabled, |context| {
                                self.flow_browser.browser_panel_project_context_ui(
                                    context,
                                    !move_errors_to_footer,
                                )
                            });
                            #[cfg(not(windows))]
                            let _ = (context, flow_context_enabled);
                        },
                    );
                    ui.add_space(12.0);
                } else {
                    ui.add_space((ui.available_width() - action_width).max(0.0));
                }
                return_to_previous |= self.browser_header_actions_ui(
                    ui,
                    navigation_enabled,
                    true,
                    inline_flow_context,
                    flow_context_enabled,
                    show_return_to_previous,
                );
            }
        });
        if !inline_actions {
            ui.horizontal(|ui| {
                return_to_previous |= self.browser_header_actions_ui(
                    ui,
                    navigation_enabled,
                    false,
                    false,
                    flow_context_enabled,
                    show_return_to_previous,
                )
            });
        }
        return_to_previous
    }

    fn browser_header_actions_ui(
        &mut self,
        ui: &mut egui::Ui,
        navigation_enabled: bool,
        right_aligned: bool,
        inline_flow_context: bool,
        flow_context_enabled: bool,
        show_return_to_previous: bool,
    ) -> bool {
        #[cfg(not(windows))]
        let _ = (inline_flow_context, flow_context_enabled);
        let right_aligned = right_aligned || show_return_to_previous;
        let mut return_requested = false;
        let mut actions = |ui: &mut egui::Ui| {
            if right_aligned {
                if show_return_to_previous {
                    // In the right-to-left row, this spacer creates the 12px
                    // outer inset before the return button.
                    ui.add_space(12.0);
                    if crate::shell_icons::icon_button(
                        ui,
                        crate::shell_icons::Icon::Browser,
                        true,
                        true,
                        "Revenir à l’écran précédent",
                        egui::vec2(BROWSER_RETURN_BUTTON_WIDTH, BROWSER_RETURN_BUTTON_HEIGHT),
                        None,
                    )
                    .clicked()
                    {
                        return_requested = true;
                    }
                }
                self.browser_favorites_button(ui, navigation_enabled);
                #[cfg(windows)]
                if inline_flow_context {
                    ui.add_space(8.0);
                    ui.add_enabled_ui(flow_context_enabled, |ui| {
                        self.flow_browser.media_toolbar_buttons_rtl_ui(ui)
                    });
                }
            } else {
                #[cfg(windows)]
                if inline_flow_context {
                    ui.add_enabled_ui(flow_context_enabled, |ui| {
                        self.flow_browser.media_toolbar_buttons_ui(ui)
                    });
                    ui.add_space(8.0);
                }
                self.browser_favorites_button(ui, navigation_enabled);
            }
        };
        if right_aligned {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
        } else {
            actions(ui);
        }
        return_requested
    }

    fn browser_favorites_button(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let response = crate::shell_icons::text_icon_button(
            ui,
            crate::shell_icons::Icon::Bookmark,
            "Favoris",
            false,
            enabled,
            "Ouvrir les favoris gérés par le navigateur",
            egui::vec2(112.0, 34.0),
            ui.visuals().widgets.inactive.bg_fill,
            ui.visuals().widgets.noninteractive.bg_stroke,
            None,
        );
        if response.clicked() {
            self.open_native_bookmark_manager();
        }
    }

    /// Renders the browser header, responsive controls, page rail and CEF surface.
    pub fn compact_browser_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
    ) -> Option<egui::Rect> {
        self.compact_browser_ui_impl(ui, host, reserve_resize_grip, false, false)
            .0
    }

    pub fn navigator_browser_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
        active_surface: BrowserSurface,
    ) -> (Option<egui::Rect>, bool, Option<BrowserSurface>) {
        #[cfg(windows)]
        {
            let _ = reserve_resize_grip;
            self.navigator_browser_screen_ui(ui, host, active_surface)
        }
        #[cfg(not(windows))]
        {
            let (browser_rect, return_to_previous) =
                self.compact_browser_ui_impl(ui, host, reserve_resize_grip, true, true);
            (browser_rect, return_to_previous, None)
        }
    }

    #[cfg(windows)]
    fn navigator_browser_screen_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        active_surface: BrowserSurface,
    ) -> (Option<egui::Rect>, bool, Option<BrowserSurface>) {
        self.navigator_browser_layout_ui(ui, host, true, None, false, active_surface)
    }

    #[cfg(windows)]
    fn navigator_browser_dock_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
    ) -> Option<egui::Rect> {
        self.navigator_browser_layout_ui(
            ui,
            host,
            false,
            reserve_resize_grip,
            true,
            BrowserSurface::Navigator,
        )
        .0
    }

    #[cfg(windows)]
    fn navigator_browser_layout_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        show_return_to_previous: bool,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
        show_dock_error_footer: bool,
        active_surface: BrowserSurface,
    ) -> (Option<egui::Rect>, bool, Option<BrowserSurface>) {
        self.ensure_browser_home_on_entry();
        configure_navigator_visuals(ui);

        let navigation_enabled = self.navigation_controls_enabled();
        let native_navigation = self.flow_mode && self.flow_browser.native_navigation_ready();
        let flow_context_enabled = self.flow_mode && (!native_navigation || navigation_enabled);
        if native_navigation && self.address_focus_requested && !self.pending_address_new_page {
            if let Err(error) = self.flow_browser.focus_native_address() {
                self.last_error = Some(error);
            }
            self.address_focus_requested = false;
            self.address_edited = false;
        }
        let full_bounds = ui.max_rect();
        let (dock_errors, show_retry_browser) = if show_dock_error_footer {
            self.visible_browser_error_messages()
        } else {
            (Vec::new(), false)
        };
        let dock_error_text = dock_errors
            .iter()
            .map(BrowserErrorMessage::display_text)
            .collect::<Vec<_>>();
        let footer_height = if show_dock_error_footer {
            navigator_error_feedback::footer_height(
                full_bounds.width(),
                &dock_error_text,
                show_retry_browser,
            )
        } else {
            0.0
        };
        let bounds = egui::Rect::from_min_max(
            full_bounds.min,
            egui::pos2(
                full_bounds.right(),
                (full_bounds.bottom() - footer_height).max(full_bounds.top()),
            ),
        );
        let _screen_response = ui.allocate_response(full_bounds.size(), egui::Sense::hover());

        let pages = self.flow_browser.pages().to_vec();
        let active_page_id = self.flow_browser.active_page_id();
        self.sync_address_from_active_page(&pages, active_page_id);
        let tabs_locked = self.flow_browser.tab_actions_locked();
        let sessions = self.flow_browser.sessions().to_vec();
        let active_session_id = self.flow_browser.active_session_id().map(str::to_owned);
        let catalog_needs_retry = self.flow_browser.browser_sessions_need_retry();
        let catalog_busy = self.flow_browser.browser_sessions_busy();
        let browser_workspace_rail_collapsed = self.browser_workspace_rail_collapsed;
        let (main_rect, actions) = if show_dock_error_footer {
            self.browser_tab_rail.show_navigator_dock(
                ui,
                bounds,
                &pages,
                active_page_id,
                &sessions,
                active_session_id.as_deref(),
                catalog_needs_retry,
                catalog_busy,
                tabs_locked,
            )
        } else {
            self.browser_tab_rail.show_navigator(
                ui,
                bounds,
                &pages,
                active_page_id,
                &sessions,
                active_session_id.as_deref(),
                catalog_needs_retry,
                catalog_busy,
                tabs_locked,
                active_surface,
                browser_workspace_rail_collapsed,
            )
        };
        let selected_surface = actions.select_surface;
        if actions.toggle_workspace_rail {
            self.toggle_browser_workspace_rail();
        }
        self.apply_browser_tab_actions(actions, &pages, active_page_id, ui.ctx());
        if let Some(result) = self.flow_browser.take_catalog_action_result() {
            match result {
                Ok(result) => {
                    self.browser_tab_rail.finish_session_edit();
                    if result.kind == "create"
                        && let Err(error) =
                            self.flow_browser.switch_browser_session(&result.session_id)
                        {
                            self.last_error = Some(error);
                        }
                }
                Err(error) => self.last_error = Some(error),
            }
        }

        let stacked_toolbar = main_rect.width() - 40.0 < BROWSER_FLOW_TOOLBAR_STACK_BREAKPOINT;
        let header_height = if stacked_toolbar {
            BROWSER_FLOW_TOOLBAR_STACKED_HEIGHT
        } else {
            BROWSER_FLOW_TOOLBAR_SINGLE_ROW_HEIGHT
        };
        let header_rect = egui::Rect::from_min_max(
            main_rect.left_top(),
            egui::pos2(
                main_rect.right(),
                (main_rect.top() + header_height).min(main_rect.bottom()),
            ),
        );
        let body_rect = egui::Rect::from_min_max(
            egui::pos2(main_rect.left(), header_rect.bottom()),
            main_rect.right_bottom(),
        );
        let painter = ui.painter_at(main_rect);
        painter.rect_filled(main_rect, egui::CornerRadius::ZERO, NAVIGATOR_STONE);
        ui.painter_at(header_rect).rect_filled(
            header_rect,
            egui::CornerRadius::ZERO,
            NAVIGATOR_PLUM,
        );

        let mut header = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header_rect.shrink2(egui::vec2(20.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        header.set_clip_rect(header_rect);
        header.spacing_mut().item_spacing = egui::Vec2::ZERO;
        configure_navigator_toolbar_visuals(&mut header);
        let return_to_previous = self.navigator_toolbar_ui(
            &mut header,
            navigation_enabled,
            flow_context_enabled,
            show_return_to_previous,
            stacked_toolbar,
        );

        let mut transient = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect.shrink2(egui::vec2(12.0, 0.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        transient.set_clip_rect(body_rect);
        let mut has_transient_content = self.browser_bookmark_status_ui(&mut transient, true);
        if self.flow_mode {
            has_transient_content |= self
                .flow_browser
                .browser_panel_status_ui(&mut transient, true);
        } else {
            if !self.browser.status.trim().is_empty() {
                transient.small(&self.browser.status);
                has_transient_content = true;
            }
            if self.browser.automation_suspended {
                transient.colored_label(
                    crate::ui_theme::warning(&transient),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                );
                has_transient_content = true;
            }
        }
        if !native_navigation {
            transient.add_space(4.0);
            transient.horizontal_wrapped(|row| {
                row.add_enabled_ui(!self.flow_mode || navigation_enabled, |row| {
                    self.browser_navigation_ui(row, host, true)
                });
            });
            has_transient_content = true;
        }
        let transient_bottom = if has_transient_content {
            transient.min_rect().bottom().max(body_rect.top())
        } else {
            body_rect.top()
        };
        let frame_top = transient_bottom.max(body_rect.top()).min(bounds.bottom());
        let frame_rect = egui::Rect::from_min_max(
            egui::pos2(main_rect.left(), frame_top),
            egui::pos2(main_rect.right(), bounds.bottom()),
        );
        let frame_painter = ui.painter_at(frame_rect);
        if self.flow_mode {
            self.flow_browser.browser_presentation_ui(ui, frame_rect);
        } else {
            frame_painter.rect_filled(frame_rect, egui::CornerRadius::ZERO, egui::Color32::WHITE);
        }
        let browser_rect = frame_rect;
        if !self.flow_mode && !self.flow_browser.has_page_view() {
            browser_empty_state_ui(ui, browser_rect);
        }
        let browser_rect = if let Some(dock) = reserve_resize_grip {
            let inset = ui.style().interaction.resize_grab_radius_side + 2.0;
            reserve_browser_resize_grip(browser_rect, dock, inset)
        } else {
            browser_rect
        };
        if footer_height > 0.0 {
            let footer_rect = egui::Rect::from_min_max(
                egui::pos2(full_bounds.left(), bounds.bottom()),
                full_bounds.right_bottom(),
            );
            let (dismiss, retry) = navigator_error_feedback::show(
                ui,
                footer_rect,
                &dock_error_text,
                show_retry_browser,
            );
            if dismiss {
                self.dismiss_browser_errors(&dock_errors);
            }
            if retry {
                self.retry_browser_after_feedback();
            }
        }
        (Some(browser_rect), return_to_previous, selected_surface)
    }

    #[cfg(windows)]
    fn navigator_toolbar_ui(
        &mut self,
        ui: &mut egui::Ui,
        navigation_enabled: bool,
        flow_context_enabled: bool,
        show_return_to_previous: bool,
        stacked_toolbar: bool,
    ) -> bool {
        let draw_flow_pill = |pill: &mut egui::Ui| {
            let (flow_rect, _) =
                pill.allocate_exact_size(egui::vec2(66.0, 32.0), egui::Sense::hover());
            pill.painter()
                .rect_filled(flow_rect, egui::CornerRadius::same(8), NAVIGATOR_PLUM_PILL);
            pill.painter().rect_stroke(
                flow_rect,
                egui::CornerRadius::same(8),
                egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE),
                egui::StrokeKind::Inside,
            );
            pill.painter().circle_filled(
                egui::pos2(flow_rect.left() + 14.0, flow_rect.center().y),
                4.0,
                egui::Color32::from_rgb(99, 196, 141),
            );
            pill.painter().text(
                egui::pos2(flow_rect.left() + 25.0, flow_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "FLOW",
                egui::FontId::proportional(9.0),
                egui::Color32::from_rgb(247, 242, 248),
            );
        };

        if stacked_toolbar {
            ui.vertical(|header| {
                header.add_space(8.0);
                header.horizontal(|row| {
                    draw_flow_pill(row);
                    row.add_space(24.0);
                    let target_width = row.available_width().min(280.0);
                    self.navigator_toolbar_project_target_ui(row, target_width);
                });
                header.add_space(4.0);
                let actions_width = header.available_width();
                header
                    .allocate_ui_with_layout(
                        egui::vec2(actions_width, 32.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |actions| {
                            self.navigator_toolbar_actions_ui(
                                actions,
                                navigation_enabled,
                                flow_context_enabled,
                                show_return_to_previous,
                            )
                        },
                    )
                    .inner
            })
            .inner
        } else {
            ui.horizontal(|row| {
                draw_flow_pill(row);
                row.add_space(24.0);
                let target_width = (row.available_width()
                    - BROWSER_FLOW_TOOLBAR_ACTIONS_WIDTH
                    - BROWSER_FLOW_TOOLBAR_ACTIONS_GAP)
                    .clamp(160.0, 280.0);
                self.navigator_toolbar_project_target_ui(row, target_width);
                row.add_space(BROWSER_FLOW_TOOLBAR_ACTIONS_GAP);
                row.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |actions| {
                        self.navigator_toolbar_actions_ui(
                            actions,
                            navigation_enabled,
                            flow_context_enabled,
                            show_return_to_previous,
                        )
                    },
                )
                .inner
            })
            .inner
        }
    }

    #[cfg(windows)]
    fn navigator_toolbar_project_target_ui(&mut self, ui: &mut egui::Ui, target_width: f32) {
        ui.allocate_ui_with_layout(
            egui::vec2(target_width, 42.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |target| {
                target.set_clip_rect(target.max_rect());
                target.visuals_mut().override_text_color =
                    Some(egui::Color32::from_rgb(247, 242, 248));
                self.flow_browser.browser_screen_project_target_ui(target);
            },
        );
    }

    #[cfg(windows)]
    fn navigator_toolbar_actions_ui(
        &mut self,
        actions: &mut egui::Ui,
        navigation_enabled: bool,
        flow_context_enabled: bool,
        show_return_to_previous: bool,
    ) -> bool {
        let mut return_to_previous = false;
        let dock_overlay_open =
            !show_return_to_previous && self.browser_tab_rail.dock_overlay_is_open();
        if show_return_to_previous {
            let return_button = actions.add(
                egui::Button::new("")
                    .min_size(egui::vec2(32.0, 32.0))
                    .fill(NAVIGATOR_PLUM)
                    .stroke(egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE))
                    .corner_radius(egui::CornerRadius::same(7)),
            );
            crate::shell_icons::paint(
                actions.painter(),
                return_button.rect.shrink(8.0),
                crate::shell_icons::Icon::Back,
                egui::Color32::from_rgb(245, 237, 247),
            );
            return_to_previous = return_button
                .on_hover_text("Revenir à l’écran précédent")
                .clicked();
            actions.add_space(12.0);
        } else {
            let sessions_and_tabs = crate::shell_icons::toolbar_icon_button(
                actions,
                crate::shell_icons::Icon::Navigation,
                true,
                "Sessions et onglets",
                if dock_overlay_open {
                    "Fermer les sessions et onglets"
                } else {
                    "Afficher les sessions et onglets"
                },
                egui::vec2(32.0, 32.0),
                if dock_overlay_open {
                    egui::Color32::WHITE
                } else {
                    NAVIGATOR_PLUM
                },
                egui::Stroke::new(
                    1.0,
                    if dock_overlay_open {
                        egui::Color32::from_rgb(229, 223, 231)
                    } else {
                        NAVIGATOR_PLUM_EDGE
                    },
                ),
                if dock_overlay_open {
                    NAVIGATOR_PLUM
                } else {
                    egui::Color32::from_rgb(245, 237, 247)
                },
            );
            if sessions_and_tabs.clicked() {
                self.browser_tab_rail.toggle_dock_overlay();
            }
            actions.add_space(12.0);
        }
        let favorites = crate::shell_icons::toolbar_icon_button(
            actions,
            crate::shell_icons::Icon::Bookmark,
            navigation_enabled,
            "Favoris",
            "Ouvrir les favoris gérés par le navigateur",
            egui::vec2(32.0, 32.0),
            egui::Color32::WHITE,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(229, 223, 231)),
            if navigation_enabled {
                NAVIGATOR_PLUM
            } else {
                NAVIGATOR_MUTED
            },
        );
        if favorites.clicked() {
            self.open_native_bookmark_manager();
        }
        actions.add_space(12.0);
        actions.spacing_mut().item_spacing.x = 12.0;
        actions.add_enabled_ui(flow_context_enabled, |actions| {
            self.flow_browser
                .browser_screen_media_toolbar_rtl_ui(actions)
        });
        return_to_previous
    }

    fn compact_browser_ui_impl(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
        move_errors_to_footer: bool,
        show_return_to_previous: bool,
    ) -> (Option<egui::Rect>, bool) {
        #[cfg(windows)]
        if !move_errors_to_footer && !show_return_to_previous {
            return (
                self.navigator_browser_dock_ui(ui, host, reserve_resize_grip),
                false,
            );
        }
        #[cfg(windows)]
        self.ensure_browser_home_on_entry();
        let navigation_enabled = self.navigation_controls_enabled();
        #[cfg(windows)]
        let native_navigation = self.flow_mode && self.flow_browser.native_navigation_ready();
        #[cfg(not(windows))]
        let native_navigation = false;
        #[cfg(windows)]
        let inline_flow_context =
            self.flow_mode && ui.available_width() >= BROWSER_FLOW_CONTEXT_INLINE_WIDTH;
        #[cfg(not(windows))]
        let inline_flow_context = false;
        #[cfg(windows)]
        let flow_context_enabled = self.flow_mode && (!native_navigation || navigation_enabled);
        #[cfg(not(windows))]
        let flow_context_enabled = true;
        let return_to_previous = self.browser_panel_header_ui(
            ui,
            inline_flow_context,
            flow_context_enabled,
            move_errors_to_footer,
            show_return_to_previous,
        );
        #[cfg(windows)]
        if !native_navigation {
            ui.add_enabled_ui(!self.flow_mode || navigation_enabled, |ui| {
                ui.horizontal_wrapped(|ui| self.browser_navigation_ui(ui, host, true));
            });
        }
        if native_navigation {
            #[cfg(windows)]
            {
                if self.address_focus_requested && !self.pending_address_new_page {
                    if let Err(error) = self.flow_browser.focus_native_address() {
                        self.last_error = Some(error);
                    }
                    self.address_focus_requested = false;
                    self.address_edited = false;
                }
            }
        }
        self.browser_bookmark_status_ui(ui, move_errors_to_footer);
        #[cfg(windows)]
        if self.flow_mode {
            if !inline_flow_context {
                if native_navigation {
                    ui.add_enabled_ui(navigation_enabled, |ui| {
                        self.flow_browser
                            .browser_panel_controls_ui(ui, !move_errors_to_footer)
                    });
                } else {
                    self.flow_browser
                        .browser_panel_controls_ui(ui, !move_errors_to_footer);
                }
            }
            self.flow_browser
                .browser_panel_status_ui(ui, move_errors_to_footer);
        } else if !move_errors_to_footer {
            ui.small(&self.browser.status);
            if self.browser.automation_suspended {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                );
            }
        }
        if !move_errors_to_footer && let Some(error) = self.last_error.as_deref() {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        ui.add_space(6.0);

        let available = ui.available_size_before_wrap().max(egui::Vec2::ZERO);
        let response = ui.allocate_response(available, egui::Sense::hover());
        #[cfg(windows)]
        let viewport_rect = {
            let pages = self.flow_browser.pages().to_vec();
            let active_page_id = self.flow_browser.active_page_id();
            self.sync_address_from_active_page(&pages, active_page_id);
            let tabs_locked = self.flow_browser.tab_actions_locked();
            let sessions = self.flow_browser.sessions().to_vec();
            let active_session_id = self.flow_browser.active_session_id().map(str::to_owned);
            let catalog_needs_retry = self.flow_browser.browser_sessions_need_retry();
            let catalog_busy = self.flow_browser.browser_sessions_busy();
            let (rail_viewport_rect, actions) = self.browser_tab_rail.show(
                ui,
                response.rect,
                &pages,
                active_page_id,
                &sessions,
                active_session_id.as_deref(),
                catalog_needs_retry,
                catalog_busy,
                tabs_locked,
            );
            self.apply_browser_tab_actions(actions, &pages, active_page_id, ui.ctx());
            if let Some(result) = self.flow_browser.take_catalog_action_result() {
                match result {
                    Ok(result) => {
                        self.browser_tab_rail.finish_session_edit();
                        if result.kind == "create"
                            && let Err(error) =
                                self.flow_browser.switch_browser_session(&result.session_id)
                            {
                                self.last_error = Some(error);
                            }
                    }
                    Err(error) => self.last_error = Some(error),
                }
            }
            let painter = ui.painter_at(rail_viewport_rect);
            painter.rect_filled(rail_viewport_rect, 0.0, ui.visuals().faint_bg_color);
            painter.rect_stroke(
                rail_viewport_rect,
                0.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
            if !self.flow_browser.has_page_view() {
                browser_empty_state_ui(ui, rail_viewport_rect);
            }
            rail_viewport_rect
        };
        #[cfg(not(windows))]
        let viewport_rect = {
            let (_, _, viewport_rect) = browser_tabs_layout(response.rect);
            let painter = ui.painter_at(viewport_rect);
            painter.rect_filled(viewport_rect, 0.0, ui.visuals().faint_bg_color);
            painter.rect_stroke(
                viewport_rect,
                0.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
            painter.text(
                viewport_rect.center(),
                egui::Align2::CENTER_CENTER,
                "La vue WebView2 est disponible dans la cible Windows.",
                egui::FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
            viewport_rect
        };
        #[cfg(windows)]
        {
            // The CEF child HWND receives native pointer input above egui.
            // Keep the SidePanel's drag target clear when this browser is docked.
            let mut browser_rect = viewport_rect;
            if let Some(dock) = reserve_resize_grip {
                let inset = ui.style().interaction.resize_grab_radius_side + 2.0;
                browser_rect = reserve_browser_resize_grip(browser_rect, dock, inset);
            }
            (Some(browser_rect), return_to_previous)
        }
        #[cfg(not(windows))]
        {
            (None, return_to_previous)
        }
    }

    #[cfg(windows)]
    fn apply_browser_tab_actions(
        &mut self,
        actions: browser_tab_rail::Actions,
        pages: &[flow_browser::PageInfo],
        active_page_id: Option<i32>,
        ctx: &egui::Context,
    ) {
        let close_dock_overlay = actions.cancel_session_edit
            || actions.retry_catalog
            || actions.select_session.is_some()
            || actions.create_session_name.is_some()
            || actions.rename_session.is_some()
            || actions.open_page_in_session.is_some()
            || actions.create_page
            || actions.activate_page.is_some()
            || actions.close_page.is_some();
        if actions.retry_catalog {
            self.flow_browser.retry_browser_sessions_catalog();
        }
        if actions.select_session.is_some()
            || actions.create_session_name.is_some()
            || actions.rename_session.is_some()
            || actions.open_page_in_session.is_some()
        {
            self.flow_mode = true;
        }
        if let Some(session_id) = actions.select_session
            && let Err(error) = self.flow_browser.switch_browser_session(&session_id) {
                self.last_error = Some(error);
            }
        if let Some(name) = actions.create_session_name
            && let Err(error) = self.flow_browser.create_browser_session(&name, ctx) {
                self.last_error = Some(error);
            }
        if let Some((session_id, name)) = actions.rename_session
            && let Err(error) = self
                .flow_browser
                .rename_browser_session(&session_id, &name, ctx)
            {
                self.last_error = Some(error);
            }
        if let Some((url, session_id)) = actions.open_page_in_session
            && let Err(error) = self.flow_browser.open_page_in_session(&url, &session_id) {
                self.last_error = Some(error);
            }
        if actions.create_page {
            self.flow_mode = true;
            self.address.clear();
            self.address_edited = false;
            self.address_focus_requested = true;
            self.address_page_id = active_page_id;
            self.pending_address_new_page = true;
            self.pending_address_page_selection = None;
            self.pending_address_navigation = None;
            if let Err(error) = self.flow_browser.new_page() {
                self.pending_address_new_page = false;
                self.last_error = Some(error);
            }
        }
        if let Some(page_id) = actions.activate_page {
            self.flow_mode = true;
            if let Some(page) = pages.iter().find(|page| page.id == page_id) {
                self.address = if page.url == "about:blank" {
                    String::new()
                } else {
                    page.url.clone()
                };
                self.address_edited = false;
            }
            // A restarted CEF process assigns new IDs. Only wait for this ID
            // when switching an existing live view, not when reopening its URL.
            self.pending_address_page_selection =
                self.flow_browser.has_page_view().then_some(page_id);
            self.pending_address_new_page = false;
            self.pending_address_navigation = None;
            self.last_error = self.flow_browser.activate_page(page_id).err();
            if self.last_error.is_some() {
                self.pending_address_page_selection = None;
            }
        }
        if let Some(page_id) = actions.close_page {
            self.flow_mode = true;
            if active_page_id == Some(page_id) {
                self.address_edited = false;
            }
            if let Err(error) = self.flow_browser.close_page(page_id) {
                self.last_error = Some(error);
            }
        }
        if close_dock_overlay {
            self.browser_tab_rail.close_dock_overlay();
        }
    }

    fn search_panel(&mut self, ui: &mut egui::Ui, project_id: &str, horizontal_band: bool) {
        if horizontal_band && self.selected_provider == "meta-ai" {
            let mut selected_provider = self.selected_provider.clone();
            ui.columns(3, |columns| {
                columns[0].vertical(|intro| {
                    intro.heading("Recherche de médias");
                    intro.label(
                        "Trouve des vidéos ou des images avec le fournisseur sélectionné.",
                    );
                });
                columns[1].vertical(|provider_ui| {
                    provider_ui.label("Fournisseur d’agent");
                    egui::ComboBox::from_id_salt("sites-agent-provider")
                        .selected_text(
                            provider(&selected_provider)
                                .map(|item| item.title)
                                .unwrap_or("Choisir"),
                        )
                        .show_ui(provider_ui, |ui| {
                            for item in PROVIDERS {
                                ui.selectable_value(
                                    &mut selected_provider,
                                    item.id.to_owned(),
                                    item.title,
                                );
                            }
                        });
                    provider_ui.small(
                        "La navigation et la gestion des favoris sont dans le panneau droit, onglet Navigateur.",
                    );
                });
                columns[2].label(
                    "Connecte-toi dans le Navigateur du panneau droit. L’envoi de prompts et la récupération des originaux restent désactivés jusqu’à la validation du parcours connecté.",
                );
            });
            if selected_provider != self.selected_provider {
                self.selected_provider = selected_provider;
                self.api_key_input.clear();
            }
            if let Some(error) = &self.last_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(error) = &self.database_error_message
                && self.last_error.as_deref() != Some(error.as_str()) {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            if let Some(notice) = &self.last_notice {
                ui.small(notice);
            }
            ui.separator();
            return;
        }

        ui.heading("Recherche de médias");
        ui.label("Trouve des vidéos ou des images avec le fournisseur sélectionné.");
        let mut selected_provider = self.selected_provider.clone();
        ui.horizontal(|ui| {
            ui.label("Fournisseur d’agent");
            egui::ComboBox::from_id_salt("sites-agent-provider")
                .selected_text(
                    provider(&selected_provider)
                        .map(|item| item.title)
                        .unwrap_or("Choisir"),
                )
                .show_ui(ui, |ui| {
                    for item in PROVIDERS {
                        ui.selectable_value(&mut selected_provider, item.id.to_owned(), item.title);
                    }
                });
        });
        if selected_provider != self.selected_provider {
            self.selected_provider = selected_provider;
            self.api_key_input.clear();
        }
        ui.small("La navigation et la gestion des favoris sont dans le panneau droit, onglet Navigateur.");
        match self.selected_provider.as_str() {
            "pexels" | "pixabay" => {
                let key_status = api_key_saved(&self.selected_provider)
                    .map(|saved| {
                        if saved {
                            "clé enregistrée dans Windows"
                        } else {
                            "clé API absente"
                        }
                    })
                    .unwrap_or("Gestionnaire Windows indisponible");
                ui.small(key_status);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true).hint_text("clé API").desired_width((ui.available_width() - 100.0).max(80.0)));
                    if ui.button("Enregistrer").clicked() {
                        match save_api_key(&self.selected_provider, &self.api_key_input) {
                            Ok(()) => { self.api_key_input.clear(); self.last_notice = Some("Clé stockée dans le Gestionnaire d’informations d’identification Windows.".to_owned()); self.last_error = None; }
                            Err(error) => self.last_error = Some(error),
                        }
                    }
                });
                if ui.small_button("Supprimer la clé enregistrée").clicked() {
                    match delete_api_key(&self.selected_provider) {
                        Ok(()) => {
                            self.last_notice =
                                Some("Clé API supprimée du Gestionnaire Windows.".to_owned())
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
                ui.separator();
                ui.label("Recherche média par API officielle");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("sites-media-type")
                        .selected_text(if self.search_media_type == "photos" {
                            "Images"
                        } else {
                            "Vidéos"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.search_media_type,
                                "videos".to_owned(),
                                "Vidéos",
                            );
                            ui.selectable_value(
                                &mut self.search_media_type,
                                "photos".to_owned(),
                                "Images",
                            );
                        });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("termes de recherche")
                        .desired_width(ui.available_width()),
                );
                if ui
                    .add_enabled(
                        !project_id.is_empty() && !self.search_query.trim().is_empty(),
                        egui::Button::new("Rechercher via l’API"),
                    )
                    .clicked()
                {
                    let request = SiteRequest {
                        schema_version: 1,
                        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
                        project_id: project_id.to_owned(),
                        provider: self.selected_provider.clone(),
                        action: "media.search".to_owned(),
                        params: json!({"media_type":self.search_media_type,"query":self.search_query,"per_page":20}),
                    };
                    match submit_request(request) {
                        Ok(result) if result["cache_hit"] == true => {
                            self.last_notice = Some(format!(
                                "Résultats récents réutilisés ({}) sans nouvel appel API.",
                                result["cached_from_request_id"].as_str().unwrap_or("cache")
                            ));
                            self.last_error = None;
                        }
                        Ok(_) => {
                            self.last_notice = Some(
                                "Recherche mise en file; le scheduler partagé la lancera."
                                    .to_owned(),
                            );
                            self.last_error = None;
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
            }
            "meta-ai" => {
                ui.label("Connecte-toi dans le Navigateur du panneau droit. L’envoi de prompts et la récupération des originaux restent désactivés jusqu’à la validation du parcours connecté.");
            }
            "google-flow" => {
                ui.label("Ouvre le favori Google Flow dans le Navigateur du panneau droit. La génération par agent reste désactivée jusqu’à validation du projet, du quota gratuit et du téléchargement MP4.");
            }
            "google-vids" => {
                ui.label("Connecte-toi à Google Vids dans le Navigateur du panneau droit. La préparation et l’export par l’agent restent à valider avant activation.");
            }
            _ => {}
        }
        if let Some(error) = &self.last_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(error) = &self.database_error_message
            && self.last_error.as_deref() != Some(error.as_str()) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        if let Some(notice) = &self.last_notice {
            ui.small(notice);
        }
        ui.separator();
    }

    fn tasks_panel(&mut self, ui: &mut egui::Ui, project_id: &str) {
        ui.horizontal(|ui| {
            ui.label("Tâches");
            if self.worker.is_some() {
                ui.spinner();
            }
        });
        let visible_jobs = if self.jobs_project_id == project_id {
            self.jobs.clone()
        } else {
            Vec::new()
        };
        egui::ScrollArea::vertical().id_salt("sites-recent-jobs").auto_shrink([false, false]).show(ui, |ui| {
            if visible_jobs.is_empty() { ui.small("Aucune tâche pour ce projet."); }
            for job in visible_jobs {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(format!("{} · {}", job.provider, job.action));
                    ui.label(format!("{} · {}", job.status, job.request_id));
                    ui.small(&job.status_message);
                    ui.horizontal_wrapped(|ui| {
                        match job.status.as_str() {
                            "queued" | "running" => {
                                if ui.small_button("Pause").clicked() {
                                    match transition_job(&job.request_id, "pause") {
                                        Ok(_) => self.last_notice = Some("Pause demandée.".to_owned()),
                                        Err(error) => self.last_error = Some(error),
                                    }
                                }
                            }
                            "paused" | "interrupted" => { if ui.small_button("Reprendre").clicked() { match transition_job(&job.request_id, "resume") { Ok(_) => self.last_notice = Some("Reprise demandée.".to_owned()), Err(error) => self.last_error = Some(error) } } }
                            _ => {}
                        }
                        if matches!(job.status.as_str(), "queued" | "running" | "paused" | "pause_requested" | "interrupted")
                            && ui.small_button("Annuler").clicked() { match transition_job(&job.request_id, "cancel") { Ok(_) => self.last_notice = Some("Annulation demandée.".to_owned()), Err(error) => self.last_error = Some(error) } }
                    });
                    if job.action == "media.search" && job.status == "completed"
                        && let Some(items) = job.outputs.as_ref().and_then(|outputs| outputs.get("items")).and_then(Value::as_array) {
                            ui.small(format!("{} résultat(s)", items.len()));
                            for item in items.iter().take(6) {
                                let media_id = item.get("id").and_then(Value::as_str).unwrap_or_default();
                                let title = item.get("title").and_then(Value::as_str).unwrap_or(media_id);
                                ui.horizontal(|ui| {
                                    ui.label(title);
                                    if ui.small_button("Télécharger l’original").clicked() && !project_id.is_empty() {
                                        let download = SiteRequest {
                                            schema_version: 1,
                                            request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
                                            project_id: project_id.to_owned(), provider: job.provider.clone(), action: "media.download".to_owned(),
                                            params: json!({"source_request_id":job.request_id,"media_id":media_id}),
                                        };
                                        match submit_request(download) { Ok(_) => self.last_notice = Some("Téléchargement original mis en file.".to_owned()), Err(error) => self.last_error = Some(error) }
                                    }
                                });
                            }
                        }
                });
            }
        });
    }

    pub fn take_imported_project(&mut self) -> Option<String> {
        #[cfg(windows)]
        {
            self.flow_browser.take_imported_project()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn media_import_busy(&self) -> bool {
        #[cfg(windows)]
        {
            self.flow_browser.import_busy()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn take_project_media_request(&mut self) -> Option<(String, Option<String>)> {
        #[cfg(windows)]
        {
            self.flow_browser.take_project_media_request()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn project_destination_selected(&mut self, project_id: &str) {
        #[cfg(windows)]
        self.flow_browser.project_destination_selected(project_id);
        #[cfg(not(windows))]
        let _ = project_id;
    }

    pub fn take_project_selection_request(&mut self) -> bool {
        #[cfg(windows)]
        {
            self.flow_browser.take_project_selection_request()
        }
        #[cfg(not(windows))]
        {
            false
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
    fn should_request_initial_browser_home(&self) -> bool {
        if self.browser.was_opened
            || self.flow_browser.background_requested()
            || !self.flow_browser.pages().is_empty()
            || self.flow_browser.has_page_view()
            || self.flow_browser.has_pending_startup_contents()
            || self.pending_navigation.is_some()
        {
            return false;
        }
        true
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
        ctx: &egui::Context,
        frame: &eframe::Frame,
        visible: bool,
        rect: Option<egui::Rect>,
        primary_section_popup_open: bool,
        host: &mut EmbeddedWebViewHost,
    ) {
        let frame_nr = ctx.cumulative_frame_nr();
        let local_tools_menu = ctx.data(|data| {
            data.get_temp::<(u64, bool, egui::Rect, Option<egui::Rect>)>(egui::Id::new(
                "track-content-work-panel-add-menu-geometry",
            ))
            .filter(|(frame, _, _, _)| *frame == frame_nr)
        });
        let (local_tools_menu_open, trigger_rect, popup_rect) = local_tools_menu
            .map(|(_, open, trigger, popup)| (open, Some(trigger), popup))
            .unwrap_or((false, None, None));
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
                    ctx.request_repaint();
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
                .sync(ctx, frame, true, false, false, None, false, None, None)
            {
                self.last_error = Some(error);
            }
            return;
        }
        let popup_open = (egui::Popup::is_any_open(ctx)
            && !primary_section_popup_open
            && !local_tools_menu_open)
            || ctx.memory(|memory| memory.top_modal_layer().is_some());
        let hide_viewport_for_overlay = self.browser_tab_rail.should_hide_viewport_for_overlay();
        if let Err(error) = self.flow_browser.sync(
            ctx,
            frame,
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
                ctx.request_repaint();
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
                self.browser.open(frame, &url, rect, host)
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
                    self.browser.open(frame, &self.address, rect, host)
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
            ctx.request_repaint();
        }
    }

    #[cfg(not(windows))]
    pub fn sync_browser(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _primary_section_popup_open: bool,
        _host: &mut EmbeddedWebViewHost,
    ) {
    }
}


include!("workspace_routing.rs");
