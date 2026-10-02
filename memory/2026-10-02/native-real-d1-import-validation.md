# Validation de l’import D1 local sur copie

## Faits observés

Le 2 octobre 2026, le test Rust `migration::tests::imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts` a été exécuté contre le snapshot D1 Miniflare présent dans le dépôt, via `TRACK_CONTENT_TEST_D1_SOURCE`. Le test s’est terminé avec code 0 : un seul test exécuté, aucun échec.

## Cause confirmée

Le test réel existait mais était marqué `ignore`, donc la suite ordinaire validait seulement la fixture synthétique et ne prouvait pas que le snapshot local contenait encore les sept projets attendus ni que leurs liaisons étaient importables.

## Résolution appliquée

Le test opt-in a été lancé explicitement. Il ouvre la source en lecture seule, en fait une sauvegarde temporaire puis importe cette copie dans une base de test. Il vérifie les sept `projectId`, les sept liaisons au titre exact, le conflit local conservé comme révision, le rejeu idempotent et les empreintes inchangées de la source et de la copie. La source D1, les projets CapCut et les données de production n’ont pas été modifiés. La matrice et le README distinguent désormais ce résultat du parcours GUI encore incomplet.

## Prévention à conserver

Ne pas enlever `ignore` de la suite générale : le test dépend d’un snapshot local spécifique. Pour le rejouer explicitement, définir temporairement `TRACK_CONTENT_TEST_D1_SOURCE` vers le fichier D1 local puis lancer :

```powershell
cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts -- --ignored --nocapture
```

## Validation

Résultat observé : `1 passed; 0 failed; 0 ignored`. Le test compare lui-même les empreintes avant/après et confirme qu’elles sont identiques. Ce contrôle valide le moteur d’import sur copie, pas l’aperçu ni la confirmation dans la GUI.
