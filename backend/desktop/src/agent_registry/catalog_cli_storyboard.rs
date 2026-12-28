//! Entrées SSOT `agent_registry` pour les commandes `editing-studio storyboard *`.

use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel, catalog_cli::cli};

#[allow(clippy::too_many_arguments)]
fn sb_cli(
    id: &str,
    category: Category,
    title: &str,
    summary: &str,
    template: &str,
    keywords: &[&str],
    schema_id: Option<&str>,
    risk: RiskLevel,
    human_gate: HumanGate,
    rpc: &str,
    next: &[&str],
    example: &str,
) -> CommandDescriptor {
    let mut desc = cli(
        id,
        Domain::Visuals,
        category,
        title,
        summary,
        template,
        &[template],
        keywords,
        schema_id,
        risk,
        human_gate,
        matches!(risk, RiskLevel::Read),
        false,
        &[],
        &[],
        next,
        example,
    );
    desc.ui_rpc_equivalents = vec![rpc.to_owned()];
    desc
}

pub fn cli_storyboard_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use RiskLevel as R;

    vec![
        sb_cli(
            "cli.editing_studio.storyboard.state",
            Inspect,
            "Lire l'état complet du Storyboard",
            "Retourne les plans groupés (1..N vignettes, A-roll/B-roll composites), actes, remarques et statut Auto/Pause.",
            "editing-studio storyboard state <project-id> [--composition-id <id>] [--act <act-id>]",
            &["storyboard", "state", "plans", "actes", "visuels", "a-roll", "b-roll"],
            None,
            R::Read,
            HumanGate::None,
            "studio.storyboard.state",
            &["cli.editing_studio.storyboard.check", "cli.editing_studio.storyboard.render_sheet"],
            "track-content-desktop --compact editing-studio storyboard state proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.upsert_plans",
            Edit,
            "Enrichir ou regrouper les plans du Storyboard",
            "Persiste les plans (1..N vignettes sans plafond 12, aperçus composites A-roll/B-roll, foyer, mouvement, son).",
            "editing-studio storyboard upsert-plans <request.json>",
            &["storyboard", "upsert", "plans", "keyframes", "aroll", "overlay"],
            Some("storyboard-plan-upsert.v1.schema.json"),
            R::Write,
            HumanGate::None,
            "studio.storyboard.upsert_plans",
            &["cli.editing_studio.storyboard.check", "cli.editing_studio.storyboard.render_sheet"],
            "track-content-desktop --compact editing-studio storyboard upsert-plans plans.json",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.check",
            Inspect,
            "Auditer la qualité et les garde-fous du Storyboard",
            "Contrôle couverture voix, répétition formats, licences, cartes de travail bloquantes et statut Pause.",
            "editing-studio storyboard check <project-id> [--composition-id <id>] [--act <act-id>] [--for-transfer]",
            &["storyboard", "check", "audit", "working-card", "licence"],
            None,
            R::Read,
            HumanGate::None,
            "studio.storyboard.check",
            &["cli.editing_studio.storyboard.render_sheet", "cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard check proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.present",
            Review,
            "Présenter le Storyboard et signaler sa disponibilité",
            "Émet l'événement storyboard.presented et indique si la pause humaine après storyboard est activée.",
            "editing-studio storyboard present <project-id> [--composition-id <id>] [--act <act-id>]",
            &["storyboard", "present", "revue", "pause", "decision"],
            None,
            R::Write,
            HumanGate::None,
            "studio.storyboard.state",
            &["cli.editing_studio.storyboard.require_approved", "cli.editing_studio.storyboard.events"],
            "track-content-desktop --compact editing-studio storyboard present proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.events",
            Inspect,
            "Attendre ou lire les événements de revue du Storyboard",
            "Lit le flux d'événements storyboard après un numéro de séquence (avec attente bornée).",
            "editing-studio storyboard events <project-id> [--composition-id <id>] [--after <seq>] [--wait-ms <ms>]",
            &["storyboard", "events", "wait", "poll", "revue"],
            None,
            R::Read,
            HumanGate::None,
            "studio.storyboard.state",
            &["cli.editing_studio.storyboard.claim_next"],
            "track-content-desktop --compact editing-studio storyboard events proj-1 --after 0 --wait-ms 5000",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.claim_next",
            Review,
            "Réserver la prochaine remarque Storyboard à corriger",
            "Prend un bail sur la prochaine remarque humaine en attente pour éviter tout doublon entre agents.",
            "editing-studio storyboard claim-next <project-id> [--composition-id <id>] [--agent-id <id>]",
            &["storyboard", "claim", "remarque", "comment", "correction"],
            None,
            R::Write,
            HumanGate::None,
            "studio.storyboard.add_comment",
            &["cli.editing_studio.storyboard.submit"],
            "track-content-desktop --compact editing-studio storyboard claim-next proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.submit",
            Review,
            "Soumettre une correction Storyboard à vérification",
            "Passe la remarque en état À vérifier avec l'explication agent et la nouvelle empreinte.",
            "editing-studio storyboard submit <project-id> <comment-id> --explanation <text> [--agent-id <id>]",
            &["storyboard", "submit", "correction", "verify"],
            None,
            R::Write,
            HumanGate::None,
            "studio.storyboard.accept_correction",
            &["cli.editing_studio.storyboard.events"],
            "track-content-desktop --compact editing-studio storyboard submit proj-1 sbc_123 --explanation \"Titre agrandi\"",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.require_approved",
            Review,
            "Vérifier l'autorisation de poursuivre après le Storyboard",
            "Laisse continuer en mode Auto continu (défaut) ou bloque si l'interrupteur Pause après storyboard est actif sans validation humaine.",
            "editing-studio storyboard require-approved <project-id> [--composition-id <id>] [--act <act-id>]",
            &["storyboard", "require-approved", "gate", "pause", "auto"],
            None,
            R::Read,
            HumanGate::None,
            "studio.storyboard.check",
            &["cli.editing_studio.storyboard.render_sheet"],
            "track-content-desktop --compact editing-studio storyboard require-approved proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.audit_mark",
            Review,
            "Marquer les plans comme audités par l'agent",
            "Enregistre un verdict agent_audited (jamais approved ni human) après contrôle automatique et planches PNG.",
            "editing-studio storyboard audit-mark <project-id> [--composition-id <id>] [--act <act-id>] [--note <text>]",
            &["storyboard", "audit-mark", "agent-audited", "auto-audit", "revue"],
            Some("storyboard-verdict.v1.schema.json"),
            R::Write,
            HumanGate::None,
            "studio.storyboard.state",
            &["cli.editing_studio.storyboard.present", "cli.editing_studio.storyboard.require_approved"],
            "track-content-desktop --compact editing-studio storyboard audit-mark proj-1 --note \"Planches vérifiées\"",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.render_sheet",
            Render,
            "Générer les planches-contacts PNG paginées du Storyboard",
            "Produit les planches PNG 4×3 (avec cartes d'intention et aperçus composites A-roll/B-roll) pour l'auto-audit visuel agent.",
            "editing-studio storyboard render-sheet <project-id> [--composition-id <id>] [--act <act-id>] [--per-page <n>] [--width <px>]",
            &["storyboard", "render-sheet", "contact-sheet", "planche", "png", "audit"],
            Some("storyboard-sheet-request.v1.schema.json"),
            R::Render,
            HumanGate::None,
            "studio.storyboard.render_sheet",
            &["cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard render-sheet proj-1 --per-page 12",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.animatic",
            Render,
            "Construire le plan d'Animatique non destructif",
            "Assemble voix off + images composites statiques du storyboard sans modifier la timeline.",
            "editing-studio storyboard animatic <project-id> [--composition-id <id>]",
            &["storyboard", "animatic", "animatique", "rythme", "voix"],
            None,
            R::Read,
            HumanGate::None,
            "studio.storyboard.animatic_plan",
            &["cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard animatic proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.drift",
            Inspect,
            "Détecter les écarts informatifs Montage ↔ Storyboard",
            "Compare la timeline active aux plans validés sans jamais écraser les retouches humaines.",
            "editing-studio storyboard drift <project-id> [--composition-id <id>]",
            &["storyboard", "drift", "ecart", "montage", "timeline"],
            None,
            R::Read,
            HumanGate::None,
            "studio.storyboard.drift",
            &["cli.editing_studio.storyboard.state"],
            "track-content-desktop --compact editing-studio storyboard drift proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.policy",
            Manage,
            "Lire ou basculer le mode Auto continu / Pause après storyboard",
            "Consulte ou met à jour l'interrupteur pauseAfterStoryboard du projet (défaut : false = Auto continu).",
            "editing-studio storyboard policy <project-id> [--pause <true|false>]",
            &["storyboard", "policy", "pause", "auto", "continu"],
            Some("active-planner-review-policy-request.v1.schema.json"),
            R::Write,
            HumanGate::None,
            "studio.storyboard.set_pause_policy",
            &["cli.editing_studio.storyboard.require_approved"],
            "track-content-desktop --compact editing-studio storyboard policy proj-1",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::cli_storyboard_commands;

    #[test]
    fn storyboard_registry_entries_have_unique_ids_and_rpc_equivalents() {
        let items = cli_storyboard_commands();
        assert_eq!(items.len(), 13);
        let mut ids = std::collections::HashSet::new();
        for item in &items {
            assert!(ids.insert(item.id.clone()), "duplicate id {}", item.id);
            assert!(
                !item.ui_rpc_equivalents.is_empty(),
                "missing ui_rpc_equivalent for {}",
                item.id
            );
        }
    }
}
