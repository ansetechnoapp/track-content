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
    rpc: Option<&str>,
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
    if let Some(rpc_method) = rpc {
        desc.ui_rpc_equivalents = vec![rpc_method.to_owned()];
    }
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
            "Retourne les plans groupés (1..N vignettes, A-roll/B-roll composites), actes, remarques et mode Auto/Hook/Pause.",
            "editing-studio storyboard state <project-id> [--composition-id <id>] [--act <act-id>]",
            &[
                "storyboard", "state", "plans", "actes", "visuels", "a-roll", "b-roll",
                "planifier visuels", "liste de plans", "decoupage",
            ],
            None,
            R::Read,
            HumanGate::None,
            Some("studio.storyboard.state"),
            &["cli.editing_studio.storyboard.check", "cli.editing_studio.storyboard.render_sheet"],
            "track-content-desktop --compact editing-studio storyboard state proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.upsert_plans",
            Edit,
            "Enrichir ou regrouper les plans du Storyboard (Porte A / Porte B)",
            "Persiste les plans (intentions, foyers, matières, 1..N vignettes sans plafond 12, aperçus composites A-roll/B-roll, mouvement, son).",
            "editing-studio storyboard upsert-plans <request.json>",
            &[
                "storyboard", "upsert", "plans", "keyframes", "aroll", "overlay",
                "planifier visuels", "liste de plans", "decoupage", "porte a",
            ],
            Some("storyboard-plan-upsert.v1.schema.json"),
            R::Write,
            HumanGate::None,
            Some("studio.storyboard.upsert_plans"),
            &["cli.editing_studio.storyboard.check", "cli.editing_studio.storyboard.render_sheet"],
            "track-content-desktop --compact editing-studio storyboard upsert-plans plans.json",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.check",
            Inspect,
            "Auditer la qualité et les garde-fous du Storyboard",
            "Contrôle couverture voix, répétition formats, licences, cartes de travail bloquantes, Porte A/B et statut Pause.",
            "editing-studio storyboard check <project-id> [--composition-id <id>] [--act <act-id>] [--for-transfer] [--gate-a|--gate-b]",
            &[
                "storyboard", "check", "audit", "working-card", "licence",
                "porte a", "porte b", "couverture", "hook",
            ],
            None,
            R::Read,
            HumanGate::None,
            Some("studio.storyboard.check"),
            &["cli.editing_studio.storyboard.render_sheet", "cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard check proj-1 --for-transfer",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.present",
            Review,
            "Présenter le Storyboard et ouvrir une carte de décision si pause active",
            "Émet storyboard.presented, crée une carte review_segment vers l'Animatique si la pause est active et retourne le statut prêt-à-monter.",
            "editing-studio storyboard present <project-id> [--composition-id <id>] [--act <act-id>]",
            &["storyboard", "present", "revue", "pause", "decision", "animatique"],
            None,
            R::Write,
            HumanGate::None,
            Some("studio.storyboard.present"),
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
            None,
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
            None,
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
            None,
            &["cli.editing_studio.storyboard.events"],
            "track-content-desktop --compact editing-studio storyboard submit proj-1 sbc_123 --explanation \"Titre agrandi\"",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.require_approved",
            Review,
            "Vérifier l'autorisation de poursuivre après le Storyboard",
            "Laisse continuer en mode Auto continu (off) ou bloque si le mode hook_only / full_board attend une validation humaine.",
            "editing-studio storyboard require-approved <project-id> [--composition-id <id>] [--act <act-id>]",
            &["storyboard", "require-approved", "gate", "pause", "auto", "hook"],
            None,
            R::Read,
            HumanGate::None,
            Some("studio.storyboard.check"),
            &["cli.editing_studio.storyboard.render_sheet"],
            "track-content-desktop --compact editing-studio storyboard require-approved proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.audit_mark",
            Review,
            "Marquer les plans comme audités par l'agent (après planche PNG fraîche)",
            "Enregistre un verdict agent_audited lié à l'empreinte courante (jamais approved/human). Exige une planche PNG fraîche générée par render-sheet.",
            "editing-studio storyboard audit-mark <project-id> [--composition-id <id>] [--act <act-id>] [--note <text>]",
            &[
                "storyboard", "audit-mark", "agent-audited", "auto-audit", "revue",
                "test muet", "lookbook", "porte b",
            ],
            Some("storyboard-verdict.v1.schema.json"),
            R::Write,
            HumanGate::None,
            None,
            &["cli.editing_studio.storyboard.present", "cli.editing_studio.storyboard.require_approved"],
            "track-content-desktop --compact editing-studio storyboard audit-mark proj-1 --note \"Muet:OK Rythme:OK Lookbook:OK\"",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.render_sheet",
            Render,
            "Générer les planches-contacts PNG paginées du Storyboard",
            "Produit les planches PNG 4×3 multi-ratios (16:9 / 9:16 / 1:1) à bandeau 64 px versionnées hash8 pour l'auto-audit visuel agent.",
            "editing-studio storyboard render-sheet <project-id> [--composition-id <id>] [--act <act-id>] [--per-page <n>] [--width <px>]",
            &[
                "storyboard", "render-sheet", "contact-sheet", "planche", "planche contact",
                "png", "audit", "test muet",
            ],
            Some("storyboard-sheet-request.v1.schema.json"),
            R::Render,
            HumanGate::None,
            Some("studio.storyboard.render_sheet"),
            &["cli.editing_studio.storyboard.audit_mark", "cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard render-sheet proj-1 --per-page 12 --width 1920",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.export_zip",
            Render,
            "Exporter toutes les images du Storyboard en archive ZIP",
            "Empaquette toutes les images des plans du storyboard (images/001_*.png...) et storyboard-manifest.json dans un ZIP partageable avant assemblage.",
            "editing-studio storyboard export-zip <project-id> [--composition-id <id>] [--act <act-id>] [--out <path.zip>] [--width <px>]",
            &[
                "storyboard", "export-zip", "zip", "export", "partager", "images", "revue",
            ],
            None,
            R::Render,
            HumanGate::None,
            Some("studio.storyboard.export_zip"),
            &["cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard export-zip proj-1 --width 960",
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
            Some("studio.storyboard.animatic_plan"),
            &["cli.editing_studio.storyboard.present"],
            "track-content-desktop --compact editing-studio storyboard animatic proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.drift",
            Inspect,
            "Détecter les écarts informatifs Montage ↔ Storyboard",
            "Compare la timeline active aux plans validés ou audités sans jamais écraser les retouches humaines.",
            "editing-studio storyboard drift <project-id> [--composition-id <id>]",
            &["storyboard", "drift", "ecart", "ecart montage", "montage", "timeline"],
            None,
            R::Read,
            HumanGate::None,
            Some("studio.storyboard.drift"),
            &["cli.editing_studio.storyboard.state"],
            "track-content-desktop --compact editing-studio storyboard drift proj-1",
        ),
        sb_cli(
            "cli.editing_studio.storyboard.policy",
            Manage,
            "Lire ou basculer la politique de pause du storyboard",
            "Consulte ou met à jour storyboardPauseMode (off | hook_only | full_board). Toute modification CLI exige --user-authorization.",
            "editing-studio storyboard policy <project-id> [--pause <true|false>|--mode <off|hook_only|full_board>] [--user-authorization <raison>]",
            &["storyboard", "policy", "pause", "auto", "continu", "full_board"],
            Some("active-planner-review-policy-request.v1.schema.json"),
            R::Write,
            HumanGate::ExplicitAuthorization,
            Some("studio.storyboard.set_pause_policy"),
            &["cli.editing_studio.storyboard.require_approved"],
            "track-content-desktop --compact editing-studio storyboard policy proj-1",
        ),
        sb_cli(
            "cli.editing_studio.voice_image.check",
            Inspect,
            "Vérifier que l'écran montre ce que la voix dit",
            "Contrat par phrase, média prévu à l'écran, regard sans le texte. Liste chaque écart avec son instant.",
            "editing-studio voice-image check <project-id> [--composition-id <id>]",
            &["voix", "image", "voice-image", "correspondance", "contrat", "montre", "dit"],
            None,
            R::Read,
            HumanGate::None,
            None,
            &["cli.editing_studio.voice_image.look"],
            "track-content-desktop --compact editing-studio voice-image check proj-1",
        ),
        sb_cli(
            "cli.editing_studio.voice_image.look",
            Review,
            "Faire décrire les images montées par un regard gratuit et indépendant",
            "Envoie les vignettes sans le texte à Gemini gratuit (accord requis), puis compare au contrat et à la voix.",
            "editing-studio voice-image look <project-id> [--composition-id <id>]",
            &["voix", "image", "voice-image", "regard", "gemini", "verifier"],
            None,
            R::Write,
            HumanGate::None,
            None,
            &["cli.editing_studio.voice_image.check"],
            "track-content-desktop --compact editing-studio voice-image look proj-1",
        ),
        sb_cli(
            "cli.editing_studio.voice_image.capture",
            Render,
            "Rendre les planches à l'aveugle (codes mélangés)",
            "Vraies images de la timeline, sans sous-titres ni texte de la voix, à décrire avec voice-image observe.",
            "editing-studio voice-image capture <project-id> [--composition-id <id>]",
            &["voix", "image", "voice-image", "planche", "aveugle"],
            None,
            R::Render,
            HumanGate::None,
            None,
            &["cli.editing_studio.voice_image.observe"],
            "track-content-desktop --compact editing-studio voice-image capture proj-1",
        ),
        sb_cli(
            "cli.editing_studio.voice_image.observe",
            Review,
            "Enregistrer la description des planches à l'aveugle",
            "Chaque vignette doit être décrite (objects, action, logos, text). Le rapport marque ce regard comme non indépendant.",
            "editing-studio voice-image observe <request.json>",
            &["voix", "image", "voice-image", "decrire", "observe"],
            Some("voice-image-observe.v1.schema.json"),
            R::Write,
            HumanGate::None,
            None,
            &["cli.editing_studio.voice_image.check"],
            "track-content-desktop --compact editing-studio voice-image observe request.json",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::cli_storyboard_commands;
    use crate::agent_registry::HumanGate;

    #[test]
    fn storyboard_registry_entries_have_unique_ids_and_accurate_rpc_equivalents() {
        let items = cli_storyboard_commands();
        assert_eq!(items.len(), 18);
        let mut ids = std::collections::HashSet::new();
        for item in &items {
            assert!(ids.insert(item.id.clone()), "duplicate id {}", item.id);
        }
        let by_id = |needle: &str| {
            items
                .iter()
                .find(|i| i.id == needle)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            by_id("cli.editing_studio.storyboard.present").ui_rpc_equivalents,
            vec!["studio.storyboard.present"]
        );
        assert_eq!(
            by_id("cli.editing_studio.storyboard.export_zip").ui_rpc_equivalents,
            vec!["studio.storyboard.export_zip"]
        );
        assert!(by_id("cli.editing_studio.storyboard.events").ui_rpc_equivalents.is_empty());
        assert!(by_id("cli.editing_studio.storyboard.claim_next").ui_rpc_equivalents.is_empty());
        assert!(by_id("cli.editing_studio.storyboard.submit").ui_rpc_equivalents.is_empty());
        assert!(by_id("cli.editing_studio.storyboard.audit_mark").ui_rpc_equivalents.is_empty());
        assert_eq!(
            by_id("cli.editing_studio.storyboard.policy").human_gate,
            HumanGate::ExplicitAuthorization
        );
    }
}
