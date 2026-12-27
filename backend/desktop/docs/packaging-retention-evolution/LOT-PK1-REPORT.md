# LOT-PK1 — Rapport d'implémentation (Packaging & Boucle Rétention)

Date : 2026-12-21
Spec : [LOT-PK1-SPEC.md](LOT-PK1-SPEC.md)
Base : HEAD `806f7e49`, branche `main` (changements non commités)

## 1. Périmètre livré

| Volet | Livrable | Statut |
|---|---|---|
| A. Audit packaging | `src/editing_studio/packaging_audit.rs` (fonction pure `audit_packaging` + résolution SQLite `audit_packaging_from_db`) | Livré |
| A. CLI | `editing-studio packaging audit` (`supervision::run_packaging`, dispatch `agent_cli/mod.rs`, `COMMANDS`) | Livré |
| A. RPC | `studio.packaging.audit` (`studio_x7_ops.rs`, dispatch `studio_dispatch.rs`, lecture seule `guard.rs::READ_METHODS`) | Livré |
| A. Contrat | `schemas/studio-packaging-audit-request.v1.schema.json`, enregistré dans `agent_cli/schemas.rs`, entrée `cli.editing_studio.packaging.audit` ↔ `studio.packaging.audit` dans `catalog_cli_studio_ext.rs` | Livré |
| B. Simulateur feed | `FrameReviewFeedSimulatorModal.svelte` (3 mises en page, thème clair/sombre, Squint Test, titre simulé, fermeture Escape) | Livré |
| B. Composer | Boutons `Aperçu Feed` et `Audit Packaging`, bandeau compact score/verdict/findings dans `FrameReviewThumbnailComposer.svelte` | Livré |
| C. Hook 0–5 s | `EARLY_HOOK_WINDOW_SEC = 5.0`, détection `SLOW_OPENING_HOOK` (`retention_audit.rs`), pénalité −10 sur `hook_score` | Livré |
| C. Verrou | `packaging_audit_ready` : `AUTO_CHECK_KINDS` 23 → 24, 6 schémas de parité, validation (`verifier.rs`), évaluation (`verifier/quality.rs`) | Livré |
| C. Schéma | `transitionOut` (string, maxLength 64, optionnel) dans `visual-shot-list.v1.schema.json` | Livré |
| Doc | `resources/editing-studio/workflow-skills/thumbnail_studio_subject_cutout.md` (commande, étapes 5 à 7, critères) | Livré |
| Parité | `parity_contract_tests.rs` : 3 nouveaux chemins attendus | Livré |

## 2. Décisions d'interprétation (à valider)

La spec donne les entrées `recent_thumbnail_concepts` et `badge` de l'audit, mais aucune règle de score pour elles. Deux règles minimales ont été ajoutées pour les consommer. Elles ne figurent pas dans la liste de la spec :

- `BADGE_REDUNDANT` (avertissement, −5) : le badge ne contient que des mots déjà présents dans la miniature ou le titre.
- `CHANNEL_THUMBNAIL_REPETITION` (avertissement, −10) : la miniature reprend un concept récent de la chaîne (Jaccard ≥ 65 % sur mots significatifs).

Autres choix :

- Une entrée de `recent_titles` identique au titre courant est ignorée (évite de se compter soi-même).
- Une table SQLite absente (`active_plans`, `niche_style_profiles`, `channel_plan_items`, `projects`) signifie « aucun historique » au lieu d'une erreur.
- Le `packaging_audit_ready` de l'étape utilise `>=` sur le seuil (75 par défaut) et exige `blocker_count == 0`, comme écrit dans la spec ; l'opérateur du contrôle n'est pas utilisé.
- Le texte de la pénalité `SLOW_OPENING_HOOK` et la suggestion de commande sont en français, comme les autres hotspots.

## 3. Points signalés, non traités

- **Schéma hors parité :** `schemas/niche-forge-bootstrap-request.v1.schema.json` porte la même énumération de `kind` (sans `packaging_audit_ready`). Il n'est pas dans la liste des 6 schémas de parité de la spec, il n'a donc pas été modifié. Il faudra l'aligner si ce schéma sert à valider des contrôles.
- **Artefacts de build suivis par git :** le gate a régénéré `resources/ui-v2/dist/` (hachages d'assets changés, anciens fichiers supprimés). Ces fichiers apparaissent dans `git status`. Décision de commit à prendre séparément.
- **Rapport du gate :** `docs/maintenance-gate-report.md` a été réécrit par le gate (et copié sur le pont Drive). C'est un effet attendu du gate.

## 4. Validation (passe unique)

### 4.1 Pré-contrôles

- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **0 erreur**, 3 avertissements préexistants dans des fichiers non modifiés (GovernanceDecisionInbox, FrameDesignCanvasStage, CreatorsRadarManageDrawer). Le `pnpm check` a été relancé après une correction CSS (`line-clamp`).
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests` : **0 erreur, 0 avertissement** (EXIT 0).

### 4.2 Porte de maintenance unique

Commande : `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` (100 % des cœurs logiques, 8 threads).

| # | Contrôle | Statut | Détail |
|---|---|---|---|
| 1 | Workspace Hygiene | PASS | Aucun résidu, aucun problème .ps1 non-ASCII |
| 2 | Modularity Budget | PASS | Rust >200 Ko : 0 · Rust 100–200 Ko : 15 · UI v2 >45 Ko : 0 |
| 3 | Cargo Check | PASS | 0 erreur (`--workspace --bins --tests`) |
| 4 | Cargo Clippy (`-D warnings`) | PASS | 0 avertissement |
| 5 | Cargo Test | PASS | 265 + 121 (1 ignoré) + 1038 + 344 (2 ignorés) + 344 (2 ignorés) + 7 : 0 échec |
| 6 | UI v2 (check & build) | PASS | 0 erreur svelte-check · entrée 77 Ko (limite 205 Ko) |

**Overall Status : PASS (FAIL: 0, WARN: 0)**

### 4.3 Build debug et smoke tests CLI

Build : `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : EXIT 0 (profil dev).

Smoke 1 — `editing-studio packaging audit --title "n8n vs Make vs Zapier : le test sur 10 000 taches" --thumbnail-headline "10x MOINS CHER"` : EXIT 0

```json
{"blockerCount":0,"findings":[],"maxRecentTitleSimilarityPct":0,"maxThumbnailWords":4,"ok":true,"packagingScore":100,"thumbnailWordCount":3,"titleCharCount":49,"titleThumbnailOverlapPct":0,"verdict":"Prêt pour publication","warningCount":0}
```

Smoke 2 — `agent search "packaging audit" --limit 5` : EXIT 0, la sortie contient `cli.editing_studio.packaging.audit`.

Smoke 3 — `agent schema studio-packaging-audit-request.v1` : EXIT 0, la sortie commence par `{"filename":"studio-packaging-audit-request.v1.schema.json","id":"studio-packaging-audit-request.v1",…`.

### 4.4 Tests unitaires ajoutés (5)

| Fichier | Test | Résultat |
|---|---|---|
| `packaging_audit.rs` | `packaging_audit_passes_clean_complementary_title_and_thumbnail` | PASS (porte, étape 5) |
| `packaging_audit.rs` | `packaging_audit_flags_word_overflow_mobile_truncation_and_title_thumbnail_duplicate` | PASS |
| `packaging_audit.rs` | `packaging_audit_detects_channel_title_repetition_and_repeated_opening` | PASS |
| `retention_audit.rs` | `retention_audit_flags_slow_opening_hook_in_first_5_seconds` | PASS |
| `verifier/quality.rs` | `quality_checks_enforce_packaging_audit_ready_pass_and_fail` | PASS |

Les 5 tests sont inclus dans les 2119 tests passés de la porte (étape 5 : 265 + 121 + 1038 + 344 + 344 + 7).

## 5. Intégrité des fichiers protégés

`git diff --name-only` ne liste **aucun** fichier protégé de la section 2 :

- `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `resources/ui-v2/pnpm-lock.yaml` : intacts.
- `src/storage/mod.rs`, `browser-runtime/**`, `scripts/bridge-watch.ps1` : intacts.
- `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `StudioFrameReviewView.svelte` : sources intacts. Ces trois noms n'apparaissent dans le diff que comme assets hachés de `resources/ui-v2/dist/`, régénérés par le build du gate.
- Aucun `#[allow(dead_code)]` ni `#[allow(clippy::…)]` dans les fichiers Rust touchés.
- Aucun `std::process::Command::new` ajouté.
- Aucune couleur codée en dur dans les nouveaux styles : la modale n'utilise que des tokens ; les 16 variables `--yt-*` (thème clair et sombre du simulateur) ont été ajoutées à `tokens.css`.

## 6. Tailles (octets, fichiers créés ou modifiés, hors `dist/`)

Limites de la spec : `packaging_audit.rs` ≤ 16 Ko (16 384 o) ; modale ≤ 14 Ko ; composer < 24 Ko ; aucun fichier Rust > 200 Ko.

| Fichier | Octets |
|---|---|
| `src/editing_studio/packaging_audit.rs` (créé) | 16 373 |
| `schemas/studio-packaging-audit-request.v1.schema.json` (créé) | 592 |
| `resources/ui-v2/src/components/studio/frame-review/FrameReviewFeedSimulatorModal.svelte` (créé) | 11 769 |
| `resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte` | 23 072 |
| `resources/ui-v2/src/styles/tokens.css` | 6 013 |
| `resources/editing-studio/workflow-skills/thumbnail_studio_subject_cutout.md` | 3 277 |
| `schemas/active-planner-insert-step-request.v1.schema.json` | 2 405 |
| `schemas/active-planner-project-skill-request.v1.schema.json` | 2 675 |
| `schemas/active-planner-update-step-request.v1.schema.json` | 2 426 |
| `schemas/channel-plan-item-request.v1.schema.json` | 4 359 |
| `schemas/niche-forge-skill-request.v1.schema.json` | 2 598 |
| `schemas/niche-forge-template-request.v1.schema.json` | 2 636 |
| `schemas/visual-shot-list.v1.schema.json` | 3 566 |
| `src/active_planner/verifier.rs` | 32 713 |
| `src/active_planner/verifier/quality.rs` | 36 670 |
| `src/agent_cli/editing_studio.rs` | 63 280 |
| `src/agent_cli/editing_studio/supervision.rs` | 6 068 |
| `src/agent_cli/mod.rs` | 73 644 |
| `src/agent_cli/schemas.rs` | 42 643 |
| `src/agent_registry/catalog_cli_studio_ext.rs` | 51 915 |
| `src/editing_studio/mod.rs` | 15 256 |
| `src/editing_studio/retention_audit.rs` | 23 195 |
| `src/niche_forge/mod.rs` | 12 412 |
| `src/ui_bridge/handlers/studio_dispatch.rs` | 23 890 |
| `src/ui_bridge/parity_contract_tests.rs` | 30 927 |
| `src/ui_bridge/studio_x7_ops.rs` | 5 465 |
| `src/workspace_leases/guard.rs` | 8 058 |
| `docs/packaging-retention-evolution/LOT-PK1-REPORT.md` (ce fichier) | — |

Note : `agent_cli/mod.rs`, `agent_cli/editing_studio.rs` et `parity_contract_tests.rs` dépassent 16 Ko mais sont bien en dessous de la limite de 200 Ko. Ils ne sont pas dans le périmètre de la limite de 16 Ko.

## 7. Processus

- Mode 100 % Code-Only respecté pendant l'écriture : aucun `cargo`, `pnpm` ni gate avant la section 5.
- Les commandes `cargo` ont tourné à 100 % des cœurs (aucun `--jobs`) ; le build de validation est en profil dev, sans débridage release.
- Une passe `pnpm check` supplémentaire a été faite après une correction CSS mineure (`line-clamp`) avant la porte.
