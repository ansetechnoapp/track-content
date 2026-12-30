//! Registre SSOT des 5 commandes CLI `cli.channel_publish.*` (parité RPC 1:1, Lot 3B).

use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

const KEYWORDS: &[&str] = &[
    "publish",
    "youtube",
    "upload",
    "studio",
    "publication",
    "miniature",
    "srt",
    "private",
    "cef",
];

fn with_rpc(mut command: CommandDescriptor, rpc: &'static str) -> CommandDescriptor {
    command.ui_rpc_equivalents = vec![rpc.to_owned()];
    command
}

pub fn cli_channel_publish_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use Domain::*;
    use HumanGate as H;
    use RiskLevel as R;

    vec![
        with_rpc(
            cli(
                "cli.channel_publish.status",
                Runs,
                Inspect,
                "Statut de publication YouTube de la chaîne",
                "Vérifie l'état OAuth Upload (séparé d'Analytics), la session CEF et l'URL YouTube Studio.",
                "channel-publish status [--channel-id <id>]",
                &["channel-publish status"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_publish.youtube_upload"],
                "track-content-desktop channel-publish status",
            ),
            "channel_publish.status",
        ),
        with_rpc(
            cli(
                "cli.channel_publish.oauth_start",
                Runs,
                Manage,
                "Connecter l'accès YouTube Upload de la chaîne",
                "Lance un flux OAuth PKCE isolé (`youtube-channel-upload-oauth:{channel_id}`) sans toucher au jeton Analytics.",
                "channel-publish oauth-start [--channel-id <id>] [--open-browser]",
                &["channel-publish oauth-start"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_publish.status"],
                "track-content-desktop channel-publish oauth-start --open-browser",
            ),
            "channel_publish.oauth.start",
        ),
        with_rpc(
            cli(
                "cli.channel_publish.oauth_disconnect",
                Runs,
                Manage,
                "Déconnecter l'accès YouTube Upload de la chaîne",
                "Supprime uniquement le jeton Keyring Upload de la chaîne sans toucher aux statistiques ni au jeton Analytics.",
                "channel-publish oauth-disconnect [--channel-id <id>]",
                &["channel-publish oauth-disconnect"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_publish.status"],
                "track-content-desktop channel-publish oauth-disconnect",
            ),
            "channel_publish.oauth.disconnect",
        ),
        with_rpc(
            cli(
                "cli.channel_publish.youtube_upload",
                Runs,
                Sync,
                "Uploader une vidéo vers YouTube (privé par défaut)",
                "Upload résumable YouTube Data API v3 (`privacyStatus: private` forcé par défaut, miniature + sous-titres .srt optionnels) avec liaison au Plan Chaîne.",
                "channel-publish youtube-upload <request.json> [--channel-id <id>]",
                &["channel-publish youtube-upload"],
                KEYWORDS,
                Some("channel-publish-youtube-request.v1"),
                R::Write,
                H::ExplicitAuthorization,
                false,
                false,
                &[],
                &[],
                &["cli.channel_publish.open_studio"],
                "track-content-desktop channel-publish youtube-upload upload.json",
            ),
            "channel_publish.youtube.upload",
        ),
        with_rpc(
            cli(
                "cli.channel_publish.open_studio",
                Browser,
                Navigate,
                "Ouvrir la fiche YouTube Studio dans CEF",
                "Retourne l'URL exacte `studio.youtube.com/video/<id>/edit` et la checklist manuelle (monétisation, écrans de fin, A/B) et ouvre l'onglet dans la session CEF de la chaîne.",
                "channel-publish open-studio <video-id> [--channel-id <id>]",
                &["channel-publish open-studio"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_publish.status"],
                "track-content-desktop channel-publish open-studio dQw4w9WgXcQ",
            ),
            "channel_publish.open_studio",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::cli_channel_publish_commands;

    #[test]
    fn five_channel_publish_commands_have_exact_rpc_parity() {
        let commands = cli_channel_publish_commands();
        let expected = [
            ("cli.channel_publish.status", "channel_publish.status"),
            ("cli.channel_publish.oauth_start", "channel_publish.oauth.start"),
            ("cli.channel_publish.oauth_disconnect", "channel_publish.oauth.disconnect"),
            ("cli.channel_publish.youtube_upload", "channel_publish.youtube.upload"),
            ("cli.channel_publish.open_studio", "channel_publish.open_studio"),
        ];
        assert_eq!(commands.len(), expected.len());
        for (command, (id, rpc)) in commands.iter().zip(expected) {
            assert_eq!(command.id, id);
            assert_eq!(command.ui_rpc_equivalents, vec![rpc.to_owned()]);
            assert!(command.command_template.starts_with("channel-publish "));
        }
    }
}
