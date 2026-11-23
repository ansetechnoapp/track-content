# Correction des avertissements Cargo de Visuels

## Constat

Le journal `cargo run` fourni le 22 novembre ne contient pas d’erreur de compilation; il se termine avec 59 avertissements `dead_code`. La plupart concernaient les modules de timeline de Visuels et leur état, tous déclarés sans appel depuis le rendu de la page. Trois méthodes d’entretien du séquenceur d’images étaient également utilisées uniquement dans des tests; la constante de thème correspondante à un style local était redondante.

## Cause confirmée

`render_script_visuals_body` réservait une hauteur de timeline mais appelait encore l’ancien panneau de composition. Le nouveau rendu synchronisé — règle, script/passages, waveform voix, placements visuels, aperçu PiP et commandes — n’était donc jamais construit. Rust propageait le code mort à ses fonctions, constantes et champs d’état. Les méthodes de séquenceur n’étaient pas reliées aux mutations qui retirent un conteneur, une piste ou une source média.

## Résolution

- Raccorder `timeline::render` à la zone réservée de Visuels et laisser cette timeline conserver sa propre hauteur.
- Utiliser la méthode de suppression du séquenceur lors de sa décomposition; supprimer aussi les séquenceurs liés à une piste supprimée et libérer les slots qui pointent vers une source retirée.
- Réutiliser la constante de thème dans l’inspecteur du séquenceur plutôt qu’une copie locale.
- Ne pas masquer ces diagnostics avec un `allow(dead_code)` global.

## Prévention

À l’ajout d’un module UI, raccorder son rendu à la surface propriétaire avant de le déclarer terminé. Pour toute nouvelle entité de Composition, relier les mutations de retrait aux chemins transactionnels de suppression de piste, de clip et de média.

## Validation et limites

- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le bail partagé (4 096 Mio, 2 threads) sans avertissement.
- `git diff --check` passe. Git émet des avis de conversion LF/CRLF sur des fichiers déjà modifiés du workspace; aucun défaut d’espacement n’est signalé.
- Aucun test n’a été exécuté. La fenêtre Desktop, le comportement des commandes et le nouveau rendu de timeline n’ont pas été vérifiés visuellement; la validation porte sur la compilation.
