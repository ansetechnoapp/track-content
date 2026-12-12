//! Registre SSOT des 10 commandes CLI `cli.active_planner.*` (parité RPC 1:1).

use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

const KEYWORDS: &[&str] = &[
    "planner",
    "planificateur",
    "plan",
    "actif",
    "etape",
    "step",
    "mission",
    "next",
    "complete",
    "verifier",
    "check",
    "petit agent",
    "rails",
    "escalade",
    "sidebar",
    "canvas",
];

fn with_rpc(mut command: CommandDescriptor, rpc: &'static str) -> CommandDescriptor {
    command.ui_rpc_equivalents = vec![rpc.to_owned()];
    command
}

pub fn cli_active_planner_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use Domain::*;
    use HumanGate as H;
    use RiskLevel as R;

    vec![
        with_rpc(
            cli(
                "cli.active_planner.status",
                Runs,
                Inspect,
                "État du planificateur actif",
                "Affiche le plan actif, la mission courante et les étapes en attente humaine de la niche.",
                "active-planner status [--project-id <id>]",
                &["active-planner status"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop active-planner status",
            ),
            "active_planner.status",
        ),
        with_rpc(
            cli(
                "cli.active_planner.list",
                Runs,
                Inspect,
                "Lister les plans actifs",
                "Liste les plans actifs du compte et de la niche avec leur avancement d'étapes.",
                "active-planner list [--channel-id <id>] [--status <status>]",
                &["active-planner list"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.active_planner.show"],
                "track-content-desktop active-planner list --status active",
            ),
            "active_planner.list",
        ),
        with_rpc(
            cli(
                "cli.active_planner.init",
                Runs,
                Manage,
                "Initialiser un plan actif",
                "Instancie les étapes du gabarit de niche pour un projet et démarre le run autopilote.",
                "active-planner init <project-id> [<request.json>]",
                &["active-planner init"],
                KEYWORDS,
                Some("active-planner-init-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop active-planner init project-id init.json",
            ),
            "active_planner.init",
        ),
        with_rpc(
            cli(
                "cli.active_planner.show",
                Runs,
                Inspect,
                "Détail d'un plan actif",
                "Retourne le plan, toutes ses étapes et les reçus récents du projet.",
                "active-planner show <project-id>",
                &["active-planner show"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop active-planner show project-id",
            ),
            "active_planner.show",
        ),
        with_rpc(
            cli(
                "cli.active_planner.next",
                Runs,
                Inspect,
                "Mission suivante bornée",
                "Renvoie le colis de mission du petit agent, sous 6 000 octets, avec un seul skill de niche.",
                "active-planner next [--project-id <id>]",
                &["active-planner next"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.active_planner.complete"],
                "track-content-desktop active-planner next",
            ),
            "active_planner.next",
        ),
        with_rpc(
            cli(
                "cli.active_planner.complete",
                Runs,
                Manage,
                "Clôturer une étape vérifiée",
                "Vérifie les contrôles déterministes Rust de l'étape et avance le plan, ou escalade.",
                "active-planner complete <project-id> <step-id-or-key> <request.json>",
                &["active-planner complete"],
                KEYWORDS,
                Some("active-planner-complete-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop active-planner complete project-id hook_draft receipt.json",
            ),
            "active_planner.complete",
        ),
        with_rpc(
            cli(
                "cli.active_planner.block",
                Runs,
                Manage,
                "Bloquer une étape",
                "Bloque l'étape courante et peut créer une carte de décision humaine.",
                "active-planner block <project-id> <step-id-or-key> <request.json>",
                &["active-planner block"],
                KEYWORDS,
                Some("active-planner-block-request.v1"),
                R::Write,
                H::HumanOnlyUi,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.decisions.list"],
                "track-content-desktop active-planner block project-id hook_draft block.json",
            ),
            "active_planner.block",
        ),
        with_rpc(
            cli(
                "cli.active_planner.insert_step",
                Runs,
                Manage,
                "Insérer une sous-étape",
                "Insère une étape corrective bornée à 40 étapes par plan et renumérote la suite.",
                "active-planner insert-step <project-id> <request.json>",
                &["active-planner insert-step"],
                KEYWORDS,
                Some("active-planner-insert-step-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop active-planner insert-step project-id step.json",
            ),
            "active_planner.insert_step",
        ),
        with_rpc(
            cli(
                "cli.active_planner.skip",
                Runs,
                Manage,
                "Sauter une étape",
                "Saute une étape optionnelle déjà débloquée et active la suivante.",
                "active-planner skip <project-id> <step-id-or-key> [--reason <text>]",
                &["active-planner skip"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.active_planner.next"],
                "track-content-desktop active-planner skip project-id hook_draft --reason hors-sujet",
            ),
            "active_planner.skip",
        ),
        with_rpc(
            cli(
                "cli.active_planner.receipts",
                Runs,
                Inspect,
                "Reçus d'étapes",
                "Liste les reçus de vérification d'un projet, filtrés par étape et limités.",
                "active-planner receipts <project-id> [--step-id <id>] [--limit <n>]",
                &["active-planner receipts"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.active_planner.show"],
                "track-content-desktop active-planner receipts project-id --limit 5",
            ),
            "active_planner.receipts",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::cli_active_planner_commands;
    use crate::agent_registry::Domain;

    #[test]
    fn ten_cli_commands_have_exact_rpc_parity_and_schema_ids() {
        let commands = cli_active_planner_commands();
        let expected = [
            ("status", "active_planner.status", None),
            ("list", "active_planner.list", None),
            (
                "init",
                "active_planner.init",
                Some("active-planner-init-request.v1"),
            ),
            ("show", "active_planner.show", None),
            ("next", "active_planner.next", None),
            (
                "complete",
                "active_planner.complete",
                Some("active-planner-complete-request.v1"),
            ),
            (
                "block",
                "active_planner.block",
                Some("active-planner-block-request.v1"),
            ),
            (
                "insert_step",
                "active_planner.insert_step",
                Some("active-planner-insert-step-request.v1"),
            ),
            ("skip", "active_planner.skip", None),
            ("receipts", "active_planner.receipts", None),
        ];
        assert_eq!(commands.len(), expected.len());
        for (command, (suffix, rpc, schema)) in commands.iter().zip(expected) {
            assert_eq!(command.id, format!("cli.active_planner.{suffix}"));
            assert_eq!(command.ui_rpc_equivalents, vec![rpc.to_owned()]);
            assert_eq!(command.schema_id.as_deref(), schema);
            assert_eq!(command.domain, Domain::Runs);
            assert!(command.command_template.starts_with("active-planner "));
        }
        for keyword in [
            "planner",
            "planificateur",
            "plan",
            "actif",
            "etape",
            "step",
            "mission",
            "next",
            "complete",
            "verifier",
            "check",
            "petit agent",
            "rails",
            "escalade",
            "sidebar",
            "canvas",
        ] {
            assert!(
                commands
                    .iter()
                    .all(|command| command.keywords.iter().any(|value| value == keyword)),
                "mot-clé manquant partout : {keyword}"
            );
        }
    }

    #[test]
    fn four_v1_schemas_are_referenced_by_the_ten_commands() {
        let mut schemas: Vec<String> = cli_active_planner_commands()
            .into_iter()
            .filter_map(|command| command.schema_id)
            .collect();
        schemas.sort();
        assert_eq!(
            schemas,
            vec![
                "active-planner-block-request.v1".to_owned(),
                "active-planner-complete-request.v1".to_owned(),
                "active-planner-init-request.v1".to_owned(),
                "active-planner-insert-step-request.v1".to_owned(),
            ]
        );
    }
}
