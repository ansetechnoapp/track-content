# Audit — timeline Audio vide

Date : 14 novembre 2026. Cette note distingue la validation du code de la validation visuelle.

## Résultat audité

Dans **Audio**, une composition active de durée nulle conserve sa règle et ses quatre pistes ([rendu de timeline](../../../native/track-content-desktop/src/app/editing_studio_audio_ui/timeline.rs#L56)). Sa plage vide couvre la largeur visible au zoom courant. **Ajuster** revient à 100 %. Une composition absente garde le comportement existant et n'affiche pas de timeline éditable. Aucun clip ni contenu de projet n'est créé pour remplir la vue.

L'audit a aussi corrigé le calcul de la plage après les commandes de zoom : un clic sur + ou − applique désormais immédiatement la nouvelle échelle à la largeur calculée. La valeur de zoom est bornée à 0,25–8.

## Preuves disponibles

- Le build du binaire de diagnostic GUI a réussi : `cargo build --locked --offline --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`.
- `node --check native/track-content-desktop/packaging/test-gui-snapshots.mjs` a réussi.
- `git diff --check` sur les fichiers de cette correction a réussi.
- La [fixture `audio-empty`](../../../native/track-content-desktop/src/app/app_state.rs#L3005) prépare une composition vide synthétique; le [harnais de capture](../../../native/track-content-desktop/packaging/test-gui-snapshots.mjs#L32) la sélectionne pour la surface Audio. Elle n'utilise aucun projet utilisateur.
- `rustfmt --check` passe sur `timeline.rs`. Sur `app_state.rs`, il signale uniquement l'ancien formatage de la fixture `audio-sources` (autour de la ligne 3390); ce bloc hors correction n'a pas été retouché.

## Limite visuelle

La capture PNG native de `audio-empty` n'a pas été produite dans cette session : une autre capture diagnostique détenait le verrou GUI partagé. Le build confirme que le code compile, mais ne prouve pas l'apparence en fenêtre. L'acceptation visuelle reste à faire; cette note ne prétend pas que l'interface a été inspectée après correction.
