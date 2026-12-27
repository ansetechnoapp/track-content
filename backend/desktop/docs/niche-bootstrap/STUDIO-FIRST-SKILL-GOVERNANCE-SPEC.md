# Spécification Exécutable (Lot SF1) — Durcissement Rust « Studio-First » (`verifier.rs`) & Contrat Skills

Date : 2026-12-13  
Objectif : **Rendre la loi « Zéro livrable hors Timeline » vérifiable de manière déterministe par Rust**, afin qu'aucun agent ne puisse clôturer une étape Audio ou Montage en laissant seulement des fichiers sur le disque sans les poser dans la `Composition` du Studio.

---

## 0. Règles Non Négociables & Fichiers Protégés

1. **Fichiers protégés (0 octet modifié — contrôler SHA-256 avant/après) :**
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json`
   - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
   - `scripts/bridge-watch.ps1`
   - `native/track-content-desktop/src/active_planner/tests.rs` *(NE PAS MODIFIER — garder les tests existants 100 % verts !)*
2. **Zéro `#[allow(dead_code)]`**, **0 avertissement Clippy (`-D warnings`)**, **0 fichier Rust > 200 Ko**, **0 changement UI v2 requis**.
3. **Rétrocompatibilité stricte :** ne pas modifier les checks par défaut ajoutés par `niche_forge/compiler.rs::style_checks()` afin que tous les tests existants (dont le fichier protégé `src/active_planner/tests.rs` et `benchmark_e2e_tests.rs`) restent 100 % verts sans modification. Les nouveaux checks sont activés déclarativement par les **Niche Skills** et **Project Skills** (et copiés automatiquement dans le gabarit par `compile_auto`).

---

## 1. Étape 1 — Ajouter 2 Vérificateurs Déterministes « Studio-First »

### 1.1 `native/track-content-desktop/src/niche_forge/mod.rs`
Étendre `AUTO_CHECK_KINDS` de 10 à **12** vérificateurs (mettre à jour la taille `[&str; 12]`) :
- `"composition_exists"` — vérifie qu'une vraie `Composition` SQLite existe pour le `project_id` (ou `request.composition_id`).
- `"min_audio_clip_count"` — vérifie que la `Composition` active contient au moins `N` clips audio actifs (`!disabled_clip_ids.contains(&clip.clip_id)`).

### 1.2 Schémas JSON v1 à synchroniser (vérifier toutes les occurrences de `min_clip_count` via `rg`)
Ajouter `"composition_exists"` et `"min_audio_clip_count"` dans l'enum `kind` de `autoCheck` dans chaque schéma JSON concerné :
- `native/track-content-desktop/schemas/niche-forge-skill-request.v1.schema.json`
- `native/track-content-desktop/schemas/niche-forge-template-request.v1.schema.json`
- `native/track-content-desktop/schemas/active-planner-project-skill-request.v1.schema.json`
- `native/track-content-desktop/schemas/active-planner-update-step-request.v1.schema.json`
- `native/track-content-desktop/schemas/active-planner-insert-step-request.v1.schema.json`
- `native/track-content-desktop/schemas/channel-plan-item-request.v1.schema.json`
*(Vérifier avec `rg "min_clip_count" native/track-content-desktop/schemas/` qu'aucun schéma n'est oublié.)*

### 1.3 `native/track-content-desktop/src/active_planner/verifier.rs`
1. Dans `validate_checks`:
   - `"composition_exists"` : accepte `operator == "exists"` ou `Value::Bool(true)`.
   - `"min_audio_clip_count"` : même validation que `"min_clip_count"` (`value.as_f64()` fini `>= 0.0` et `operator` dans `"eq" | "lte" | "gte"`).
2. Dans `evaluate`:
   - Inclure `"composition_exists"` et `"min_audio_clip_count"` dans la liste des `kind` qui déclenchent `load_composition(store, plan, request)?`.
3. Dans `evaluate_check`:
   - `"composition_exists"` :
     - Si `Some(comp)` : `passed = true`, `measured = json!({ "compositionId": comp.composition_id, "revision": comp.revision })`, message `"Composition Studio présente sur le projet."`.
     - Si `None` : `passed = false`, `measured = Value::Null`, message `"Aucune composition Studio trouvée : créez-la via editing-studio timeline create avant de clôturer."`.
   - `"min_audio_clip_count"` :
     - Si `None` : `passed = false`, `measured = json!(0)`, message `"Aucune composition Studio trouvée pour compter les clips audio."`.
     - Si `Some(comp)` : compter les `comp.audio_clips` dont `!comp.disabled_clip_ids.contains(&clip.clip_id)`. Comparer avec `compare(count as f64, &check.operator, threshold)`. Message clair en français incluant le nombre mesuré et la remédiation (`editing-studio timeline import-asset` + `insert-media` ou `editing-studio audio voice`).

### 1.4 Enrichir les Guides Skills Audio Globaux embarqués
Dans `native/track-content-desktop/resources/editing-studio/audio-skills/` :
- Mettre à jour `audio_normalization_lufs.md` et `audio_silence_cleaner.md` (courts, concis, UTF-8 propre) pour ajouter une section **`## Matérialisation Studio-First (Obligatoire pour les agents)`** rappelant explicitement :
  1. Vérifier/créer la composition via `editing-studio timeline list <project-id>` puis `editing-studio timeline create <req.json>`.
  2. Générer ou importer la voix via `editing-studio audio voice ...` (Voice Studio V1) ou `editing-studio timeline import-asset` + `editing-studio timeline insert-media` (`audio_kind: "voiceover"`).
  3. Synchroniser le script via `editing-studio text-audio edit` (`set_script`) pour que l'utilisateur puisse lire, couper, masquer les pistes et commenter directement dans le Studio.
  4. En cas de retour utilisateur horodaté, capitaliser la leçon via `active-planner project-skills upsert` (puis `promote` si durable).

---

## 2. Étape 2 — Tests Hors-Ligne Déterministes

Ajouter **4 tests unitaires** dans un fichier dédié (ou dans `src/active_planner/project_skills_tests.rs` s'il reste sous 40 Ko ; sinon dans un nouveau sous-module test `src/active_planner/verifier_studio_first_tests.rs` déclaré en `#[cfg(test)]` dans `src/active_planner/mod.rs`) :
1. `verifier_composition_exists_fails_without_composition_and_passes_after_save`
2. `verifier_min_audio_clip_count_blocks_empty_timeline_and_ignores_disabled_clips`
3. `verifier_min_audio_clip_count_passes_when_active_voiceover_clip_is_on_timeline`
4. `schemas_accept_composition_exists_and_min_audio_clip_count_checks`

---

## 3. Étape 3 — Portes de Validation Séquentielles

1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **PASS (0 warning)**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` → **PASS**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2` → **PASS**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2` → **PASS**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2` → **PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **PASS** *(met à jour `target/debug/track-content-desktop.exe`)*
8. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (6/6, FAIL: 0, WARN: 0)**

---

## 4. Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu concis dans :
`native/track-content-desktop/docs/niche-bootstrap/STUDIO-FIRST-SKILL-GOVERNANCE-REPORT.md`
(fichiers modifiés/créés + tailles exactes, vérification SHA-256 des 10 fichiers protégés, 0 `#[allow(dead_code)]`, tableau des 8 portes de validation).
