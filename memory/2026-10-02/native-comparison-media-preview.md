# Aperçus audio et intro du module Comparaison

## Contexte

Le 2 octobre 2026, après l’aperçu vidéo A/B, la vérification de parité a confirmé que Comparaison ne lisait ni la vidéo d’introduction ni la piste audio facultative dans Desktop.

## Symptôme observé

Les sources vidéo A/B disposaient déjà d’un lecteur egui; l’interface n’offrait pas d’action correspondante pour l’intro motion importée ou l’audio de comparaison importé.

## Cause confirmée

`start_comparison_preview` excluait la cible `Intro`, et le panneau de préécoute audio partagé n’était rendu que dans Historique et Audacity. Le module n’avait aucun lien entre cette préécoute et la piste audio de sa fiche.

## Résolution

- Le lecteur vidéo contrôlé accepte maintenant A, B et Intro, avec vérification SHA-256 via le worker d’artefacts Desktop.
- Le module propose la préécoute de la piste audio après import dans Desktop; l’empreinte est revalidée avant conversion FFmpeg en PCM WAV temporaire.
- Le lecteur partage les contrôles intégrés Desktop; changement de projet, chemin ou SHA-256 invalide la lecture et un résultat tardif est supprimé.
- Le smoke de paquet vérifie désormais les entrées de catalogue correspondant au registre média et aux aperçus.
- Le catalogue, le README et la matrice de parité précisent ces capacités, tout en conservant la création CapCut et l’historique complet comme écarts ouverts.

## Prévention

Les fichiers prévisualisés doivent être des copies gérées par Desktop; ne pas lire directement une source externe. Lier tout résultat asynchrone au `projectId`, au chemin et au SHA-256 sélectionnés au démarrage, puis le rejeter si l’un change.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 115 réussis, 0 échec, 1 ignoré. Tests couvrant les cibles vidéo A/B/Intro, le refus d’une cible audio dans le lecteur vidéo, la présence d’un projet/chemin/hash valides pour l’audio et le rejet d’un résultat si projet, chemin ou hash changent.
- `git diff --check` ne relève pas d’erreur d’espacement; Git affiche seulement les avertissements LF→CRLF habituels du workspace Windows.
- Le paquet r18 passe le smoke GUI/SQLite/CLI et les scénarios CapCut synthétiques; les boutons d’aperçu n’ont pas été actionnés visuellement. Aucun projet CapCut réel n’a été ouvert ou modifié.

## Limites

L’écoute se limite au média audio importé (source ≤200 Mio, aperçu ≤300 s, cache ≤64 Mio selon le convertisseur existant). Le code est inclus dans le paquet r18; le raccordement à l’écriture CapCut append-only et la parité complète `/tools` restent ouverts.
