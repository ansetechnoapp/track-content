# Import réel de la base D1 locale sur une copie

## Contexte

Le 1er octobre 2026, l’import D1 natif était couvert par des fixtures synthétiques et la base locale réelle avait été prévisualisée en lecture seule, sans jamais appliquer l’import. La validation demandée devait porter sur une copie isolée.

## Symptôme observé

La mémoire précédente attestait un aperçu de sept projets et sept liaisons sûres, mais aucune preuve de bout en bout ne montrait l’application, la conservation d’un conflit et le rejeu idempotent avec les données locales réelles.

## Cause confirmée

Il manquait un test reproductible opt-in capable de prendre un instantané SQLite cohérent du D1 local et de l’importer dans un profil Desktop temporaire sans écrire sur la base source.

## Résolution

Ajout dans `native/track-content-desktop/src/migration.rs` du test ignoré `imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts`. Il exige `TRACK_CONTENT_TEST_D1_SOURCE`, ouvre le D1 en lecture seule, crée une copie via l’API SQLite Backup, injecte dans le profil Desktop temporaire une révision locale divergente pour l’un des sept projets, puis exécute aperçu, import et rejeu.

## Prévention

Pour retester la base locale réelle, définir `TRACK_CONTENT_TEST_D1_SOURCE` vers l’unique fichier Miniflare D1 et lancer :

```powershell
cargo test --manifest-path native/track-content-desktop/Cargo.toml --locked imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts -- --ignored --nocapture
```

Le test est ignoré par défaut; il ne rend pas l’écriture D1 accessible à la CLI de production. Toute validation réelle continue de cibler une sauvegarde et un profil Desktop jetables.

## Validation

- Le précontrôle trouve sept projets, six nouveaux, un conflit local visible, sept liaisons exactes et aucune liaison bloquée.
- L’import donne six projets insérés, une révision D1 ajoutée au projet en conflit, sept liaisons ajoutées et un conflit conservé.
- Les `projectId` correspondent exactement; pour chaque liaison, `draftId`, titre Studio et titre CapCut correspondent à la source.
- Le rejeu renvoie `idempotent_replay` et conserve les comptes à 7 projets, 8 révisions et 7 liaisons.
- Les empreintes du D1 original et de la copie restent identiques avant et après l’import.
- Test opt-in réel : 1/1 réussi. Suite Rust standard : 85 réussis, 1 ignoré.

## Limites

La copie et le profil Desktop temporaires ont été supprimés par le test. L’archive navigateur réelle de l’ancien poste et l’import des dossiers et exécutions existants restent à valider séparément; leurs tests actuels utilisent des fixtures.
