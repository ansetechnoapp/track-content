//! Enregistrement SSOT des 10 commandes `cli.editing_studio.audio.voice.*`.

use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

pub fn entries() -> Vec<CommandDescriptor> {
    use Category::*;
    use Domain::*;
    use HumanGate as H;
    use RiskLevel as R;

    vec![
        cli("cli.editing_studio.audio.voice.status", AudioTts, Inspect, "Statut Voice Studio 0 €",
            "État live : Edge TTS dispo, clé Gemini configurée, compteur RPD du jour.",
            "editing-studio audio voice status", &["voice status", "gemini tts status"], &["voice", "status", "gemini", "edge"],
            None, R::Read, H::None, true, false, &[], &[], &[], "track-content-desktop --compact editing-studio audio voice status"),
        cli("cli.editing_studio.audio.voice.api_key_save", AudioTts, Manage, "Enregistrer clé AI Studio",
            "Enregistre la clé gratuite Google AI Studio dans Windows Keyring.",
            "editing-studio audio voice api-key-save --key <KEY>", &["voice api key save"], &["voice", "api-key", "gemini"],
            None, R::Write, H::None, false, false, &[], &["cli.editing_studio.audio.voice.status"], &[], "track-content-desktop --compact editing-studio audio voice api-key-save --from-env"),
        cli("cli.editing_studio.audio.voice.api_key_delete", AudioTts, Manage, "Supprimer clé AI Studio",
            "Supprime la clé Google AI Studio du Keyring.",
            "editing-studio audio voice api-key-delete", &["voice api key delete"], &["voice", "api-key", "delete"],
            None, R::Write, H::None, false, false, &[], &[], &[], "track-content-desktop --compact editing-studio audio voice api-key-delete"),
        cli("cli.editing_studio.audio.voice.catalog", AudioTts, Inspect, "Catalogue Voice Studio",
            "Liste les voix Edge autorisées, 30 voix studio Gemini et profils.",
            "editing-studio audio voice catalog --provider all", &["voice catalog", "tts voices"], &["voice", "catalog", "gemini", "edge"],
            None, R::Read, H::None, true, false, &[], &[], &[], "track-content-desktop --compact editing-studio audio voice catalog --provider all"),
        cli("cli.editing_studio.audio.voice.design", AudioTts, Manage, "Créer / Remixer une voix",
            "Crée (prompted) ou remixe (remixed) une voix Gemini 3.8 gratuite.",
            "editing-studio audio voice design <request.json>", &["voice design", "voice remix"], &["voice", "design", "remix"],
            Some("voice-studio-design-request.v1.schema.json"), R::Write, H::None, false, true, &[], &["cli.editing_studio.audio.voice.status"], &[], "track-content-desktop --compact editing-studio audio voice design req.json"),
        cli("cli.editing_studio.audio.voice.profile_set_default", AudioTts, Manage, "Définir voix par défaut",
            "Définit une voix signature par défaut pour la chaîne active.",
            "editing-studio audio voice set-default <profile-id>", &["voice set default"], &["voice", "profile", "default"],
            None, R::Write, H::None, false, false, &[], &[], &[], "track-content-desktop --compact editing-studio audio voice set-default vp_123"),
        cli("cli.editing_studio.audio.voice.profile_delete", AudioTts, Manage, "Supprimer profil vocal",
            "Supprime un profil vocal local.",
            "editing-studio audio voice profile-delete <profile-id>", &["voice profile delete"], &["voice", "profile", "delete"],
            None, R::Write, H::None, false, false, &[], &[], &[], "track-content-desktop --compact editing-studio audio voice profile-delete vp_123"),
        cli("cli.editing_studio.audio.voice.generate", AudioTts, Manage, "Générer voix off",
            "Génère une voix off (Audition / Narration / Segment) Gemini 3.8 ou Edge TTS.",
            "editing-studio audio voice generate <request.json>", &["voice generate", "tts generate"], &["voice", "generate", "tts", "gemini", "edge"],
            Some("voice-studio-generate-request.v1.schema.json"), R::Write, H::None, false, true, &[], &["cli.editing_studio.audio.voice.status"], &["cli.editing_studio.audio.voice.insert_candidate"], "track-content-desktop --compact editing-studio audio voice generate req.json"),
        cli("cli.editing_studio.audio.voice.session_resume", AudioTts, Manage, "Reprendre session vocale",
            "Reprend une session vocale interrompue (quota 429) bloc par bloc.",
            "editing-studio audio voice resume <session-id>", &["voice resume"], &["voice", "resume", "session"],
            None, R::Write, H::None, false, false, &[], &[], &[], "track-content-desktop --compact editing-studio audio voice resume vs_123"),
        cli("cli.editing_studio.audio.voice.insert_candidate", AudioTts, Manage, "Insérer prise candidate",
            "Importe le WAV finalisé en prise candidate sur la timeline.",
            "editing-studio audio voice insert-candidate <request.json>", &["voice insert candidate"], &["voice", "candidate", "timeline"],
            None, R::Write, H::None, false, false, &[], &["cli.editing_studio.audio.voice.generate"], &[], "track-content-desktop --compact editing-studio audio voice insert-candidate req.json"),
    ]
}
