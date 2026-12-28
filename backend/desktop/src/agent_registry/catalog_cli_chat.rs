//! Entrées SSOT `agent_registry` pour le Chat multi-abonnements intégré (`chat *`).

use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel, catalog_cli::cli};

#[allow(clippy::too_many_arguments)]
fn chat_cli(
    id: &str,
    category: Category,
    title: &str,
    summary: &str,
    template: &str,
    keywords: &[&str],
    risk: RiskLevel,
    rpc: &[&str],
    next: &[&str],
    example: &str,
) -> CommandDescriptor {
    let mut desc = cli(
        id,
        Domain::Runs,
        category,
        title,
        summary,
        template,
        &[template],
        keywords,
        None,
        risk,
        HumanGate::None,
        matches!(risk, RiskLevel::Read),
        false,
        &[],
        &[],
        next,
        example,
    );
    desc.ui_rpc_equivalents = rpc.iter().map(|s| (*s).to_owned()).collect();
    desc
}

pub fn cli_chat_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use RiskLevel as R;

    vec![
        chat_cli(
            "cli.chat.status",
            Inspect,
            "Vérifier les abonnements CLI du Chat intégré",
            "Sonde les abonnements locaux (Claude Code, Codex CLI, Antigravity agy.exe) et liste tous leurs modèles réunis.",
            "chat status",
            &["chat", "abonnements", "claude", "codex", "antigravity", "agy", "modeles"],
            R::Read,
            &["chat.status", "chat.models.list", "chat.models.refresh"],
            &["cli.chat.threads", "cli.chat.send"],
            "track-content-desktop --compact chat status",
        ),
        chat_cli(
            "cli.chat.threads",
            Inspect,
            "Lister les conversations locales du Chat Studio",
            "Liste les fils SQLite persistés par projet avec fournisseur, modèle actif et brouillon.",
            "chat threads [--project-id <id>]",
            &["chat", "threads", "conversations", "historique"],
            R::Read,
            &["chat.threads.list", "chat.threads.get"],
            &["cli.chat.send"],
            "track-content-desktop --compact chat threads --project-id 00000020",
        ),
        chat_cli(
            "cli.chat.send",
            Manage,
            "Envoyer un message au Chat multi-abonnements",
            "Déclenche un tour de conversation sur l'abonnement choisi (Claude, Codex ou Antigravity) en mode Conseil ou Studio.",
            "chat send --prompt <texte> [--project-id <id>] [--thread-id <id>] [--provider <id>] [--model <id>] [--effort <low|medium|high>] [--mode <conseil|studio>]",
            &["chat", "send", "prompt", "copilote", "claude", "codex", "antigravity"],
            R::Write,
            &["chat.send"],
            &["cli.chat.cancel", "cli.chat.threads"],
            "track-content-desktop --compact chat send --project-id 00000020 --prompt \"Analyse le hook\" --mode conseil",
        ),
        chat_cli(
            "cli.chat.cancel",
            Manage,
            "Interrompre un tour de Chat en cours",
            "Termine proprement l'arbre de processus CLI enfant via Job Object Win32 (zéro orphelin).",
            "chat cancel --thread-id <id>",
            &["chat", "cancel", "stop", "interrompre"],
            R::Write,
            &["chat.cancel"],
            &["cli.chat.threads"],
            "track-content-desktop --compact chat cancel --thread-id cht_123",
        ),
    ]
}
