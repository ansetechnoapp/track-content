//! Entrées SSOT `agent_registry` pour les 5 commandes `editing-studio visual-formats *`.

use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel, catalog_cli::cli};

fn vf_cli(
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

pub fn cli_visual_formats_commands() -> Vec<CommandDescriptor> {
    use Category::*;
    use RiskLevel as R;

    vec![
        vf_cli(
            "cli.editing_studio.visual_formats.list",
            Discover,
            "Lister le Registre Vivant de Formats Visuels",
            "Fusionne les 36 formats built-ins multi-domaines et les formats custom SQLite.",
            "editing-studio visual-formats list [--domain <d>] [--family <f>] [--intent <i>] [--maturity <m>]",
            &["visual-formats", "list", "catalog", "formats", "multi-domain"],
            None,
            R::Read,
            HumanGate::None,
            "studio.visual_formats.list",
            &["cli.editing_studio.visual_formats.recommend"],
            "track-content-desktop --compact editing-studio visual-formats list",
        ),
        vf_cli(
            "cli.editing_studio.visual_formats.show",
            Inspect,
            "Inspecter un Format Visuel du Registre",
            "Retourne la fiche complète, les recettes Track Content et la maturité d'un formatId.",
            "editing-studio visual-formats show <format-id>",
            &["visual-formats", "show", "recipe", "inspect"],
            None,
            R::Read,
            HumanGate::None,
            "studio.visual_formats.show",
            &["cli.editing_studio.visual_formats.recommend"],
            "track-content-desktop --compact editing-studio visual-formats show press_clipping_highlight",
        ),
        vf_cli(
            "cli.editing_studio.visual_formats.recommend",
            Discover,
            "Recommander les Meilleurs Formats Visuels",
            "Classe les formats par intention, domaine, ratio, budget 0 € et anti-monotonie.",
            "editing-studio visual-formats recommend --intent <i> [--domain <d>] [--aspect <16:9|9:16|1:1>] [--recent <id1,id2>] [--limit <n>] [--allow-ai]",
            &["visual-formats", "recommend", "shot-list", "director", "anti-repeat"],
            None,
            R::Read,
            HumanGate::None,
            "studio.visual_formats.recommend",
            &["cli.editing_studio.visual_formats.show"],
            "track-content-desktop --compact editing-studio visual-formats recommend --intent compare_evaluate --domain product_review_comparison",
        ),
        vf_cli(
            "cli.editing_studio.visual_formats.upsert",
            Edit,
            "Ajouter ou Enrichir un Format Visuel Custom",
            "Persiste un format découvert (ex. Creators Radar) ou un override dans studio_custom_visual_formats.",
            "editing-studio visual-formats upsert <request.json>",
            &["visual-formats", "upsert", "custom", "radar", "register"],
            Some("visual-format-upsert.v1.schema.json"),
            R::Write,
            HumanGate::None,
            "studio.visual_formats.upsert",
            &["cli.editing_studio.visual_formats.list"],
            "track-content-desktop --compact editing-studio visual-formats upsert request.json",
        ),
        vf_cli(
            "cli.editing_studio.visual_formats.delete",
            Manage,
            "Supprimer un Format Visuel Custom",
            "Supprime uniquement un override ou format custom SQLite (refuse les 36 built-ins).",
            "editing-studio visual-formats delete <format-id> --confirm",
            &["visual-formats", "delete", "remove", "custom"],
            None,
            R::Destructive,
            HumanGate::ConfirmFlag,
            "studio.visual_formats.delete",
            &["cli.editing_studio.visual_formats.list"],
            "track-content-desktop --compact editing-studio visual-formats delete my_custom_format --confirm",
        ),
    ]
}
