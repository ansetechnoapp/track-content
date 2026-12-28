# LOT-1-SPEC — Fiabilisation du Socle Storyboard (Lots 0→4) & Planches-Contacts Lisibles Multi-Ratios

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-28  
> **Plan parent :** `backend/desktop/docs/storyboard-agent-logic/MASTER-PLAN.md`  
> **Base vérifiée :** `main` @ `c874eddc`  
> **Rapport obligatoire en fin de lot :** `backend/desktop/docs/storyboard-agent-logic/LOT-1-REPORT.md`

---

## 0. Périmètre, Fichiers Cibles & Garde-fous

### Objectif du Lot SB1
Corriger les **6 failles réelles du socle Lots 0→4** (révélées par `STORYBOARD-AGENT-LOGIC-LOCAL-OPINION.md`) et améliorer la lisibilité multimodale des planches-contacts PNG (ratios `16:9` / `9:16` / `1:1` + bandeau enrichi 64 px + traçabilité SQLite) afin que les `autoChecks` bloquants du Lot SB2 s'appuient sur un socle 100 % fiable et impossible à tricher.

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié)
- `backend/desktop/Cargo.toml`
- `backend/desktop/Cargo.lock`
- `frontend/desktop-ui/package.json`
- `frontend/desktop-ui/pnpm-lock.yaml`
- `backend/desktop/src/storage/mod.rs` *(ne pas incrémenter `CURRENT_SCHEMA_VERSION = 18`)*
- `scripts/bridge-watch.ps1`

### Fichiers exacts à modifier (8 fichiers Backend/Schémas, 0 modification Frontend en SB1)
1. `backend/desktop/src/editing_studio/storyboard/mod.rs`
2. `backend/desktop/src/editing_studio/storyboard/store.rs`
3. `backend/desktop/src/editing_studio/storyboard/sheet.rs`
4. `backend/desktop/src/editing_studio/storyboard/check.rs`
5. `backend/desktop/src/ui_bridge/studio_storyboard.rs`
6. `backend/desktop/src/agent_cli/editing_studio/storyboard.rs`
7. `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs`
8. `backend/desktop/schemas/ui-rpc-methods.v1.json`
*(Plus les tests unitaires dédiés dans `backend/desktop/src/editing_studio/storyboard/tests.rs` et `backend/desktop/src/agent_cli/editing_studio/storyboard.rs`.)*

---

## Tâche 1 — Unifier la résolution par défaut de `composition_id` (fin des partitions `"main"` orphelines)

### Problème vérifié (`c874eddc`)
- `ui_bridge/studio_storyboard.rs:86-94` résout `composition_id == None` vers `compositions.first()` (souvent un UUID réel), avec repli `"main"` uniquement s'il n'existe aucune composition.
- À l'inverse, `agent_cli/editing_studio/storyboard.rs` code en dur `"main"` dans `cmd_upsert_plans` (`:102`), `cmd_events` (`:163`) et `cmd_claim_next` (`:186`). Résultat : quand un agent appelle `upsert-plans` ou `claim-next` sans `--composition-id`, il écrit/lit une partition `"main"` invisible dans l'UI.

### Implémentation requise
1. Dans `backend/desktop/src/ui_bridge/studio_storyboard.rs`, extraire et exposer un helper public :
   ```rust
   pub fn resolve_effective_composition_id(
       project_id: &str,
       composition_id: Option<&str>,
   ) -> Result<String, String>
   ```
   qui utilise exactement la même logique que `load_context` : ouvre `StudioStore`, cherche `composition_id` dans `list_compositions(project_id)`, retombe sur `compositions.first()`, puis sur `composition_id` fourni, et enfin sur `"main"` seulement si le projet n'a aucune composition. Réutiliser cette logique dans `load_context`.
2. Dans `backend/desktop/src/agent_cli/editing_studio/storyboard.rs`, remplacer les 3 `unwrap_or("main")` / `unwrap_or_else(|| "main".to_owned())` (`cmd_upsert_plans`, `cmd_events`, `cmd_claim_next`) par un appel à `resolve_effective_composition_id(project_id, explicit_comp_id.as_deref())?`.
3. Conserver le comportement existant si un `composition_id` explicite est fourni ou si aucune composition n'existe encore dans le projet (retombe proprement sur `"main"`).

---

## Tâche 2 — Fermer le contournement CLI sur `policy --pause` et aligner `gate` dans `ui-rpc-methods.v1.json`

### Problème vérifié (`c874eddc`)
- `schemas/ui-rpc-methods.v1.json:477` protège `studio.storyboard.set_pause_policy` avec `"gate": "user_decision"`, mais `agent_cli/editing_studio/storyboard.rs:348-356` permet à n'importe quel agent d'exécuter `editing-studio storyboard policy <id> --pause false` sans aucune autorisation humaine.
- `schemas/ui-rpc-methods.v1.json:475` omet `"gate": "user_decision"` sur `studio.storyboard.reopen_comment`.

### Implémentation requise
1. Dans `backend/desktop/src/agent_cli/editing_studio/storyboard.rs` :
   - Mettre à jour la signature dans `COMMANDS` :
     `"editing-studio storyboard policy <project-id> [--pause <true|false> --user-authorization <raison>]"`
   - Dans `cmd_policy` : dès que `--pause` est fourni et **modifie** l'état courant (et obligatoirement dès que `enabled == false`), exiger `--user-authorization <texte>` non vide (après `trim()`). En son absence, retourner une erreur explicite préfixée par **`USER_AUTHORIZATION_REQUIRED:`** indiquant que seul l'utilisateur humain peut désactiver ou modifier la pause après storyboard (cohérent avec `agent_cli/editing_studio/script_visuals.rs` et `agent_cli/desktop_rpc.rs`).
   - En lecture seule (sans `--pause`), `editing-studio storyboard policy <project-id>` reste libre.
2. Dans `backend/desktop/schemas/ui-rpc-methods.v1.json`, ajouter `"gate": "user_decision"` sur `studio.storyboard.reopen_comment` (vérifier la cohérence avec `parity_contract_tests.rs`).
3. Dans `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs`, marquer `cli.editing_studio.storyboard.policy` avec le `HumanGate` approprié (`HumanGate::UserDecision` ou le variant existant utilisé pour les décisions utilisateur dans `agent_registry`).

---

## Tâche 3 — Invalider `agent_audited` par empreinte SHA-256 (`storyboard/mod.rs`)

### Problème vérifié (`c874eddc`)
- Dans `backend/desktop/src/editing_studio/storyboard/mod.rs:948-958`, `human_v` vérifie `hv.plan_fingerprint == plan.fingerprint`, mais la branche `agent_v` ne compare **pas** `av.plan_fingerprint == plan.fingerprint`. Dès qu'un plan a été audité une fois, le modifier ne remet jamais son statut à `"unreviewed"`.

### Implémentation requise
1. Dans `backend/desktop/src/editing_studio/storyboard/mod.rs` (dans `derive_plans_from_document`) :
   - Pour `hesitant` via verdict agent : vérifier `av.verdict == "hesitant" && av.plan_fingerprint == plan.fingerprint` (tout en conservant `!plan.hesitation_note.trim().is_empty()` comme source active tant que la note d'hésitation n'est pas effacée).
   - Pour `agent_audited` : exiger strictement `agent_v.is_some_and(|av| av.verdict == "agent_audited" && av.plan_fingerprint == plan.fingerprint)`.
2. Ajouter dans `backend/desktop/src/editing_studio/storyboard/mod.rs` une fonction pure déterministe :
   ```rust
   pub fn compute_plans_aggregate_hash(
       plans: &[StoryboardPlanView],
       act_filter: Option<&str>,
   ) -> String
   ```
   qui calcule le SHA-256 hexadécimal sur la liste triée par `(sequence, plan_id)` des plans filtrés (`act_filter.is_none_or(|a| a == "all" || p.act_id == a)`), en hachant pour chaque plan `plan_id`, `fingerprint`, `start_us`, `end_us`. Retourner une chaîne stable même si la tranche est vide (`sha256("empty")`).

---

## Tâche 4 — Réparer `detect_montage_drift` en mode `Auto continu` (`storyboard/check.rs`)

### Problème vérifié (`c874eddc`)
- `backend/desktop/src/editing_studio/storyboard/check.rs:275-277` exécute `if !plan.human_approved { continue; }`. Par défaut (`pause_after_storyboard == false`), aucun plan n'est `human_approved`, donc `editing-studio storyboard drift` renvoie systématiquement `[]`.

### Implémentation requise
1. Dans `backend/desktop/src/editing_studio/storyboard/check.rs::detect_montage_drift` :
   - Remplacer `if !plan.human_approved { continue; }` par :
     ```rust
     let is_tracked = plan.human_approved || plan.approval_status == "agent_audited";
     if !is_tracked {
         continue;
     }
     ```
   - Adapter légèrement le libellé des messages selon `plan.human_approved` (« validé au storyboard ») vs `agent_audited` (« audité au storyboard ») pour rester 100 % honnête sur l'origine du statut (un audit agent n'est jamais présenté comme une validation humaine).

---

## Tâche 5 — Traçabilité SQLite des planches-contacts, nom versionné `hash8`, bandeau 64 px & ratios réels (`sheet.rs` + `store.rs`) + `audit-mark` conditionnel

### Problèmes vérifiés (`c874eddc`)
- `sheet.rs:106-108` fige `label_h = 44` et `tile_h = tile_w * 9 / 16` (écrasant les Shorts `9:16` et les formats `1:1`), et n'affiche ni la durée du plan, ni l'acte, ni `intent`/`focus` quand un média existe, ni un badge `HOOK` / `?` / `✎ N`.
- `sheet.rs:180-188` écrase toujours `storyboard_sheet_{composition_id}_p{:02}.png` sans aucune trace SQLite, et `cmd_audit_mark` (`agent_cli/editing_studio/storyboard.rs:233-253`) enregistre `agent_audited` même sans planche PNG générée ni check valide.

### Implémentation requise
1. **Persistance SQLite dans `backend/desktop/src/editing_studio/storyboard/store.rs`** *(0 edit `storage/mod.rs`)* :
   - Ajouter dans `ensure_schema()` :
     ```sql
     CREATE TABLE IF NOT EXISTS storyboard_sheet_renders (
         render_id TEXT PRIMARY KEY,
         project_id TEXT NOT NULL,
         composition_id TEXT NOT NULL,
         act_scope TEXT NOT NULL,
         plan_fingerprints_hash TEXT NOT NULL,
         page_count INTEGER NOT NULL,
         pages_json TEXT NOT NULL,
         rendered_at_ms INTEGER NOT NULL
     );
     CREATE INDEX IF NOT EXISTS idx_storyboard_sheet_renders_lookup
         ON storyboard_sheet_renders(project_id, composition_id, act_scope, rendered_at_ms DESC);
     ```
   - Exposer une struct `StoryboardSheetRenderRecord` et 2 méthodes sur `StoryboardStore` :
     - `record_sheet_render(&mut self, project_id: &str, composition_id: &str, act_scope: &str, plan_fingerprints_hash: &str, report: &StoryboardSheetReport) -> Result<StoryboardSheetRenderRecord, String>`
     - `latest_fresh_sheet_render(&self, project_id: &str, composition_id: &str, act_scope: &str, expected_hash: &str) -> Result<Option<StoryboardSheetRenderRecord>, String>` qui vérifie à la fois la correspondance de `plan_fingerprints_hash == expected_hash` **et** que tous les `output_path` listés dans `pages_json` existent réellement sur disque (`Path::new(&p).is_file()`).
     - Bonus propre : si `act_scope != "all"`, `latest_fresh_sheet_render` accepte aussi un rendu frais de portée `"all"` dont le hash de la portée globale ou les `plan_ids` couvrent l'acte demandé uniquement si l'empreinte des plans de cet acte n'a pas changé (ou stocker `plan_fingerprints_map_json` / `plan_fingerprints_hash` pour vérif simple et exacte : si `act_scope == "all"` compare `expected_hash`, si `act_scope` est un acte spécifique compare d'abord `act_scope` puis un rendu `"all"` dont tous les `(plan_id, fingerprint)` de l'acte correspondent).
2. **Planches-contacts améliorées dans `backend/desktop/src/editing_studio/storyboard/sheet.rs`** :
   - Ajouter un champ optionnel ou paramètre `aspect_ratio: &str` (`"16:9" | "9:16" | "1:1"`) sur `render_storyboard_sheets` (ou `render_storyboard_sheets_with_ratio` si nécessaire pour préserver la signature existante — vérifier tous les appelants : `agent_cli/editing_studio/storyboard.rs`, `ui_bridge/studio_storyboard.rs`, `storyboard/tests.rs` ; il n'y en a que 3, donc mettre à jour proprement le paramètre `aspect_ratio: &str` partout).
   - Calculer `tile_h` selon `aspect_ratio` :
     - `"9:16"` → `tile_h = ((tile_w as f64 * 16.0 / 9.0).round() as u32).clamp(160, 720)` (avec `cols = if per_page <= 6 { 3 } else { 4 }` et un `tile_w` adapté pour que la planche reste lisible et ne dépasse pas une hauteur absurde).
     - `"1:1"` → `tile_h = tile_w`.
     - défaut `"16:9"` → `tile_h = ((tile_w as f64 * 9.0 / 16.0).round() as u32).max(90)`.
   - Passer `label_h` de `44` à `64` px et dessiner **3 lignes lisibles** :
     - Ligne 1 (`y + 4`, bold, 12 px) : `#{seq:02} · {mm:ss} ({dur:.1}s) · {act_id} · [{format_or_medium}]` + badges `[HOOK]` si `plan.start_us < 30_000_000`, `[?]` si `!plan.hesitation_note.trim().is_empty() || plan.approval_status == "hesitant"`, `[✎{n}]` si `plan.open_comment_count > 0`, + statut (`OK | AUDIT | HESITE | A REVOIR | NON RELU`).
     - Ligne 2 (`y + 24`, 11 px) : résumé `intent` / `focus` (toujours rendu même quand un média est présent, repli `"Intention à préciser"` si vide).
     - Ligne 3 (`y + 42`, 11 px) : extrait `narration_excerpt` tronqué proprement.
   - Nommer chaque PNG avec le préfixe `hash8` (8 premiers caractères de `plan_fingerprints_hash`) :
     `storyboard_sheet_{composition_id}_{hash8}_p{:02}.png`
   - Inclure `plan_fingerprints_hash: String` dans `StoryboardSheetReport` (`#[serde(rename_all = "camelCase")]`).
   - Ajouter un commentaire concis près du repli `#[cfg(not(target_os = "windows"))]` (`:562-575`) documentant la limite textuelle non-Windows.
3. **Enregistrement automatique du rendu** :
   - Appeler `sb.record_sheet_render(...)` dans `agent_cli/editing_studio/storyboard.rs::cmd_render_sheet` **et** dans `ui_bridge/studio_storyboard.rs` (`"studio.storyboard.render_sheet"`).
4. **`audit-mark` strictement conditionnel dans `agent_cli/editing_studio/storyboard.rs::cmd_audit_mark`** :
   - Extraire la validation dans un helper testable `validate_and_audit_mark_plans(...)` :
     1. Filtrer les plans ciblés (`act_id`). Refuser (`STORYBOARD_EMPTY:`) si 0 plan ciblé.
     2. Exécuter `evaluate_storyboard(&mut scoped_plans, act_id.as_deref(), state.pause_after_storyboard, false)` : refuser (`STORYBOARD_AUDIT_BLOCKED:`) s'il existe des `errors` bloquantes (`TIMING_OVERLAP`, etc.).
     3. Calculer `expected_hash = compute_plans_aggregate_hash(&state.plans, act_id.as_deref())` et vérifier `sb.latest_fresh_sheet_render(project_id, &state.composition_id, act_scope, &expected_hash)?`. Si `None`, refuser avec le code explicite :
        **`SHEET_MISSING_OR_STALE: génère d'abord une planche-contact PNG fraîche via \`editing-studio storyboard render-sheet <project-id>\` avant \`audit-mark\`.`**
     4. Seulement si tout est vert, appeler `audit_mark_plans(...)` et retourner `{ ok: true, markedCount, planFingerprintsHash, sheetRenderId }`.

---

## Tâche 6 — Garde `approve_act` / `approve_all` / `set_verdict(approved)` & Parité `catalog_cli_storyboard.rs`

### Problèmes vérifiés (`c874eddc`)
- `ui_bridge/studio_storyboard.rs:345-423` permet d'approuver (`approved`) des plans qui portent encore `is_working_card == true` ou un média sans `rights_declared`.
- `agent_registry/catalog_cli_storyboard.rs:95,112,129,146,163,180` pointe 6 commandes CLI vers des `ui_rpc_equivalents` inexacts (ex. `present` → `studio.storyboard.state` au lieu de `studio.storyboard.present`).

### Implémentation requise
1. Dans `backend/desktop/src/ui_bridge/studio_storyboard.rs` :
   - Ajouter un helper `validate_plans_approvable(plans: &[&StoryboardPlanView]) -> Result<(), (&'static str, String)>` qui refuse l'approbation (`"working_card_approval_blocked"` / `"missing_license_approval_blocked"`) si au moins un plan ciblé a `is_working_card == true` OU `(media_path.is_some() && !rights_declared)`, en listant les numéros de plans concernés.
   - Appeler ce helper dans `"studio.storyboard.set_verdict"` (uniquement quand `verdict == "approved"`), `"studio.storyboard.approve_act"` et `"studio.storyboard.approve_all"`.
2. Dans `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs` :
   - Corriger les 6 `ui_rpc_equivalents` :
     - `present` → `"studio.storyboard.present"`
     - `events` → `""` (ou flux CLI-only — vérifier la convention exacte de `sb_cli` et `agent_full_coverage_contract` dans `agent_registry/tests.rs` : si `sb_cli` attend un `&str`, passer `""` pour les commandes CLI-only sans RPC dédiée, ou vérifier le nom exact dans `ui-rpc-methods.v1.json`)
     - `claim_next` → `""` (CLI-only)
     - `submit` → `""` (CLI-only)
     - `require_approved` → `"studio.storyboard.check"`
     - `audit_mark` → `""` (CLI-only — jamais `studio.storyboard.state`)
   - Vérifier que `agent_full_coverage_contract` et tous les tests `agent_registry` restent 100 % PASS.

---

## Tâche 7 — Tests Unitaires Hors-Ligne Obligatoires (≥ 8 nouveaux tests)

Ajouter dans `backend/desktop/src/editing_studio/storyboard/tests.rs` et `backend/desktop/src/agent_cli/editing_studio/storyboard.rs` des tests couvrant les 8 comportements :
1. `resolve_effective_composition_id` choisit `compositions.first()` (UUID réel) au lieu de `"main"`, et retombe sur `"main"` uniquement si aucune composition n'existe.
2. `policy --pause false` est refusé sans `--user-authorization` (`USER_AUTHORIZATION_REQUIRED`) et accepté avec `--user-authorization "validation utilisateur"`.
3. `agent_audited` est automatiquement invalidé (`"unreviewed"`) dès qu'un champ du plan (ex. `intent`, `media_path`, `motion_note`) change d'empreinte SHA-256.
4. `detect_montage_drift` détecte `missing_on_timeline`, `media_changed` et `timing_shifted` sur un plan `agent_audited` (même quand `human_approved == false`).
5. `render_storyboard_sheets` produit un fichier `storyboard_sheet_{comp}_{hash8}_p01.png` avec hauteur adaptée aux ratios `16:9`, `9:16` et `1:1` et bandeau `64 px`.
6. `StoryboardStore::record_sheet_render` + `latest_fresh_sheet_render` invalide automatiquement la fraîcheur si l'empreinte change ou si le fichier PNG est supprimé du disque.
7. `audit-mark` échoue avec `SHEET_MISSING_OR_STALE` sans planche fraîche, réussit après `render-sheet`, et échoue de nouveau après modification d'un plan tant qu'une nouvelle planche n'est pas générée.
8. `validate_plans_approvable` (et RPC `approve_act` / `approve_all`) refuse d'approuver un plan `is_working_card == true` ou `missing_license`.

---

## Validation Obligatoire de Clôture (Séquentielle)

Exécuter dans l'ordre et rapporter chaque résultat exact dans `backend/desktop/docs/storyboard-agent-logic/LOT-1-REPORT.md` :
1. **Contrôle fichiers protégés & tailles :** `git diff --name-only` (0 fichier protégé touché) + taille exacte en octets de tous les fichiers modifiés (`0` Rust `> 204 800 o`).
2. **Clippy strict :** `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` (0 warning, 0 `#[allow(dead_code)]`).
3. **Suites ciblées & sécurité :**
   - `cargo test --manifest-path backend/desktop/Cargo.toml storyboard -- --nocapture`
   - `cargo test --manifest-path backend/desktop/Cargo.toml agent_registry -- --nocapture`
   - `cargo test --manifest-path backend/desktop/Cargo.toml parity_contract -- --nocapture`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --test no_unprotected_commands`
4. **Porte de maintenance (sans `-SkipTests` si le binaire n'est pas verrouillé ; sinon indiquer clairement) :** `Invoke-MaintenanceGate.ps1`.
5. **Rapport :** rédiger `backend/desktop/docs/storyboard-agent-logic/LOT-1-REPORT.md` (anomalies éventuelles, fichiers & tailles, résultats de tests, 0 commit Git sans feu vert utilisateur).
