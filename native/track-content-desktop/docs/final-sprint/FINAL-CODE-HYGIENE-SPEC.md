# FINAL-CODE-HYGIENE-SPEC — Lot Final 1 : Découpage `src/storage.rs` (< 170 Ko), Synchro Docs, Console Bridge & Clôture Qualité 6/6

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-15  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/final-sprint/FINAL-CODE-HYGIENE-REPORT.md`

---

## 0. Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET)

- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`

**Contraintes strictes :**
- `0 #[allow(dead_code)]` ajouté, `0` nouvelle dépendance, `0` fichier Rust > 200 Ko (`204 800` o), `0` fichier UI v2 > 45 Ko (`46 080` o).
- Ne pas toucher aux fichiers de production dans `project/00000017/` ni committer `Ecran/` ou `Ecran.zip`.

---

## 1. Étape 1 — Extraction Modulaire de `src/storage.rs` (198,7 Ko → ~148 Ko)

1. Créer `native/track-content-desktop/src/storage/schema_migrations.rs` en extrayant de `native/track-content-desktop/src/storage.rs` (sans modifier aucune requête SQL ni aucun comportement) :
   - La création du schéma initial et toutes les migrations `v4 → v18` actuellement situées dans `Database::open_at` juste après `maintenance::apply_runtime_pragmas(&connection, current_schema_version == 0)?;` et juste avant `Ok(Self { connection })`, exposées via :
     ```rust
     pub(super) fn initialize_schema(
         connection: &mut Connection,
         current_schema_version: i64,
     ) -> Result<(), String>
     ```
   - Les 4 helpers privés de migration en bas de `src/storage.rs` :
     - `ensure_worker_pid_column`
     - `ensure_project_id_column`
     - `ensure_nullable_project_registry_draft_id`
     - `migrate_script_visual_documents_per_chronology`
2. Dans `native/track-content-desktop/src/storage.rs` :
   - Déclarer `mod schema_migrations;` juste après `mod project_revisions;`.
   - Remplacer le bloc extrait dans `open_at` par :
     `schema_migrations::initialize_schema(&mut connection, current_schema_version)?;`
   - Retirer les 4 helpers déplacés et tout import devenu inutilisé.
3. Vérifier les tailles :
   - `native/track-content-desktop/src/storage.rs` **strictement < 170 000 octets** (attendu ~148 000 o).
   - `native/track-content-desktop/src/storage/schema_migrations.rs` **strictement < 70 000 octets** (attendu ~55 000 o).
4. Enregistrer `"src/storage/schema_migrations.rs"` dans `expected_paths` de `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`.

---

## 2. Étape 2 — Mise à Jour de `docs/maintenance-roadmap.md` & Silence Console `bridge-watch.ps1`

1. Mettre à jour `native/track-content-desktop/docs/maintenance-roadmap.md` pour refléter l'état réel au 2026-12-15 :
   - Ajouter un encart de clôture en tête indiquant que l'éradication `egui` (E1–E2), Agent-First (A1/S1–S2/U1/C1–C4), Stage Director (D1–D4), Multi-Chaînes/Autopilote/Planificateur/Skills (N1–N4, F1–F4, R1–R4), Voice Studio (V1–V2), Co-Édition (W1–W2), Studio UX (UX1–UX3) et l'extraction `src/storage/schema_migrations.rs` sont terminés (**0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko, 0 warning Clippy, 0 erreur et 0 warning `svelte-check`**).
   - Retirer les anciens fichiers `egui` supprimés (`src/app/*`) de la liste des monolithes restants.
2. Vérifier dans `scripts/bridge-watch.ps1` s'il reste un appel `Invoke-BundlePruning` sans `| Out-Null` (qui provoquait les 2 lignes `Bundles / Backups` dans la console). Si oui, ajouter `| Out-Null` dessus et vérifier **0 octet non-ASCII** + **0 erreur AST PowerShell** (`Parser::ParseFile`). *(Ne pas tuer ni redémarrer le watcher en cours : la modification s'appliquera proprement au prochain redémarrage.)*

---

## 3. Étape 3 — Portes de Validation Séquentielles (`--jobs 2`, jamais en parallèle)

Exécuter dans cet ordre exact jusqu'au code retour `0` sur chaque porte :

1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **code `0` (0 warning)**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 storage::` → **code `0` (100 % PASS)**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **code `0` (3/3 PASS)**
4. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code `0`** *(binaire debug frais prêt pour le Lot Final 2)*
5. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **code `0` (`PASS`, `FAIL: 0, WARN: 0`, `Rust >200KB: 0`, `UI v2 >45KB: 0`, `0` erreur et `0` warning `svelte-check`)**

---

## 4. Étape 4 — Rapport & Commit Propre (Hors `Ecran/` et `Ecran.zip`)

1. Écrire le compte-rendu concis dans `native/track-content-desktop/docs/final-sprint/FINAL-CODE-HYGIENE-REPORT.md` contenant :
   - Tailles exactes en octets avant/après de `src/storage.rs` et `src/storage/schema_migrations.rs`.
   - Résultats exacts des 5 portes de validation (codes retour + compteurs).
   - Confirmation que les 8 fichiers protégés (§0) sont intacts.
2. Figer le jalon technique en commit propre (sans `Ecran/`, `Ecran.zip` ni médias temporaires) :
   ```powershell
   git add native/ scripts/bridge-watch.ps1
   git commit -m "refactor(storage): extract schema_migrations (<150KB), fix rev1 registry heal and update maintenance docs"
   ```
   Consigner le hash court du commit final dans `FINAL-CODE-HYGIENE-REPORT.md` (ou avant commit si le rapport est inclus dans le commit).
