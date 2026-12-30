use super::catalog_cli::cli;
use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel};

const KEYWORDS: &[&str] = &[
    "niche",
    "forge",
    "style",
    "golden",
    "exemple",
    "skills",
    "groupe",
    "chaines",
    "youtube",
    "batch",
    "synthese",
    "multi-createurs",
    "gabarit",
    "plan",
    "template",
    "bootstrap",
    "factory",
    "dna",
    "petit agent",
];

const BATCH: &str = "niche-forge-channels-batch.v1";
const STYLE: &str = "niche-forge-style-request.v1";
const GOLDEN: &str = "niche-forge-golden-example-request.v1";
const SKILL: &str = "niche-forge-skill-request.v1";
const TEMPLATE: &str = "niche-forge-template-request.v1";
const BOOTSTRAP: &str = "niche-forge-bootstrap-request.v1";

/// `(id, rpc, catégorie, titre, résumé, gabarit, alias, schéma, risque, idempotent, suite, exemple)`.
type Row = (
    &'static str,
    &'static str,
    Category,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    RiskLevel,
    bool,
    &'static str,
    &'static str,
);

fn rows() -> Vec<Row> {
    use Category::{Inspect, Manage};
    use RiskLevel::{Read, Write};
    vec![
        ("cli.niche_forge.summary", "niche_forge.summary", Inspect, "Résumé de la Forge de niche", "Compte les créateurs, le style, les skills et le gabarit de la niche active.", "niche-forge summary [--channel-id <id>]", "niche-forge summary", None, Read, true, "cli.niche_forge.study_pack", "track-content-desktop niche-forge summary"),
        ("cli.niche_forge.study_pack", "niche_forge.study_pack", Inspect, "Dossier d'étude multi-créateurs", "Agrège créateurs, meilleures vidéos non-Shorts et patterns de la niche en un appel.", "niche-forge study-pack [--channel-id <id>] [--max-videos-per-creator <n>] [--window-days <n>] [--include-stale]", "niche-forge study-pack", None, Read, true, "cli.niche_forge.style.save", "track-content-desktop niche-forge study-pack --max-videos-per-creator 8 --window-days 180"),
        ("cli.niche_forge.channels.import_batch", "niche_forge.channels.import_batch", Manage, "Importer un groupe de chaînes", "Colle d'un coup des liens de chaînes YouTube pour constituer le groupe de la niche, avec classement optionnel par pôle (referenceTier, marketLang, cadenceTargetDays).", "niche-forge channels import-batch <request.json>", "niche-forge channels import-batch", Some(BATCH), Write, true, "cli.niche_forge.study_pack", "track-content-desktop niche-forge channels import-batch batch.json"),
        ("cli.niche_forge.style.get", "niche_forge.style.get", Inspect, "Lire le style de niche", "Affiche le Style Personnalisé synthétisé pour la niche.", "niche-forge style get [--channel-id <id>]", "niche-forge style get", None, Read, true, "cli.niche_forge.style.save", "track-content-desktop niche-forge style get"),
        ("cli.niche_forge.style.save", "niche_forge.style.save", Manage, "Enregistrer le style de niche", "Sauvegarde la synthèse multi-créateurs (6 axes bornés, version incrémentée).", "niche-forge style save <request.json>", "niche-forge style save", Some(STYLE), Write, false, "cli.niche_forge.sync_dna", "track-content-desktop niche-forge style save style.json"),
        ("cli.niche_forge.style.golden_list", "niche_forge.style.golden_list", Inspect, "Lister les exemples visuels (Golden Examples)", "Liste l'index léger (max 6) des exemples visuels de référence épinglés sur le style de la niche.", "niche-forge style golden-list [--channel-id <id>]", "niche-forge style golden-list", None, Read, true, "cli.niche_forge.style.golden_show", "track-content-desktop niche-forge style golden-list"),
        ("cli.niche_forge.style.golden_show", "niche_forge.style.golden_show", Inspect, "Consulter un exemple visuel de style", "Retourne les chemins disque (frame.png, recipe.json) et la recette nettoyée d'un Golden Example à la demande.", "niche-forge style golden-show <example-id> [--channel-id <id>]", "niche-forge style golden-show", None, Read, true, "cli.niche_forge.style.golden_list", "track-content-desktop niche-forge style golden-show hero_stat_01"),
        ("cli.niche_forge.style.golden_save", "niche_forge.style.golden_save", Manage, "Épingler un exemple visuel au style", "Copie une capture PNG et une recette LiveScene nettoyée sur disque puis met à jour l'index Golden Examples (max 6).", "niche-forge style golden-save <request.json>", "niche-forge style golden-save", Some(GOLDEN), Write, true, "cli.niche_forge.style.golden_list", "track-content-desktop niche-forge style golden-save golden.json"),
        ("cli.niche_forge.style.golden_delete", "niche_forge.style.golden_delete", Manage, "Supprimer un exemple visuel du style", "Supprime un Golden Example de l'index SQLite et retire son dossier disque.", "niche-forge style golden-delete <example-id> [--channel-id <id>]", "niche-forge style golden-delete", None, Write, false, "cli.niche_forge.style.golden_list", "track-content-desktop niche-forge style golden-delete hero_stat_01"),
        ("cli.niche_forge.skills.list", "niche_forge.skills.list", Inspect, "Lister les Niche Skills", "Liste les skills exécutables de la niche, filtrables par phase.", "niche-forge skills list [--channel-id <id>] [--phase <phase>] [--enabled-only]", "niche-forge skills list", None, Read, true, "cli.niche_forge.skills.upsert", "track-content-desktop niche-forge skills list --enabled-only"),
        ("cli.niche_forge.skills.upsert", "niche_forge.skills.upsert", Manage, "Créer ou mettre à jour un Niche Skill", "Upsert idempotent par slug d'un skill borné pour petit agent.", "niche-forge skills upsert <request.json>", "niche-forge skills upsert", Some(SKILL), Write, true, "cli.niche_forge.template.compile", "track-content-desktop niche-forge skills upsert skill.json"),
        ("cli.niche_forge.skills.delete", "niche_forge.skills.delete", Manage, "Supprimer un Niche Skill", "Supprime un skill de la niche active.", "niche-forge skills delete <skill-id>", "niche-forge skills delete", None, Write, false, "cli.niche_forge.skills.list", "track-content-desktop niche-forge skills delete skl_id"),
        ("cli.niche_forge.template.get", "niche_forge.template.get", Inspect, "Lire le gabarit de plan", "Affiche le Gabarit de Plan compilé de la niche.", "niche-forge template get [--channel-id <id>]", "niche-forge template get", None, Read, true, "cli.niche_forge.template.compile", "track-content-desktop niche-forge template get"),
        ("cli.niche_forge.template.compile", "niche_forge.template.compile", Manage, "Compiler le gabarit de plan", "Compile le plan à 19 étapes (auto) ou personnalisé lié aux skills et au style.", "niche-forge template compile [<request.json>]", "niche-forge template compile", Some(TEMPLATE), Write, false, "cli.niche_forge.pack.export", "track-content-desktop niche-forge template compile"),
        ("cli.niche_forge.bootstrap", "niche_forge.bootstrap", Manage, "Créer une niche complète", "Crée ou réutilise une chaîne, importe ses références et configure style, skills, gabarit et plan en une requête.", "niche-forge bootstrap <niche-pack.json>", "niche-forge bootstrap", Some(BOOTSTRAP), Write, true, "cli.niche_forge.summary", "track-content-desktop niche-forge bootstrap niche-pack.json"),
        ("cli.niche_forge.pack.export", "niche_forge.pack.export", Inspect, "Exporter le pack de niche", "Exporte style, skills et gabarit de la niche en un JSON.", "niche-forge pack export [--channel-id <id>]", "niche-forge pack export", None, Read, true, "cli.niche_forge.summary", "track-content-desktop niche-forge pack export"),
        ("cli.niche_forge.sync_dna", "niche_forge.sync_dna", Manage, "Synchroniser l'ADN de la niche", "Projette style et skills actifs dans l'ADN de la chaîne workspace.", "niche-forge sync-dna", "niche-forge sync-dna", None, Write, true, "cli.niche_forge.template.compile", "track-content-desktop niche-forge sync-dna"),
    ]
}

pub fn cli_niche_forge_commands() -> Vec<CommandDescriptor> {
    rows()
        .into_iter()
        .map(
            |(id, rpc, category, title, summary, template, alias, schema, risk, idem, next, example)| {
                let mut command = cli(
                    id,
                    Domain::Runs,
                    category,
                    title,
                    summary,
                    template,
                    &[alias],
                    KEYWORDS,
                    schema,
                    risk,
                    HumanGate::None,
                    idem,
                    false,
                    &[],
                    &[],
                    &[next],
                    example,
                );
                command.ui_rpc_equivalents = vec![rpc.to_owned()];
                command
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn niche_forge_catalog_matches_seventeen_rpc_equivalents_and_schemas() {
        let commands = cli_niche_forge_commands();
        let expected = rows();
        assert_eq!(commands.len(), 17);
        for (command, row) in commands.iter().zip(&expected) {
            assert_eq!(command.id, row.0);
            assert_eq!(command.ui_rpc_equivalents, vec![row.1.to_owned()]);
            assert_eq!(command.schema_id.as_deref(), row.7);
            assert_eq!(command.domain, Domain::Runs);
            assert!(command.id.starts_with("cli.niche_forge."));
            assert!(command.ui_rpc_equivalents[0].starts_with("niche_forge."));
            assert!(KEYWORDS.iter().all(|word| command.keywords.iter().any(|k| k == word)));
        }
        let schemas: Vec<_> = commands.iter().filter_map(|c| c.schema_id.as_deref()).collect();
        assert_eq!(schemas, [BATCH, STYLE, GOLDEN, SKILL, TEMPLATE, BOOTSTRAP]);
    }
}
