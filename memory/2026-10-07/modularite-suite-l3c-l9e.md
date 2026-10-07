# Suite de modularité — état Rust et shell `/tools`

Date : 7 octobre 2026.

## Constat

La règle transversale de modularité est maintenant documentée dans `memory/agents/09-modularite.md` et reliée depuis les index du dépôt. Ce lot a poursuivi les deux zones les plus concentrées déjà cartographiées : `TrackContentApp` en Rust et `UnifiedStudioShell` dans l’application web.

Après les extractions Rust précédentes, `app.rs` mesurait 3 547 lignes et portait encore 353 champs directs. Les modules UI utilisaient des imports globaux `use super::*`, ce qui masquait leurs dépendances. L’état projet/import et les opérations plan/run restaient aussi dans le module de construction de l’application. Côté `/tools`, le shell rassemblait encore les vues, leur routeur et la synchronisation du catalogue média malgré les premières extractions.

## Changements appliqués

- **Rust L3c :** les 353 champs de `TrackContentApp` sont regroupés dans 20 états de domaine, avec 20 champs laissés à la racine. Les références des 4 591 accès directs et 515 accès multilignes ont été reroutées vers leur propriétaire. Les 20 sous-modules de `src/app/` ont des imports explicites. Aucun état métier supplémentaire n’a été créé.
- **Rust L3d–L3e :** les 7 opérations projet/registre/import sont dans `app/project_state.rs`; les 11 opérations de plan, worker, historique et revue sont dans `app/run_state.rs`. `app_state.rs` conserve les types d’état, leur construction et les diagnostics; il est passé de 1 911 à 1 380 lignes. `app.rs` compte 3 551 lignes et le dossier `app/` 27 fichiers.
- **Catalogue `/tools` :** le routeur `StudioTool` a une branche exhaustive vérifiée avec `never`; un nouvel ID sans workspace provoquera un diagnostic TypeScript.
- **Présentations `/tools` :** navigation, dashboard et en-tête sont des composants autonomes à props explicites. Le routeur et la préparation de contexte sont dans `studio-tool-workspace.tsx`. La taille observée de `unified-studio-shell.tsx` est de 638 lignes.
- **Cycle de vie `/tools` :** la route et la session, la réconciliation CapCut et le catalogue média ont des hooks dédiés (`use-studio-route-lifecycle.ts`, `use-capcut-project-reconciliation.ts`, `use-tool-media-catalog-sync.ts`). Le cycle Desktop était déjà isolé dans `use-tools-desktop-lifecycle.ts`. Les gardes, annulations, erreurs et relances ont été déplacées avec chaque flux.
- Les consignes de modularité et les plans Rust/Web ont été mis à jour avec les tâches restantes.

## Validation

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi sans avertissement après l’extraction des coordinations; `rustfmt --edition 2024 --check native/track-content-desktop/src/app.rs` passe récursivement. Aucun test Rust n’a été relancé pour cette réorganisation structurelle.
- `pnpm exec eslint` sur le shell et ses nouveaux modules, y compris les trois hooks L9e, a réussi sans avertissement.
- `pnpm run typecheck` a passé après l’extraction URL/session. Le dernier contrôle, après la réconciliation CapCut, échoue uniquement sur `TS2304: Cannot find name 'getMocapFrameState'` dans `app/domain/mocap-stickman-hyperframes/markup.ts:53`; les erreurs Remotion d’un contrôle antérieur ne sont plus présentes. Aucun diagnostic TypeScript ne vise les nouveaux modules `/tools`.
- `git diff --check` passe; Git affiche seulement ses avertissements de normalisation LF/CRLF pour les nombreux fichiers déjà modifiés. Aucun navigateur ni parcours visuel n’a été testé.

## Reste à traiter

- **L9e :** les extractions sont faites; valider restauration, navigation arrière/avant, changements projet/brouillon, persistance et événements Desktop. L’exposition et la récupération owner-wide des runs actifs orphelins restent aussi à résoudre sans fermer une opération encore active.
- **État Rust :** `app_state.rs` fait encore 1 380 lignes, surtout les états de domaine et leur initialisation; examiner ses responsabilités restantes avant toute extraction supplémentaire.
- **Autres frontières :** reprendre les points de concentration restants de la référence de réforme, notamment le stockage et les domaines encore volumineux, après actualisation de leurs tailles et responsabilités.
- Corriger l’erreur `getMocapFrameState` du module HyperFrames indépendant avant de considérer la compilation TypeScript globale comme verte; exécuter alors les vérifications fonctionnelles et l’observation visuelle prévues par les plans.
