use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

const KEYWORDS: &[&str] = &[
    "autopilot",
    "autopilote",
    "decision",
    "validation",
    "humain",
    "copilote",
    "etape",
    "stage",
    "workflow",
    "agent",
    "choice",
    "review",
    "directive",
    "next action",
];

fn with_rpc(mut command: CommandDescriptor, rpc: &'static str) -> CommandDescriptor {
    command.ui_rpc_equivalents = vec![rpc.to_owned()];
    command
}

pub fn cli_autopilot_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use Domain::*;
    use HumanGate as H;
    use RiskLevel as R;

    vec![
        with_rpc(
            cli(
                "cli.autopilot.status",
                Runs,
                Inspect,
                "État de l’autopilote",
                "Affiche l’état du run et les décisions de la niche active.",
                "autopilot status [--project-id <id>]",
                &["autopilot status"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.autopilot.next_action"],
                "track-content-desktop autopilot status",
            ),
            "autopilot.status",
        ),
        with_rpc(
            cli(
                "cli.autopilot.runs.list",
                Runs,
                Inspect,
                "Lister les runs autopilotes",
                "Liste les workflows autopilotes du compte et de la niche actifs.",
                "autopilot runs list [--channel-id <id>] [--status <status>]",
                &["autopilot runs list"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.autopilot.run.start"],
                "track-content-desktop autopilot runs list",
            ),
            "autopilot.runs.list",
        ),
        with_rpc(
            cli(
                "cli.autopilot.run.start",
                Runs,
                Manage,
                "Démarrer un run autopilote",
                "Crée ou reprend le workflow des sept étapes pour un projet.",
                "autopilot run start <project-id> <request.json>",
                &["autopilot run start"],
                KEYWORDS,
                Some("autopilot-run-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.run.advance"],
                "track-content-desktop autopilot run start project-id run.json",
            ),
            "autopilot.run.start",
        ),
        with_rpc(
            cli(
                "cli.autopilot.run.advance",
                Runs,
                Manage,
                "Avancer l’étape autopilote",
                "Enregistre le checkpoint courant et avance le run si aucune décision bloquante n’attend.",
                "autopilot run advance <project-id> <request.json>",
                &["autopilot run advance"],
                KEYWORDS,
                Some("autopilot-run-request.v1"),
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.status"],
                "track-content-desktop autopilot run advance project-id stage.json",
            ),
            "autopilot.run.advance",
        ),
        with_rpc(
            cli(
                "cli.autopilot.run.set_status",
                Runs,
                Manage,
                "Changer le statut autopilote",
                "Met en pause, reprend, échoue ou clôt le run d’un projet.",
                "autopilot run set-status <project-id> <running|paused|failed|completed> [--note <text>]",
                &["autopilot run set-status"],
                KEYWORDS,
                None,
                R::Write,
                H::None,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.status"],
                "track-content-desktop autopilot run set-status project-id paused",
            ),
            "autopilot.run.set_status",
        ),
        with_rpc(
            cli(
                "cli.autopilot.decisions.list",
                Runs,
                Inspect,
                "Lister les décisions humaines",
                "Liste les cartes en attente, résolues ou ignorées dans la niche active.",
                "autopilot decisions list [--project-id <id>] [--status pending|resolved|dismissed|all]",
                &["autopilot decisions list"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.autopilot.decisions.resolve"],
                "track-content-desktop autopilot decisions list --status pending",
            ),
            "autopilot.decisions.list",
        ),
        with_rpc(
            cli(
                "cli.autopilot.decisions.request",
                Runs,
                Manage,
                "Demander une décision humaine",
                "Ajoute une carte de décision au run et attend l’humain si elle bloque.",
                "autopilot decisions request <project-id> <request.json>",
                &["autopilot decisions request"],
                KEYWORDS,
                Some("autopilot-decision-request.v1"),
                R::Write,
                H::HumanOnlyUi,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.decisions.list"],
                "track-content-desktop autopilot decisions request project-id decision.json",
            ),
            "autopilot.decisions.request",
        ),
        with_rpc(
            cli(
                "cli.autopilot.decisions.resolve",
                Runs,
                Review,
                "Résoudre une décision humaine",
                "Enregistre le choix humain et éventuellement mémorise une directive de compte.",
                "autopilot decisions resolve <decision-id> <request.json>",
                &["autopilot decisions resolve"],
                KEYWORDS,
                Some("autopilot-resolve-request.v1"),
                R::Write,
                H::HumanOnlyUi,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.run.advance"],
                "track-content-desktop autopilot decisions resolve decision-id response.json",
            ),
            "autopilot.decisions.resolve",
        ),
        with_rpc(
            cli(
                "cli.autopilot.decisions.dismiss",
                Runs,
                Manage,
                "Ignorer une décision humaine",
                "Ferme une carte en attente et débloque le run si plus aucune carte ne bloque.",
                "autopilot decisions dismiss <decision-id> [--reason <text>]",
                &["autopilot decisions dismiss"],
                KEYWORDS,
                None,
                R::Write,
                H::HumanOnlyUi,
                false,
                false,
                &[],
                &[],
                &["cli.autopilot.status"],
                "track-content-desktop autopilot decisions dismiss decision-id",
            ),
            "autopilot.decisions.dismiss",
        ),
        with_rpc(
            cli(
                "cli.autopilot.next_action",
                Runs,
                Inspect,
                "Prochaine action autopilote",
                "Agrège le contexte de niche, les directives et les décisions récentes pour l’agent.",
                "autopilot next-action [--project-id <id>]",
                &["autopilot next-action"],
                KEYWORDS,
                None,
                R::Read,
                H::None,
                true,
                false,
                &[],
                &[],
                &["cli.autopilot.run.start", "cli.autopilot.run.advance"],
                "track-content-desktop autopilot next-action",
            ),
            "autopilot.next_action",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::cli_autopilot_commands;

    #[test]
    fn ten_cli_commands_have_exact_rpc_parity_and_schema_ids() {
        let commands = cli_autopilot_commands();
        let expected = [
            ("status", "autopilot.status", None),
            ("runs.list", "autopilot.runs.list", None),
            ("run.start", "autopilot.run.start", Some("autopilot-run-request.v1")),
            ("run.advance", "autopilot.run.advance", Some("autopilot-run-request.v1")),
            ("run.set_status", "autopilot.run.set_status", None),
            ("decisions.list", "autopilot.decisions.list", None),
            (
                "decisions.request",
                "autopilot.decisions.request",
                Some("autopilot-decision-request.v1"),
            ),
            (
                "decisions.resolve",
                "autopilot.decisions.resolve",
                Some("autopilot-resolve-request.v1"),
            ),
            ("decisions.dismiss", "autopilot.decisions.dismiss", None),
            ("next_action", "autopilot.next_action", None),
        ];
        assert_eq!(commands.len(), expected.len());
        for (command, (suffix, rpc, schema)) in commands.iter().zip(expected) {
            assert_eq!(command.id, format!("cli.autopilot.{suffix}"));
            assert_eq!(command.ui_rpc_equivalents, vec![rpc.to_owned()]);
            assert_eq!(command.schema_id.as_deref(), schema);
            assert_eq!(command.domain, super::Domain::Runs);
        }
        for keyword in [
            "autopilot",
            "autopilote",
            "decision",
            "validation",
            "humain",
            "copilote",
            "etape",
            "stage",
            "workflow",
            "agent",
            "choice",
            "review",
            "directive",
            "next action",
        ] {
            assert!(commands.iter().all(|command| command.keywords.iter().any(|value| value == keyword)));
        }
    }
}
