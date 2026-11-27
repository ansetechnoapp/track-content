use std::sync::OnceLock;

use serde::Deserialize;

pub const FORBIDDEN_VOICE_KEYS: &[&str] = &["02", "05", "07", "09", "henri"];
pub const FORBIDDEN_VOICE_IDS: &[&str] = &[
    "fr-FR-HenriNeural",
    "fr-FR-EloiseNeural",
    "fr-CH-FabriceNeural",
    "fr-BE-GerardNeural",
];

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoiceEntry {
    pub key: String,
    pub id: String,
    pub name: String,
    pub label: String,
    pub language: String,
    pub language_label: String,
    pub locale: String,
    pub region: String,
    pub gender: String,
    pub is_default: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TtsVoiceCatalog {
    schema_version: u32,
    voices: Vec<TtsVoiceEntry>,
}

pub fn tts_voices() -> &'static [TtsVoiceEntry] {
    static CATALOG: OnceLock<Vec<TtsVoiceEntry>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            let catalog: TtsVoiceCatalog =
                serde_json::from_str(include_str!("../../../../tools/tts-voice-catalog.json"))
                    .expect("Le catalogue TTS partagé doit être un JSON valide.");
            assert_eq!(
                catalog.schema_version, 1,
                "Version du catalogue TTS invalide."
            );
            catalog.voices
        })
        .as_slice()
}

pub fn is_forbidden_voice(key: &str, edge_id: &str) -> bool {
    FORBIDDEN_VOICE_KEYS
        .iter()
        .any(|&k| k.eq_ignore_ascii_case(key))
        || FORBIDDEN_VOICE_IDS
            .iter()
            .any(|&id| id.eq_ignore_ascii_case(edge_id))
}

pub fn tts_voices_for_language(language: &str) -> Vec<&'static TtsVoiceEntry> {
    let language = if language == "auto" { "fr" } else { language };
    tts_voices()
        .iter()
        .filter(|voice| voice.language == language && !is_forbidden_voice(&voice.key, &voice.id))
        .collect()
}

#[allow(dead_code)]
pub fn default_voice_for_language(language: &str) -> Option<&'static TtsVoiceEntry> {
    let language = if language == "auto" { "fr" } else { language };
    tts_voices().iter().find(|voice| {
        voice.language == language && voice.is_default && !is_forbidden_voice(&voice.key, &voice.id)
    })
}

#[allow(dead_code)]
pub fn resolve_voice_by_key_and_language(
    key: &str,
    language: &str,
) -> Option<&'static TtsVoiceEntry> {
    let language = if language == "auto" { "fr" } else { language };
    tts_voices().iter().find(|voice| {
        voice.language == language
            && voice.key.eq_ignore_ascii_case(key)
            && !is_forbidden_voice(&voice.key, &voice.id)
    })
}

pub fn is_allowed_voice_key(key: &str) -> bool {
    tts_voices().iter().any(|voice| {
        voice.key.eq_ignore_ascii_case(key) && !is_forbidden_voice(&voice.key, &voice.id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowed_voices_count_is_fifteen() {
        assert_eq!(tts_voices().len(), 15);
    }

    #[test]
    fn test_henri_and_forbidden_voices_excluded() {
        assert!(
            !tts_voices()
                .iter()
                .any(|v| v.key == "henri" || v.id == "fr-FR-HenriNeural")
        );
        assert!(is_forbidden_voice("henri", ""));
        assert!(is_forbidden_voice("male", "fr-FR-HenriNeural"));
        assert!(is_forbidden_voice("", "fr-FR-EloiseNeural"));
        assert!(is_forbidden_voice("", "fr-CH-FabriceNeural"));
        assert!(is_forbidden_voice("", "fr-BE-GerardNeural"));
        assert!(!is_forbidden_voice(
            "female",
            "fr-FR-VivienneMultilingualNeural"
        ));
        assert!(!is_forbidden_voice("male", "fr-FR-RemyMultilingualNeural"));
    }

    #[test]
    fn test_french_voices_by_region() {
        let french = tts_voices_for_language("fr");
        assert_eq!(french.len(), 5);
        // France
        assert!(
            french
                .iter()
                .any(|v| v.name == "Rémy" && v.region == "France" && v.gender == "Masculine")
        );
        assert!(
            french
                .iter()
                .any(|v| v.name == "Vivienne" && v.region == "France" && v.is_default)
        );
        assert!(
            french
                .iter()
                .any(|v| v.name == "Denise" && v.region == "France" && v.key == "denise")
        );
        // Suisse romande
        assert!(
            french
                .iter()
                .any(|v| v.name == "Ariane" && v.region == "Suisse romande" && v.key == "ariane")
        );
        // Belgique
        assert!(
            french
                .iter()
                .any(|v| v.name == "Charline" && v.region == "Belgique" && v.key == "charline")
        );
    }

    #[test]
    fn test_default_voices_for_all_six_languages() {
        assert_eq!(default_voice_for_language("fr").unwrap().name, "Vivienne");
        assert_eq!(default_voice_for_language("auto").unwrap().name, "Vivienne");
        assert_eq!(default_voice_for_language("en").unwrap().name, "Ava");
        assert_eq!(default_voice_for_language("es").unwrap().name, "Elvira");
        assert_eq!(default_voice_for_language("it").unwrap().name, "Isabella");
        assert_eq!(default_voice_for_language("de").unwrap().name, "Seraphina");
        assert_eq!(default_voice_for_language("pt").unwrap().name, "Francisca");
    }

    #[test]
    fn test_fifteen_voice_resolutions() {
        let test_cases = [
            ("male", "fr", "fr-FR-RemyMultilingualNeural", "Rémy"),
            (
                "female",
                "fr",
                "fr-FR-VivienneMultilingualNeural",
                "Vivienne",
            ),
            ("denise", "fr", "fr-FR-DeniseNeural", "Denise"),
            ("ariane", "fr", "fr-CH-ArianeNeural", "Ariane"),
            ("charline", "fr", "fr-BE-CharlineNeural", "Charline"),
            ("male", "en", "en-US-AndrewMultilingualNeural", "Andrew"),
            ("female", "en", "en-US-AvaMultilingualNeural", "Ava"),
            ("male", "es", "es-ES-AlvaroNeural", "Álvaro"),
            ("female", "es", "es-ES-ElviraNeural", "Elvira"),
            ("male", "it", "it-IT-GiuseppeMultilingualNeural", "Giuseppe"),
            ("female", "it", "it-IT-IsabellaNeural", "Isabella"),
            ("male", "de", "de-DE-FlorianMultilingualNeural", "Florian"),
            (
                "female",
                "de",
                "de-DE-SeraphinaMultilingualNeural",
                "Seraphina",
            ),
            ("male", "pt", "pt-BR-AntonioNeural", "Antônio"),
            ("female", "pt", "pt-BR-FranciscaNeural", "Francisca"),
        ];

        for (key, lang, expected_id, expected_name) in test_cases {
            let voice = resolve_voice_by_key_and_language(key, lang)
                .unwrap_or_else(|| panic!("Échec de résolution pour {key} en {lang}"));
            assert_eq!(voice.id, expected_id);
            assert_eq!(voice.name, expected_name);
        }

        // Henri doit échouer
        assert!(resolve_voice_by_key_and_language("henri", "fr").is_none());
        // Clés spécifiques françaises rejetées pour autres langues
        assert!(resolve_voice_by_key_and_language("denise", "en").is_none());
        assert!(resolve_voice_by_key_and_language("ariane", "es").is_none());
        assert!(resolve_voice_by_key_and_language("charline", "de").is_none());
    }
}
