# L4 — Extraction de la persistance des révisions projet

## Faits observés

- `storage.rs` regroupait la lecture et l’écriture des révisions projet avec l’implémentation d’autres responsabilités de `Database`.
- Le bloc extrait comprenait `load_project_revision`, `save_project_revision`, `save_project_revision_and_operation` et le helper privé `save_project_revision_inner`.
- Les méthodes existantes utilisent la connexion de `Database`; le module fils peut la réutiliser avec la visibilité `pub(crate)` actuelle.
- Les tests de régression proches vérifient les révisions immuables, le rejet d’une révision obsolète et l’absence d’écriture lorsque le contrôle de révision échoue.

## Cause et risque

La cause traitée est structurelle : la persistance des révisions partageait un fichier avec de nombreux autres chemins de stockage. Le déplacement sans changement de corps isole cette responsabilité, tout en gardant les transactions et leurs invariants visibles au même endroit.

## Résolution appliquée

- Ajout de `src/storage/project_revisions.rs` et déclaration du module privé dans `storage.rs`.
- Déplacement des quatre méthodes sans changer leurs signatures, leurs appelants, le schéma ou les migrations.
- Préservation de la transaction `Immediate`, de la validation de révision attendue, du retour idempotent pour un contenu identique et de l’écriture atomique de l’opération liée.
- `Database` reste la façade utilisée par le reste du binaire.

## Prévention à conserver

- Extraire les prochaines responsabilités de stockage par cohésion, une tranche à la fois.
- Ne pas déplacer une écriture hors de sa transaction ni contourner le contrôle de révision.
- Garder les appelants et les tests de contrat comme preuve que la façade ne change pas.

## Validation

- `cargo check --locked --jobs 2` : réussi; cinq avertissements `dead_code` déjà présents dans d’autres modules.
- `cargo test --locked --jobs 2` : 206 réussis, 0 échec, 1 ignoré, 207 découverts.
- `rustfmt --edition 2024 --check` sur le module extrait : réussi.
- `git diff --check` : réussi; Git affiche des avertissements de conversion LF/CRLF sur des fichiers suivis.
- `cargo fmt -- --check` global : échoue sur des écarts de formatage dans plusieurs modules préexistants. La déclaration de module introduite pour L3 a été remise dans l’ordre rustfmt; les autres écarts ne sont pas liés à L4 et ne sont pas reformattés ici.

## Limites

Aucune migration, base métier ou donnée de projet n’a été modifiée. Le test D1 ignoré n’a pas été exécuté. Clippy n’est pas disponible dans le toolchain présent, comme consigné dans la référence de réforme.
