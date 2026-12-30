//! Registre SSOT des 14 commandes CLI `cli.channel_plan.*` (parité RPC 1:1).

use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

const KEYWORDS: &[&str] = &[
    "channel-plan",
    "plan de chaine",
    "pilier",
    "sujet",
    "editorial",
    "file",
    "launch",
    "production",
    "remake",
    "outlier",
];

fn with_rpc(mut command: CommandDescriptor, rpc: &'static str) -> CommandDescriptor {
    command.ui_rpc_equivalents = vec![rpc.to_owned()];
    command
}

pub fn cli_channel_plan_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use Domain::*;
    use HumanGate as H;
    use RiskLevel as R;

    vec![
        with_rpc(
            cli(
                "cli.channel_plan.summary",
                Runs,
                Inspect,
                "Résumé du plan de chaîne",
                "Compte les piliers, les sujets par statut, les écarts ouverts et le prochain sujet prêt.",
                "channel-plan summary [--channel-id <id>]",
                &["channel-plan summary"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_plan.board"],
                "track-content-desktop channel-plan summary",
            ),
            "channel_plan.summary",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.board",
                Runs,
                Inspect,
                "Tableau du plan de chaîne",
                "Retourne le résumé, les piliers, les sujets filtrés et les écarts de capacité ouverts.",
                "channel-plan board [--channel-id <id>] [--pillar-id <id>] [--status <st>]",
                &["channel-plan board"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_list"],
                "track-content-desktop channel-plan board --status approved",
            ),
            "channel_plan.board",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.pillars_list",
                Runs,
                Inspect,
                "Lister les piliers",
                "Liste les piliers actifs ou archivés de la chaîne avec leur nombre de sujets.",
                "channel-plan pillars list [--channel-id <id>] [--include-archived]",
                &["channel-plan pillars list"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_plan.pillars_upsert"],
                "track-content-desktop channel-plan pillars list",
            ),
            "channel_plan.pillars.list",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.pillars_upsert",
                Runs,
                Edit,
                "Enregistrer un pilier",
                "Crée ou met à jour un pilier idempotent par slug, plafonné à 12 piliers par chaîne.",
                "channel-plan pillars upsert <request.json>",
                &["channel-plan pillars upsert"],
                KEYWORDS,
                Some("channel-plan-pillar-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_list"],
                "track-content-desktop channel-plan pillars upsert pillar.json",
            ),
            "channel_plan.pillars.upsert",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.pillars_delete",
                Runs,
                Edit,
                "Supprimer un pilier",
                "Supprime un pilier et détache ses sujets sans les effacer.",
                "channel-plan pillars delete <pillar-id-or-slug>",
                &["channel-plan pillars delete"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.pillars_list"],
                "track-content-desktop channel-plan pillars delete serie",
            ),
            "channel_plan.pillars.delete",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_list",
                Runs,
                Inspect,
                "Lister les sujets",
                "Liste les sujets de la file éditoriale triés par statut, priorité et récence.",
                "channel-plan items list [--channel-id <id>] [--pillar-id <id>] [--status <st>]",
                &["channel-plan items list"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_get"],
                "track-content-desktop channel-plan items list --status idea",
            ),
            "channel_plan.items.list",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_get",
                Runs,
                Inspect,
                "Détail d'un sujet",
                "Retourne un sujet uniquement s'il appartient au compte et à la chaîne actifs.",
                "channel-plan items get <item-id>",
                &["channel-plan items get"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_upsert"],
                "track-content-desktop channel-plan items get cpi_0123",
            ),
            "channel_plan.items.get",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_upsert",
                Runs,
                Edit,
                "Enregistrer un sujet",
                "Crée ou met à jour un sujet vidéo avec promesse, accroche et skill seed.",
                "channel-plan items upsert <request.json>",
                &["channel-plan items upsert"],
                KEYWORDS,
                Some("channel-plan-item-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_set_status"],
                "track-content-desktop channel-plan items upsert item.json",
            ),
            "channel_plan.items.upsert",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_set_status",
                Runs,
                Edit,
                "Changer le statut d'un sujet",
                "Fait avancer un sujet dans le pipeline avec garde-fous de lancement et de publication.",
                "channel-plan items set-status <item-id> <status> [--note <text>]",
                &["channel-plan items set-status"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.launch"],
                "track-content-desktop channel-plan items set-status cpi_0123 approved",
            ),
            "channel_plan.items.set_status",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_reorder",
                Runs,
                Edit,
                "Réordonner les sujets",
                "Affecte des priorités décroissantes atomiques à une liste ordonnée de sujets.",
                "channel-plan items reorder <request.json>",
                &["channel-plan items reorder"],
                KEYWORDS,
                Some("channel-plan-reorder-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_list"],
                "track-content-desktop channel-plan items reorder order.json",
            ),
            "channel_plan.items.reorder",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_delete",
                Runs,
                Edit,
                "Supprimer un sujet",
                "Supprime un sujet hors production et protège tout montage en cours.",
                "channel-plan items delete <item-id>",
                &["channel-plan items delete"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_list"],
                "track-content-desktop channel-plan items delete cpi_0123",
            ),
            "channel_plan.items.delete",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_from_video",
                Runs,
                Edit,
                "Créer un sujet depuis une vidéo",
                "Importe un outlier CreatorsRadar et ses patterns horodatés comme sujet prêt à travailler.",
                "channel-plan items from-video <video-id> [--pillar-id <id>]",
                &["channel-plan items from-video"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.items_get"],
                "track-content-desktop channel-plan items from-video vid_0123",
            ),
            "channel_plan.items.from_video",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.items_remake_brief",
                Runs,
                Edit,
                "Synthétiser un Brief Remake structuré",
                "Génère un sujet Remake (hook, arc narratif, packaging, skill seed) depuis 1 outlier ou 3–5 vidéos d'un créateur suivi.",
                "channel-plan items remake-brief <request.json>",
                &["channel-plan items remake-brief"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.channel_plan.launch"],
                "track-content-desktop channel-plan items remake-brief remake.json",
            ),
            "channel_plan.items.remake_brief",
        ),
        with_rpc(
            cli(
                "cli.channel_plan.launch",
                Runs,
                Edit,
                "Lancer un sujet en production",
                "Crée ou relie un projet, initialise le plan contextualisé et injecte le skill topic-seed.",
                "channel-plan launch <item-id> [<request.json>]",
                &["channel-plan launch"],
                KEYWORDS,
                Some("channel-plan-launch-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop channel-plan launch cpi_0123",
            ),
            "channel_plan.launch",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::cli_channel_plan_commands;
    use crate::agent_registry::Domain;

    #[test]
    fn fourteen_cli_commands_have_exact_rpc_parity() {
        let commands = cli_channel_plan_commands();
        let expected = [
            ("summary", "channel_plan.summary", true),
            ("board", "channel_plan.board", true),
            ("pillars_list", "channel_plan.pillars.list", true),
            ("pillars_upsert", "channel_plan.pillars.upsert", false),
            ("pillars_delete", "channel_plan.pillars.delete", false),
            ("items_list", "channel_plan.items.list", true),
            ("items_get", "channel_plan.items.get", true),
            ("items_upsert", "channel_plan.items.upsert", false),
            ("items_set_status", "channel_plan.items.set_status", false),
            ("items_reorder", "channel_plan.items.reorder", false),
            ("items_delete", "channel_plan.items.delete", false),
            ("items_from_video", "channel_plan.items.from_video", false),
            ("items_remake_brief", "channel_plan.items.remake_brief", false),
            ("launch", "channel_plan.launch", false),
        ];
        assert_eq!(commands.len(), 14);
        assert_eq!(commands.len(), expected.len());
        for (command, (suffix, rpc, read)) in commands.iter().zip(expected) {
            assert_eq!(command.id, format!("cli.channel_plan.{suffix}"));
            assert_eq!(command.ui_rpc_equivalents, vec![rpc.to_owned()]);
            assert_eq!(command.domain, Domain::Runs);
            assert_eq!(command.idempotent, read);
            assert!(!command.supports_dry_run);
            assert!(command.command_template.starts_with("channel-plan "));
        }
    }

    #[test]
    fn four_v1_schemas_are_referenced_by_the_fourteen_commands() {
        let mut schemas: Vec<String> = cli_channel_plan_commands()
            .into_iter()
            .filter_map(|command| command.schema_id)
            .collect();
        schemas.sort();
        assert_eq!(
            schemas,
            vec![
                "channel-plan-item-request.v1".to_owned(),
                "channel-plan-launch-request.v1".to_owned(),
                "channel-plan-pillar-request.v1".to_owned(),
                "channel-plan-reorder-request.v1".to_owned(),
            ]
        );
    }
}
