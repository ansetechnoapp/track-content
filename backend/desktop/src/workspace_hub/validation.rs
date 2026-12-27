use super::*;

pub(super) fn validate_payload(payload: &Value, schema_raw: &str) -> HubResult<()> {
    validate_json_schema_request(payload, schema_raw).map_err(|error| {
        HubError::new(
            "invalid_request",
            format!("Requête workspace invalide : {error}"),
        )
    })
}

pub(super) fn validate_json_schema_request(
    payload: &Value,
    schema_raw: &str,
) -> Result<(), String> {
    let schema: Value = serde_json::from_str(schema_raw)
        .map_err(|error| format!("Schéma JSON invalide : {error}"))?;
    validate_instance(&schema, &schema, payload, "$")
}

fn validate_instance(root: &Value, schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix("#/$defs/")
            .and_then(|name| root.get("$defs")?.get(name))
            .ok_or_else(|| format!("{path}: référence de schéma inconnue"))?;
        return validate_instance(root, target, value, path);
    }

    if let Some(types) = schema.get("type") {
        let valid_type = match types {
            Value::String(expected) => matches_type(value, expected),
            Value::Array(expected) => expected
                .iter()
                .filter_map(Value::as_str)
                .any(|expected| matches_type(value, expected)),
            _ => false,
        };
        if !valid_type {
            return Err(format!("{path}: type de valeur invalide"));
        }
    }

    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for field in required.iter().filter_map(Value::as_str) {
            if value.get(field).is_none() {
                return Err(format!("{path}.{field}: champ requis"));
            }
        }
    }

    if schema.get("additionalProperties") == Some(&Value::Bool(false))
        && let (Some(object), Some(properties)) = (
            value.as_object(),
            schema.get("properties").and_then(Value::as_object),
        )
        && let Some(key) = object.keys().find(|key| !properties.contains_key(*key))
    {
        return Err(format!("{path}.{key}: propriété inconnue"));
    }

    if let (Some(object), Some(properties)) = (
        value.as_object(),
        schema.get("properties").and_then(Value::as_object),
    ) {
        for (key, child_schema) in properties {
            if let Some(child) = object.get(key) {
                validate_instance(root, child_schema, child, &format!("{path}.{key}"))?;
            }
        }
    }

    if let Some(items_schema) = schema.get("items")
        && let Some(items) = value.as_array()
    {
        for (index, item) in items.iter().enumerate() {
            validate_instance(root, items_schema, item, &format!("{path}[{index}]"))?;
        }
    }

    if let Some(choices) = schema.get("anyOf").and_then(Value::as_array) {
        let mut matched = false;
        for choice in choices {
            if validate_instance(root, choice, value, path).is_ok() {
                matched = true;
                break;
            }
        }
        if !matched {
            return Err(format!("{path}: aucun des schémas alternatifs ne correspond"));
        }
    }

    if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
        && !allowed.iter().any(|candidate| candidate == value)
    {
        return Err(format!("{path}: valeur absente de l’énumération autorisée"));
    }

    if let Some(string) = value.as_str() {
        let length = string.chars().count();
        if schema
            .get("minLength")
            .and_then(Value::as_u64)
            .is_some_and(|minimum| length < minimum as usize)
            || schema
                .get("maxLength")
                .and_then(Value::as_u64)
                .is_some_and(|maximum| length > maximum as usize)
        {
            return Err(format!("{path}: longueur de texte hors limites"));
        }
        if let Some(pattern) = schema.get("pattern").and_then(Value::as_str)
            && !matches_pattern(string, pattern)
        {
            return Err(format!("{path}: format de texte invalide"));
        }
    }

    if let Some(array) = value.as_array() {
        if schema
            .get("minItems")
            .and_then(Value::as_u64)
            .is_some_and(|minimum| array.len() < minimum as usize)
            || schema
                .get("maxItems")
                .and_then(Value::as_u64)
                .is_some_and(|maximum| array.len() > maximum as usize)
        {
            return Err(format!("{path}: nombre d’éléments hors limites"));
        }
        if schema.get("uniqueItems") == Some(&Value::Bool(true))
            && array.iter().enumerate().any(|(index, item)| array[..index].contains(item))
        {
            return Err(format!("{path}: les éléments doivent être uniques"));
        }
    }

    if let Some(number) = value.as_f64()
        && (schema
            .get("minimum")
            .and_then(Value::as_f64)
            .is_some_and(|minimum| number < minimum)
            || schema
                .get("maximum")
                .and_then(Value::as_f64)
                .is_some_and(|maximum| number > maximum))
    {
        return Err(format!("{path}: nombre hors limites"));
    }
    Ok(())
}

fn matches_type(value: &Value, expected: &str) -> bool {
    match expected {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && number.fract() == 0.0),
        _ => false,
    }
}

fn matches_pattern(value: &str, pattern: &str) -> bool {
    match pattern {
        "^[A-Za-z0-9_-]+$" => !value.is_empty()
            && value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
            }),
        "^[A-Za-z0-9-]+$" => !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
        "^$|^#[A-Fa-f0-9]{6}$" => {
            value.is_empty()
                || (value.len() == 7
                    && value.starts_with('#')
                    && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit()))
        }
        "^[A-Za-z0-9_-]{2,64}$" => (2..=64).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')),
        "^[a-z0-9_-]{2,64}$" => (2..=64).contains(&value.len())
            && value.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
            }),
        "^[0-9]{4}-[0-9]{2}-[0-9]{2}$" => {
            value.len() == 10
                && value
                    .bytes()
                    .enumerate()
                    .all(|(index, byte)| match index {
                        4 | 7 => byte == b'-',
                        _ => byte.is_ascii_digit(),
                    })
        }
        _ => false,
    }
}

pub(super) fn parse_payload<T: for<'de> Deserialize<'de>>(payload: &Value) -> HubResult<T> {
    serde_json::from_value(payload.clone())
        .map_err(|error| HubError::new("invalid_request", format!("Requête invalide : {error}")))
}

pub(super) fn normalize_preferences(
    mut preferences: CollaborationPreferences,
) -> HubResult<CollaborationPreferences> {
    preferences.preferred_language = preferences.preferred_language.trim().to_owned();
    if preferences.preferred_language.is_empty()
        || preferences.preferred_language.chars().count() > 16
    {
        return Err(HubError::new(
            "invalid_request",
            "La langue préférée doit contenir entre 1 et 16 caractères.",
        ));
    }
    preferences.decision_style = preferences.decision_style.trim().to_ascii_lowercase();
    if !matches!(preferences.decision_style.as_str(), "concise" | "detailed") {
        return Err(HubError::new(
            "invalid_request",
            "Le style de décision doit être concise ou detailed.",
        ));
    }
    if preferences.agent_directives.len() > 20 {
        return Err(HubError::new(
            "invalid_request",
            "Un compte ne peut contenir plus de 20 directives agent.",
        ));
    }
    for directive in &mut preferences.agent_directives {
        *directive = directive.trim().to_owned();
        if directive.is_empty() || directive.chars().count() > 240 {
            return Err(HubError::new(
                "invalid_request",
                "Chaque directive agent doit contenir entre 1 et 240 caractères.",
            ));
        }
    }
    Ok(preferences)
}

pub(super) fn normalize_dna(mut dna: ChannelDna) -> HubResult<ChannelDna> {
    if !dna.target_cut_interval_sec.is_finite() || !dna.target_lufs.is_finite() {
        return Err(HubError::new(
            "invalid_request",
            "Les valeurs numériques de l’ADN doivent être finies.",
        ));
    }
    dna.target_duration_sec = dna
        .target_duration_sec
        .clamp(MIN_VIDEO_DURATION_SEC, MAX_VIDEO_DURATION_SEC);
    dna.target_cut_interval_sec = dna.target_cut_interval_sec.clamp(0.5, 30.0);
    dna.target_lufs = dna.target_lufs.clamp(-24.0, -8.0);
    dna.editorial_promise = dna.editorial_promise.trim().to_owned();
    dna.target_audience = dna.target_audience.trim().to_owned();
    dna.reference_notes = dna.reference_notes.trim().to_owned();
    if dna.reference_notes.chars().count() > 4000 {
        return Err(HubError::new(
            "invalid_request",
            "Les notes de référence sont limitées à 4000 caractères.",
        ));
    }
    normalize_string_list(&mut dna.tone_keywords, 12, 80, "mots-clés de ton")?;
    normalize_string_list(&mut dna.avoid_rules, 20, 240, "règles à éviter")?;
    normalize_string_list(&mut dna.preferred_skills, 20, 120, "skills privilégiés")?;
    dna.default_world_id = normalize_optional_id(dna.default_world_id);
    dna.default_recipe_id = normalize_optional_id(dna.default_recipe_id);
    Ok(dna)
}

fn normalize_string_list(
    values: &mut Vec<String>,
    max_count: usize,
    max_length: usize,
    label: &str,
) -> HubResult<()> {
    if values.len() > max_count {
        return Err(HubError::new(
            "invalid_request",
            format!("La liste {label} est limitée à {max_count} éléments."),
        ));
    }
    for value in values {
        *value = value.trim().to_owned();
        if value.is_empty() || value.chars().count() > max_length {
            return Err(HubError::new(
                "invalid_request",
                format!("Chaque élément de {label} doit contenir entre 1 et {max_length} caractères."),
            ));
        }
    }
    Ok(())
}

pub(super) fn normalize_handle(value: &str) -> HubResult<String> {
    let handle = value.trim().to_ascii_lowercase();
    let valid = (2..=32).contains(&handle.len())
        && handle
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-'));
    if !valid {
        return Err(HubError::new(
            "invalid_handle",
            "Le handle doit contenir 2 à 32 caractères ASCII parmi a-z, 0-9, _ et -.",
        ));
    }
    Ok(handle)
}

pub(super) fn normalize_slug(value: &str) -> HubResult<String> {
    let slug = if value.trim().is_empty() {
        "chaine".to_owned()
    } else {
        let mut output = String::new();
        let mut previous_dash = false;
        for character in value.trim().to_ascii_lowercase().chars() {
            if character.is_ascii_lowercase() || character.is_ascii_digit() {
                output.push(character);
                previous_dash = false;
            } else if !previous_dash && !output.is_empty() {
                output.push('-');
                previous_dash = true;
            }
        }
        output.trim_matches('-').to_owned()
    };
    let slug = if slug.len() < 2 {
        "chaine".to_owned()
    } else {
        slug
    };
    if !(2..=48).contains(&slug.len())
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(HubError::new(
            "invalid_slug",
            "Le slug doit contenir 2 à 48 caractères parmi a-z, 0-9 et -.",
        ));
    }
    Ok(slug)
}

pub(super) fn required_name(value: &str, field: &str) -> HubResult<String> {
    let name = value.trim();
    let length = name.chars().count();
    if !(1..=80).contains(&length) {
        return Err(HubError::new(
            "invalid_name",
            format!("{field} doit contenir entre 1 et 80 caractères."),
        ));
    }
    Ok(name.to_owned())
}

pub(super) fn normalize_email(value: &str) -> HubResult<String> {
    let email = value.trim();
    if email.is_empty() {
        return Ok(String::new());
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || local.is_empty()
        || domain.len() < 3
        || !domain.contains('.')
        || email.chars().any(char::is_whitespace)
        || email.chars().count() > 254
    {
        return Err(HubError::new("invalid_email", "L’adresse courriel est invalide."));
    }
    Ok(email.to_owned())
}

pub(super) fn normalize_color(value: &str, default: &str, field: &str) -> HubResult<String> {
    let color = value.trim();
    if color.is_empty() {
        return Ok(default.to_owned());
    }
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(HubError::new(
            "invalid_color",
            format!("{field} doit être une couleur hexadécimale #RRGGBB."),
        ));
    }
    Ok(color.to_ascii_uppercase())
}

pub(super) fn normalize_format(value: &str) -> HubResult<String> {
    match value.trim() {
        "16:9" | "9:16" => Ok(value.trim().to_owned()),
        _ => Err(HubError::new(
            "invalid_target_format",
            "Le format cible doit être 16:9 ou 9:16.",
        )),
    }
}

pub(super) const YOUTUBE: &str = "youtube";
const TIKTOK: &str = "tiktok";

pub(super) fn normalize_platform(value: &str) -> HubResult<&'static str> {
    match value.trim() {
        YOUTUBE => Ok(YOUTUBE),
        TIKTOK => Ok(TIKTOK),
        _ => Err(HubError::new(
            "invalid_platform",
            "Une chaîne vise une seule plateforme : youtube ou tiktok.",
        )),
    }
}

pub(super) fn default_format(platform: &str) -> &'static str {
    if platform == TIKTOK { "9:16" } else { "16:9" }
}

pub(super) fn default_duration_sec(platform: &str) -> u32 {
    if platform == TIKTOK {
        60
    } else {
        ChannelDna::default().target_duration_sec
    }
}

/// Même règle que `protocol::valid_session_id` du moteur CEF, que ce crate ne
/// peut pas appeler; un test du Navigateur compare les deux.
pub fn valid_cef_session_id(id: &str) -> bool {
    id == MAIN_CEF_SESSION
        || (id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    byte == b'-'
                } else {
                    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
                }
            }))
}

pub(super) fn normalize_cef_session_id(value: Option<String>) -> HubResult<Option<String>> {
    let session_id = normalize_optional_id(value);
    if session_id.as_deref().is_some_and(|id| !valid_cef_session_id(id)) {
        return Err(HubError::new(
            "invalid_browser_session",
            "L’identifiant de session du Navigateur est invalide.",
        ));
    }
    Ok(session_id)
}

pub(super) fn normalize_external_channel_id(
    platform: &str,
    value: Option<String>,
) -> HubResult<Option<String>> {
    let Some(id) = normalize_optional_id(value) else {
        return Ok(None);
    };
    let plain = id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    let valid = if platform == YOUTUBE {
        plain && id.len() == 24 && id.starts_with("UC")
    } else {
        plain && id.len() <= 128
    };
    if !valid {
        return Err(HubError::new(
            "invalid_external_channel",
            if platform == YOUTUBE {
                "L’identifiant YouTube commence par UC et contient 24 caractères."
            } else {
                "L’identifiant TikTok accepte 128 lettres, chiffres, _ ou - au maximum."
            },
        ));
    }
    Ok(Some(id))
}

/// Enregistre toujours `@pseudo`, saisi avec ou sans arobase.
pub(super) fn normalize_external_handle(value: Option<String>) -> HubResult<Option<String>> {
    let Some(raw) = normalize_optional_id(value) else {
        return Ok(None);
    };
    let handle = raw.strip_prefix('@').unwrap_or(&raw);
    let length = handle.chars().count();
    if !(1..=64).contains(&length)
        || !handle
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | '·'))
    {
        return Err(HubError::new(
            "invalid_external_handle",
            "Saisissez seulement le pseudo public, par exemple @machaine.",
        ));
    }
    Ok(Some(format!("@{handle}")))
}

pub(super) fn trim_optional(value: Option<String>) -> String {
    value.unwrap_or_default().trim().to_owned()
}

pub(super) fn nonempty_or(value: Option<String>, default: &str) -> String {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

pub(super) fn normalize_optional_id(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
