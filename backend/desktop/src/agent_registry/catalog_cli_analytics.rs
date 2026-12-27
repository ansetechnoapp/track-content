//! Registre SSOT des commandes CLI `cli.analytics.*` (Lots C2a, C3, C2b).

use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

const KEYWORDS: &[&str] = &[
    "analytics",
    "pulse",
    "retention",
    "post-mortem",
    "youtube studio",
    "tiktok studio",
    "ctr",
    "drift",
    "probe",
];

fn with_rpc(mut command: CommandDescriptor, rpc: &'static str) -> CommandDescriptor {
    command.ui_rpc_equivalents = vec![rpc.to_owned()];
    command
}

pub fn cli_analytics_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use Domain::*;
    use HumanGate as H;
    use RiskLevel as R;

    vec![
        with_rpc(
            cli(
                "cli.analytics.pulse",
                Runs,
                Inspect,
                "Pulse analytique L1 compact",
                "Retourne l'index L1 ultra-compact (< 350 tokens, 0 Mo CEF) des chaînes, sessions CEF, KPIs et alertes.",
                "analytics pulse [--channel <id>]",
                &["analytics pulse"],
                KEYWORDS,
                Some("analytics-pulse-response.v1"),
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.analytics.post_mortem"],
                "track-content-desktop --compact analytics pulse",
            ),
            "analytics.pulse",
        ),
        with_rpc(
            cli(
                "cli.analytics.post_mortem",
                Timeline,
                Review,
                "Post-mortem rétention sur timeline",
                "Croise en Rust les 3 plus fortes chutes de rétention publiées avec les clips réels de la composition.",
                "analytics post-mortem <project-id|external-video-id> [--composition <id>] [--channel <id>]",
                &["analytics post-mortem"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.editing_studio.timeline.show"],
                "track-content-desktop --compact analytics post-mortem 00000017",
            ),
            "analytics.post_mortem",
        ),
        with_rpc(
            cli(
                "cli.analytics.probe",
                Browser,
                Inspect,
                "Plan de sonde CEF déterministe",
                "Prépare et journalise une recette Sonde lecture seule (H+6 YouTube, A/B miniatures, TikTok Studio). Refus si la chaîne n'a pas sa session, ou si le Navigateur est occupé, manuel ou d'état inconnu. Lire ensuite la page avec `browser eval --session <cefSessionId> --background`.",
                "analytics probe --recipe <id> [--channel <id>] [--video-id <id>] [--visual]",
                &["analytics probe"],
                KEYWORDS,
                Some("analytics-probe-request.v1"),
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.browser.capture_target", "cli.analytics.pulse"],
                "track-content-desktop --compact analytics probe --recipe yt_realtime_h6 --channel ch_1 --video-id abc12345678",
            ),
            "analytics.probe",
        ),
        with_rpc(
            cli(
                "cli.analytics.import_tiktok_csv",
                Runs,
                Sync,
                "Importer un CSV TikTok Studio",
                "Importe en SQLite un export CSV TikTok Studio (niveau overview global ou niveau video 61 points).",
                "analytics import-tiktok-csv --file <path.csv> [--channel <id>] [--level overview|video --video-id <id> --duration-sec <n>]",
                &["analytics import-tiktok-csv"],
                KEYWORDS,
                Some("analytics-tiktok-import-request.v1"),
                R::Write,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.analytics.pulse"],
                "track-content-desktop --compact analytics import-tiktok-csv --channel ch_tt --file overview.csv",
            ),
            "analytics.import_tiktok_csv",
        ),
        with_rpc(
            cli(
                "cli.analytics.sync_youtube",
                Runs,
                Sync,
                "Synchroniser YouTube Analytics",
                "Lit les 28 derniers jours de la chaîne, les totaux et les courbes de rétention de ses vidéos. Demande un compte Google déjà connecté à la chaîne.",
                "analytics sync-youtube [--channel <id>]",
                &["analytics sync-youtube"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.analytics.pulse"],
                "track-content-desktop --compact analytics sync-youtube --channel ch_1",
            ),
            "analytics.sync_youtube",
        ),
        with_rpc(
            cli(
                "cli.analytics.reporting_sync",
                Runs,
                Sync,
                "Synchroniser YouTube Reporting v1",
                "Crée ou interroge le job channel_reach_basic_a1 (impressions miniatures et CTR, latence initiale 24-48 h).",
                "analytics reporting-sync [--channel <id>]",
                &["analytics reporting-sync"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.analytics.pulse"],
                "track-content-desktop --compact analytics reporting-sync --channel ch_1",
            ),
            "analytics.reporting_sync",
        ),
    ]
}
