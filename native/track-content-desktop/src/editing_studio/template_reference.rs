use std::fs;

use serde::{Deserialize, Serialize};

use super::TemplateReferenceLink;

const MAX_REFERENCE_BYTES: u64 = 32 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TemplateReference {
    #[serde(default, rename = "$schema", skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub id: String,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_page_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_post_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_video_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_video_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_video_bytes: Option<u64>,
    pub duration_us: i64,
    pub rights_status: TemplateReferenceRightsStatus,
    pub intended_use: TemplateReferenceIntendedUse,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TemplateReferenceRightsStatus {
    Unverified,
    Licensed,
    PermissionGranted,
    PublicDomain,
    Restricted,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TemplateReferenceIntendedUse {
    VisualAnalysisOnly,
}

pub(crate) fn load_reference(
    link: &TemplateReferenceLink,
) -> Result<Option<TemplateReference>, String> {
    if link.version == 0
        || link.id.is_empty()
        || link.id.len() > 120
        || !link
            .id
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        || !link
            .id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err("L’identifiant de référence du template est invalide.".into());
    }
    let hub = crate::worktree_runtime::templates_hub_dir()?;
    let path = hub
        .join("references")
        .join(format!("{}.v{}.json", link.id, link.version));
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| {
        format!(
            "Impossible de lire la fiche source « {} » : {error}",
            link.id
        )
    })?;
    if bytes.len() as u64 > MAX_REFERENCE_BYTES {
        return Err(format!(
            "La fiche source « {} » dépasse la limite de taille.",
            link.id
        ));
    }
    let reference: TemplateReference = serde_json::from_slice(&bytes)
        .map_err(|error| format!("La fiche source « {} » est invalide : {error}", link.id))?;
    if reference.id != link.id
        || reference.version != link.version
        || reference.duration_us <= 0
        || reference
            .creator
            .as_deref()
            .is_some_and(|value| value.trim().is_empty() || value.len() > 200)
        || reference
            .platform
            .as_deref()
            .is_some_and(|value| value.trim().is_empty() || value.len() > 80)
        || reference
            .discovery_page_url
            .as_deref()
            .is_some_and(|value| !is_https_url(value))
        || reference
            .original_post_url
            .as_deref()
            .is_some_and(|value| !is_https_url(value))
        || reference
            .source_video_url
            .as_deref()
            .is_some_and(|value| !is_https_url(value))
        || reference
            .source_video_sha256
            .as_deref()
            .is_some_and(|value| {
                value.len() != 64
                    || !value
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
            })
        || reference.source_video_sha256.is_some() != reference.source_video_bytes.is_some()
        || reference.source_video_bytes.is_some_and(|bytes| bytes == 0)
        || (reference.source_video_sha256.is_none()
            && reference.source_video_url.is_none()
            && reference.original_post_url.is_none()
            && reference.discovery_page_url.is_none())
    {
        return Err(format!(
            "Les données de la fiche source « {} » ne correspondent pas à son lien ou sont incomplètes.",
            link.id
        ));
    }
    Ok(Some(reference))
}

pub(crate) fn reference_rights_warning(manifest: &super::TemplateManifest) -> Option<&'static str> {
    let reference = load_reference(manifest.reference.as_ref()?).ok()??;
    match reference.rights_status {
        TemplateReferenceRightsStatus::Restricted => {
            Some("Source restreinte — ne pas copier de médias ni de marque")
        }
        TemplateReferenceRightsStatus::Unverified => {
            Some("Droits de la source non vérifiés — référence visuelle uniquement.")
        }
        TemplateReferenceRightsStatus::Licensed
        | TemplateReferenceRightsStatus::PermissionGranted
        | TemplateReferenceRightsStatus::PublicDomain => None,
    }
}

fn is_https_url(value: &str) -> bool {
    url::Url::parse(value)
        .is_ok_and(|parsed| parsed.scheme() == "https" && parsed.host_str().is_some())
}
