//! Top Voix par Niche : au plus 5 recettes Gemini classées, plus 1 secours Edge TTS.
//! La table `voice_channel_presets` est créée par `VoiceStudioStore::init_schema`.

use super::{VoiceStudioStore, now_ms};
use crate::editing_studio::tts_catalog::is_forbidden_voice;
use crate::editing_studio::voice_studio::pipeline::VoiceSessionOptions;
use crate::editing_studio::voice_studio::{
    VoiceError, VoiceErrorKind, VoiceMasteringProfile, VoiceMode, VoiceProvider, VoiceResult,
    format_voice_display_label, validate_gemini_model,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const CHANNEL_VOICE_MAX_PRIMARY: usize = 5;
pub const ROLE_PRIMARY: &str = "primary";
pub const ROLE_FALLBACK: &str = "fallback";
const EDGE_MODEL: &str = "edge-tts-local";

pub(super) const CHANNEL_PRESETS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS voice_channel_presets (
        preset_id TEXT PRIMARY KEY,
        account_id TEXT NOT NULL,
        channel_id TEXT NOT NULL,
        role TEXT NOT NULL,
        rank INTEGER NOT NULL,
        label TEXT NOT NULL,
        provider TEXT NOT NULL,
        model TEXT NOT NULL,
        mode TEXT NOT NULL,
        voice_id TEXT NOT NULL,
        secondary_voice_id TEXT,
        default_style TEXT NOT NULL DEFAULT '',
        mastering_profile TEXT NOT NULL,
        trim_silences_ms INTEGER NOT NULL DEFAULT 0,
        edge_profile TEXT,
        edge_rate_percent INTEGER,
        source_session_id TEXT,
        notes TEXT NOT NULL DEFAULT '',
        usage_count INTEGER NOT NULL DEFAULT 0,
        last_used_at_ms INTEGER,
        created_at_ms INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_voice_channel_presets_niche
        ON voice_channel_presets (account_id, channel_id, role, rank);
";

const COLUMNS: &str = "preset_id, account_id, channel_id, role, rank, label, provider, model, mode, \
     voice_id, secondary_voice_id, default_style, mastering_profile, trim_silences_ms, \
     edge_profile, edge_rate_percent, source_session_id, notes, usage_count, last_used_at_ms, \
     created_at_ms, updated_at_ms";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelVoicePreset {
    pub preset_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub role: String,
    pub rank: u32,
    pub label: String,
    pub provider: String,
    pub model: String,
    pub mode: String,
    pub voice_id: String,
    pub secondary_voice_id: Option<String>,
    pub default_style: String,
    pub mastering_profile: String,
    pub trim_silences_ms: u64,
    pub edge_profile: Option<String>,
    pub edge_rate_percent: Option<i32>,
    pub source_session_id: Option<String>,
    pub notes: String,
    pub usage_count: u64,
    pub last_used_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

/// Saisie d'une recette. `account_id` et `channel_id` sont résolus par l'appelant.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelVoicePresetInput {
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub voice_id: String,
    #[serde(default)]
    pub secondary_voice_id: Option<String>,
    #[serde(default, alias = "style")]
    pub default_style: Option<String>,
    #[serde(default)]
    pub mastering_profile: Option<String>,
    #[serde(default)]
    pub trim_silences_ms: Option<u64>,
    #[serde(default)]
    pub edge_profile: Option<String>,
    #[serde(default)]
    pub edge_rate_percent: Option<i32>,
    #[serde(default)]
    pub source_session_id: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub make_default: bool,
    #[serde(default)]
    pub replace_preset_id: Option<String>,
}

fn read_error(e: rusqlite::Error) -> VoiceError {
    VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
}

fn write_error(e: rusqlite::Error) -> VoiceError {
    VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
}

fn preset_not_found(preset_id: &str) -> VoiceError {
    VoiceError::new(
        "channel_voice_preset_not_found",
        format!("Voix de niche introuvable : {preset_id}"),
        VoiceErrorKind::NotFound,
    )
}

fn trimmed(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn reject_forbidden_edge_voice(voice_id: &str) -> VoiceResult<()> {
    let lower = voice_id.to_lowercase();
    let banned_name = ["henri", "eloise", "éloïse", "fabrice", "gerard", "gérard"]
        .iter()
        .any(|name| lower.contains(name));
    if banned_name || is_forbidden_voice(voice_id, voice_id) {
        return Err(VoiceError::new(
            "forbidden_edge_voice",
            format!(
                "La voix Edge '{voice_id}' est interdite par la charte Track Content (Henri, Éloïse, Fabrice, Gérard bannis)."
            ),
            VoiceErrorKind::ForbiddenVoice,
        ));
    }
    Ok(())
}

/// Valide et normalise une saisie en recette complète (sans rang ni horodatage).
fn build_preset(input: &ChannelVoicePresetInput) -> VoiceResult<ChannelVoicePreset> {
    let account_id = input.account_id.trim();
    let channel_id = input.channel_id.trim();
    if account_id.is_empty() || channel_id.is_empty() {
        return Err(VoiceError::invalid("Compte et chaîne (niche) requis."));
    }
    let provider = VoiceProvider::parse(&input.provider)?;
    let role = trimmed(input.role.as_deref()).unwrap_or_else(|| {
        match provider {
            VoiceProvider::Gemini => ROLE_PRIMARY,
            VoiceProvider::EdgeTts => ROLE_FALLBACK,
        }
        .to_owned()
    });
    match (role.as_str(), provider) {
        (ROLE_PRIMARY, VoiceProvider::Gemini) | (ROLE_FALLBACK, VoiceProvider::EdgeTts) => {}
        (ROLE_PRIMARY, _) => {
            return Err(VoiceError::invalid("Le Top Voix (primary) exige le moteur gemini."));
        }
        (ROLE_FALLBACK, _) => {
            return Err(VoiceError::invalid("Le secours (fallback) exige le moteur edge_tts."));
        }
        _ => return Err(VoiceError::invalid("Rôle attendu : primary ou fallback.")),
    }
    let mode = match trimmed(input.mode.as_deref()).as_deref() {
        None | Some("solo") => VoiceMode::Solo,
        Some("duo") => VoiceMode::Duo,
        Some(other) => {
            return Err(VoiceError::invalid(format!(
                "Mode inconnu : {other}. Attendu : solo ou duo."
            )));
        }
    };
    let voice_id = input.voice_id.trim().to_owned();
    if voice_id.is_empty() {
        return Err(VoiceError::invalid("voiceId requis."));
    }
    let secondary_voice_id = match mode {
        VoiceMode::Solo => None,
        VoiceMode::Duo => Some(
            trimmed(input.secondary_voice_id.as_deref())
                .ok_or_else(|| VoiceError::invalid("secondaryVoiceId requis en mode duo."))?,
        ),
    };
    let model = match provider {
        VoiceProvider::Gemini => validate_gemini_model(input.model.as_deref())?,
        VoiceProvider::EdgeTts => {
            reject_forbidden_edge_voice(&voice_id)?;
            if let Some(second) = secondary_voice_id.as_deref() {
                reject_forbidden_edge_voice(second)?;
            }
            EDGE_MODEL.to_owned()
        }
    };
    let mastering = match trimmed(input.mastering_profile.as_deref()) {
        None => VoiceMasteringProfile::default(),
        Some(raw) => serde_json::from_value(serde_json::Value::String(raw.clone()))
            .map_err(|_| VoiceError::invalid(format!("Profil de mastering inconnu : {raw}.")))?,
    };
    let label = trimmed(input.label.as_deref()).unwrap_or_else(|| {
        format_voice_display_label(mode, &voice_id, secondary_voice_id.as_deref())
    });
    let is_edge = provider == VoiceProvider::EdgeTts;

    Ok(ChannelVoicePreset {
        preset_id: format!("vcp_{}", uuid::Uuid::new_v4().simple()),
        account_id: account_id.to_owned(),
        channel_id: channel_id.to_owned(),
        role,
        rank: 1,
        label,
        provider: provider.as_str().to_owned(),
        model,
        mode: match mode {
            VoiceMode::Solo => "solo",
            VoiceMode::Duo => "duo",
        }
        .to_owned(),
        voice_id,
        secondary_voice_id,
        default_style: input.default_style.as_deref().unwrap_or("").trim().to_owned(),
        mastering_profile: mastering.as_str().to_owned(),
        trim_silences_ms: input.trim_silences_ms.unwrap_or(0),
        edge_profile: trimmed(input.edge_profile.as_deref()).filter(|_| is_edge),
        edge_rate_percent: input
            .edge_rate_percent
            .filter(|_| is_edge)
            .map(|rate| rate.clamp(-30, 30)),
        source_session_id: trimmed(input.source_session_id.as_deref()),
        notes: input.notes.as_deref().unwrap_or("").trim().to_owned(),
        usage_count: 0,
        last_used_at_ms: None,
        created_at_ms: 0,
        updated_at_ms: 0,
    })
}

fn same_recipe(a: &ChannelVoicePreset, b: &ChannelVoicePreset) -> bool {
    a.provider == b.provider
        && a.mode == b.mode
        && a.voice_id == b.voice_id
        && a.secondary_voice_id == b.secondary_voice_id
        && a.default_style == b.default_style
}

fn preset_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ChannelVoicePreset> {
    Ok(ChannelVoicePreset {
        preset_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        role: row.get(3)?,
        rank: row.get::<_, i64>(4)?.max(0) as u32,
        label: row.get(5)?,
        provider: row.get(6)?,
        model: row.get(7)?,
        mode: row.get(8)?,
        voice_id: row.get(9)?,
        secondary_voice_id: row.get(10)?,
        default_style: row.get(11)?,
        mastering_profile: row.get(12)?,
        trim_silences_ms: row.get::<_, i64>(13)?.max(0) as u64,
        edge_profile: row.get(14)?,
        edge_rate_percent: row.get(15)?,
        source_session_id: row.get(16)?,
        notes: row.get(17)?,
        usage_count: row.get::<_, i64>(18)?.max(0) as u64,
        last_used_at_ms: row.get(19)?,
        created_at_ms: row.get(20)?,
        updated_at_ms: row.get(21)?,
    })
}

impl VoiceStudioStore {
    /// Casting d'une niche : le Top Gemini par rang, puis le secours Edge.
    pub fn list_channel_presets(
        &self,
        account_id: &str,
        channel_id: &str,
    ) -> VoiceResult<Vec<ChannelVoicePreset>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {COLUMNS} FROM voice_channel_presets
                 WHERE account_id = ?1 AND channel_id = ?2
                 ORDER BY CASE role WHEN 'primary' THEN 0 ELSE 1 END, rank, created_at_ms"
            ))
            .map_err(read_error)?;
        let rows = stmt
            .query_map(params![account_id, channel_id], preset_from_row)
            .map_err(read_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(read_error)
    }

    pub fn get_channel_preset(
        &self,
        account_id: &str,
        preset_id: &str,
    ) -> VoiceResult<Option<ChannelVoicePreset>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM voice_channel_presets
                     WHERE account_id = ?1 AND preset_id = ?2"
                ),
                params![account_id, preset_id],
                preset_from_row,
            )
            .optional()
            .map_err(read_error)
    }

    fn primary_ids(&self, account_id: &str, channel_id: &str) -> VoiceResult<Vec<String>> {
        Ok(self
            .list_channel_presets(account_id, channel_id)?
            .into_iter()
            .filter(|p| p.role == ROLE_PRIMARY)
            .map(|p| p.preset_id)
            .collect())
    }

    /// Réécrit les rangs `1..=N` dans l'ordre fourni.
    fn apply_ranks(&self, ordered_ids: &[String]) -> VoiceResult<()> {
        for (index, preset_id) in ordered_ids.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE voice_channel_presets SET rank = ?1, updated_at_ms = ?2
                     WHERE preset_id = ?3 AND rank <> ?1",
                    params![index as i64 + 1, now_ms(), preset_id],
                )
                .map_err(write_error)?;
        }
        Ok(())
    }

    fn write_channel_preset(&self, p: &ChannelVoicePreset) -> VoiceResult<()> {
        self.conn
            .execute(
                &format!(
                    "INSERT OR REPLACE INTO voice_channel_presets ({COLUMNS})
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                             ?16, ?17, ?18, ?19, ?20, ?21, ?22)"
                ),
                params![
                    p.preset_id,
                    p.account_id,
                    p.channel_id,
                    p.role,
                    i64::from(p.rank),
                    p.label,
                    p.provider,
                    p.model,
                    p.mode,
                    p.voice_id,
                    p.secondary_voice_id,
                    p.default_style,
                    p.mastering_profile,
                    p.trim_silences_ms as i64,
                    p.edge_profile,
                    p.edge_rate_percent,
                    p.source_session_id,
                    p.notes,
                    p.usage_count as i64,
                    p.last_used_at_ms,
                    p.created_at_ms,
                    p.updated_at_ms,
                ],
            )
            .map_err(write_error)?;
        Ok(())
    }

    fn remove_preset_row(&self, preset_id: &str) -> VoiceResult<()> {
        self.conn
            .execute(
                "DELETE FROM voice_channel_presets WHERE preset_id = ?1",
                params![preset_id],
            )
            .map_err(write_error)?;
        Ok(())
    }

    /// Enregistre une recette : idempotente, plafonnée à 5 Gemini, 1 seul secours Edge.
    pub fn save_channel_preset(
        &self,
        input: &ChannelVoicePresetInput,
    ) -> VoiceResult<ChannelVoicePreset> {
        let mut preset = build_preset(input)?;
        let tx = self.conn.unchecked_transaction().map_err(write_error)?;
        let existing: Vec<ChannelVoicePreset> = self
            .list_channel_presets(&preset.account_id, &preset.channel_id)?
            .into_iter()
            .filter(|p| p.role == preset.role)
            .collect();
        let duplicate = existing.iter().find(|p| same_recipe(p, &preset));
        let now = now_ms();
        preset.created_at_ms = now;
        preset.updated_at_ms = now;
        if let Some(dup) = duplicate {
            preset.preset_id = dup.preset_id.clone();
            preset.rank = dup.rank;
            preset.created_at_ms = dup.created_at_ms;
            preset.usage_count = dup.usage_count;
            preset.last_used_at_ms = dup.last_used_at_ms;
            // Une ré-inscription sans provenance ni note ne les efface pas.
            preset.source_session_id = preset
                .source_session_id
                .take()
                .or_else(|| dup.source_session_id.clone());
            if preset.notes.is_empty() {
                preset.notes = dup.notes.clone();
            }
            if trimmed(input.label.as_deref()).is_none() {
                preset.label = dup.label.clone();
            }
        }

        if preset.role == ROLE_FALLBACK {
            for old in existing.iter().filter(|p| p.preset_id != preset.preset_id) {
                self.remove_preset_row(&old.preset_id)?;
            }
            preset.rank = 1;
            self.write_channel_preset(&preset)?;
        } else {
            let mut order: Vec<String> = existing.iter().map(|p| p.preset_id.clone()).collect();
            if duplicate.is_none() {
                if let Some(replace_id) = trimmed(input.replace_preset_id.as_deref()) {
                    let slot = order
                        .iter()
                        .position(|id| *id == replace_id)
                        .ok_or_else(|| preset_not_found(&replace_id))?;
                    self.remove_preset_row(&replace_id)?;
                    order[slot] = preset.preset_id.clone();
                } else {
                    if order.len() >= CHANNEL_VOICE_MAX_PRIMARY {
                        return Err(VoiceError::new(
                            "channel_voice_limit_reached",
                            format!(
                                "Le Top Voix de cette niche est plein ({CHANNEL_VOICE_MAX_PRIMARY}/{CHANNEL_VOICE_MAX_PRIMARY}). Précise replacePresetId pour remplacer une entrée."
                            ),
                            VoiceErrorKind::InvalidInput,
                        ));
                    }
                    order.push(preset.preset_id.clone());
                }
            }
            if input.make_default {
                order.retain(|id| *id != preset.preset_id);
                order.insert(0, preset.preset_id.clone());
            }
            preset.rank = order
                .iter()
                .position(|id| *id == preset.preset_id)
                .map_or(1, |index| index as u32 + 1);
            self.write_channel_preset(&preset)?;
            self.apply_ranks(&order)?;
        }
        tx.commit().map_err(write_error)?;
        Ok(preset)
    }

    /// Déplace une entrée du Top Gemini au rang demandé (`1` = voix par défaut).
    pub fn set_preset_rank(
        &self,
        account_id: &str,
        preset_id: &str,
        rank: u32,
    ) -> VoiceResult<ChannelVoicePreset> {
        if rank == 0 || rank as usize > CHANNEL_VOICE_MAX_PRIMARY {
            return Err(VoiceError::invalid("Le rang doit être compris entre 1 et 5."));
        }
        let tx = self.conn.unchecked_transaction().map_err(write_error)?;
        let preset = self
            .get_channel_preset(account_id, preset_id)?
            .ok_or_else(|| preset_not_found(preset_id))?;
        if preset.role != ROLE_PRIMARY {
            return Err(VoiceError::invalid("Le secours Edge n'a pas de rang modifiable."));
        }
        let mut order = self.primary_ids(account_id, &preset.channel_id)?;
        order.retain(|id| id != preset_id);
        let slot = (rank as usize - 1).min(order.len());
        order.insert(slot, preset_id.to_owned());
        self.apply_ranks(&order)?;
        tx.commit().map_err(write_error)?;
        self.get_channel_preset(account_id, preset_id)?
            .ok_or_else(|| preset_not_found(preset_id))
    }

    /// Retire une entrée et resserre les rangs (`#2` devient `#1` si `#1` disparaît).
    pub fn delete_channel_preset(
        &self,
        account_id: &str,
        preset_id: &str,
    ) -> VoiceResult<ChannelVoicePreset> {
        let tx = self.conn.unchecked_transaction().map_err(write_error)?;
        let preset = self
            .get_channel_preset(account_id, preset_id)?
            .ok_or_else(|| preset_not_found(preset_id))?;
        self.remove_preset_row(preset_id)?;
        let order = self.primary_ids(account_id, &preset.channel_id)?;
        self.apply_ranks(&order)?;
        tx.commit().map_err(write_error)?;
        Ok(preset)
    }

    /// Recopie la recette d'une prise (moteur, voix, style, mastering, silences) dans la niche.
    #[allow(clippy::too_many_arguments)]
    pub fn save_channel_preset_from_session(
        &self,
        account_id: &str,
        channel_id: &str,
        session_id: &str,
        make_default: bool,
        replace_preset_id: Option<&str>,
        label: Option<&str>,
        notes: Option<&str>,
    ) -> VoiceResult<ChannelVoicePreset> {
        let session = self.get_session(session_id)?.ok_or_else(|| {
            VoiceError::new(
                "session_not_found",
                format!("Session vocale introuvable : {session_id}"),
                VoiceErrorKind::NotFound,
            )
        })?;
        if session.review_status == "rejected" {
            return Err(VoiceError::invalid(
                "Une prise écartée ne peut pas entrer dans le casting de la niche.",
            ));
        }
        let options: VoiceSessionOptions =
            serde_json::from_str(&session.options_json).unwrap_or_default();
        let provider = VoiceProvider::parse(&session.provider)?;
        let (role, mode) = (
            match provider {
                VoiceProvider::Gemini => ROLE_PRIMARY,
                VoiceProvider::EdgeTts => ROLE_FALLBACK,
            },
            match options.mode {
                VoiceMode::Solo => "solo",
                VoiceMode::Duo => "duo",
            },
        );
        self.save_channel_preset(&ChannelVoicePresetInput {
            account_id: account_id.to_owned(),
            channel_id: channel_id.to_owned(),
            role: Some(role.to_owned()),
            label: label.map(str::to_owned),
            provider: session.provider,
            model: Some(session.model),
            mode: Some(mode.to_owned()),
            voice_id: session.voice_id,
            secondary_voice_id: options.secondary_voice_id,
            default_style: session.style,
            mastering_profile: Some(options.mastering_profile.as_str().to_owned()),
            trim_silences_ms: Some(options.trim_silences_ms),
            edge_profile: options.edge_profile,
            edge_rate_percent: options.edge_rate_percent,
            source_session_id: Some(session.session_id),
            notes: notes.map(str::to_owned),
            make_default,
            replace_preset_id: replace_preset_id.map(str::to_owned),
        })
    }
}
