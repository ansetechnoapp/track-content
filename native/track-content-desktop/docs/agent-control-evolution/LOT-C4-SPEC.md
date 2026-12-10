# LOT-C4-SPEC — Preuve CI 100 % Couverture, Stabilisation Env, Recherche SSOT dans UI v2 & Clôture Qualité (6/6 PASS)

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-09  
> **Statut du plan :** Lots C1, C2 et C3 **VALIDÉS** (1 318 tests PASS, 0 warning Clippy, 0 erreur UI v2). Ce **Lot C4** est le **lot de clôture** du Plan Directeur *Pilotage Agent 100 % Scriptable*.  
> **Rapport obligatoire à générer en fin de tâche :** `native/track-content-desktop/docs/agent-control-evolution/LOT-C4-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` (3 346 o)
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o)
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` (31 917 o)

### Fichiers à créer (1 nouveau composant UI v2 léger < 8 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/components/screens/scripts/AgentRegistrySuggestionsBar.svelte` *(barre compacte repliable de recommandations SSOT pour `AgentScriptsScreen.svelte`)*

### Fichiers Rust à modifier
1. `native/track-content-desktop/src/desktop_main.rs` *(exposer `mod offscreen_renderer_contract;`)*
2. `native/track-content-desktop/src/ui_v2/agent_live_osr.rs` *(validation URL OSR stricte via `crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project` + tests comportementaux renforcés)*
3. `native/track-content-desktop/src/agent_cli/editing_studio/motion_studio.rs` *(parser `track_depths` / `trackDepths` dans `camera-25d` + test unitaire)*
4. `native/track-content-desktop/src/project_root.rs` *(ajouter garde RAII partagé `#[cfg(test)] pub(crate) struct ProjectRootEnvGuard` + test unitaire)*
5. `native/track-content-desktop/src/agent_cli/editing_studio/script_visuals.rs` *(migrer `ProjectRootEnvironment` sur `crate::project_root::ProjectRootEnvGuard` et supprimer le mutex privé local)*
6. `native/track-content-desktop/src/agent_registry/tests.rs` *(ajouter les 2 tests CI bloquants `agent_full_coverage_contract` et `agent_registry_integrity_and_zero_egui_leak`)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer `agentControlHandler.ts` et `AgentRegistrySuggestionsBar.svelte` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 à modifier
1. `native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` *(brancher `agent.registry.search` & `agent.registry.suggest` en complément des items locaux, rester strictement < 24 Ko)*
2. `native/track-content-desktop/resources/ui-v2/src/components/screens/scripts/AgentScriptsScreen.svelte` *(monter `<AgentRegistrySuggestionsBar />`)*

### Documentation à synchroniser
1. `native/track-content-desktop/docs/agent-first/coverage-matrix.md`
2. `native/track-content-desktop/docs/agent-first/INDEX.md`
3. `native/track-content-desktop/docs/maintenance-roadmap.md`

### Garde-fous techniques obligatoires
1. **Zéro `#[allow(dead_code)]` ajouté** — toute fonction ou variante doit être réellement utilisée.
2. **Plafonds de modularité stricts :**
   - **0 fichier UI v2 > 45 Ko** (`46 080` octets) ; `agentControlHandler.ts` < 12 288 o ; `CommandPaletteModal.svelte` < 24 576 o ; `AgentRegistrySuggestionsBar.svelte` < 8 192 o.
   - **0 fichier Rust > 200 Ko** (`204 800` octets, hors `storage.rs` existant déjà suivi) ; `src/ui_v2/agent_live.rs` < 35 840 o ; `src/ui_bridge/inspect.rs` < 30 720 o ; `src/agent_cli.rs` < 69 632 o.
3. **Thèmes Clair & Sombre :** utiliser exclusivement les variables CSS de `tokens.css` (zéro couleur hex/rgba sombre codée en dur dans les composants modifiés/créés).
4. **Exécution séquentielle stricte** de toutes les portes en Section 6, jusqu'au **6/6 PASS (`FAIL: 0, WARN: 0`)** sur `Invoke-MaintenanceGate.ps1`.

---

## Étape 0 — Durcissement résiduel C3 (2 micro-finitions)

### 0.1 Validation URL OSR stricte (`desktop_main.rs` & `agent_live_osr.rs`)
Lors de la validation C3, `agent_live_osr.rs::authorize` conservait encore une vérification souple par `starts_with("http://127.0.0.1:") || starts_with("http://localhost:")` et `contains("projectId=...")` car `src/offscreen_renderer_contract.rs` n'était pas déclaré dans `src/desktop_main.rs`.

1. Dans **`native/track-content-desktop/src/desktop_main.rs`**, déclarer le module existant par ordre alphabétique :
   ```rust
   mod motion_templates;
   mod offscreen_renderer_contract;
   mod planner;
   ```
2. Dans **`native/track-content-desktop/src/ui_v2/agent_live_osr.rs::authorize`**, remplacer le test souple par :
   ```rust
   let claims = crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(
       url,
       project_id,
   )
   .map_err(|e| super::agent_live_studio::refusal_error("PRECONDITION_FAILED", &e, None))?;
   ```
   - Passer `Some(claims.canonical_url.clone())` à `webview_host.set_offscreen_renderer_authorization(...)`.
   - Construire le champ `route` de la réponse JSON en matchant exhaustivement `claims.route` afin d'exposer le détail utile **et** d'éviter tout avertissement `dead_code` sans aucun `#[allow(dead_code)]` :
     ```rust
     let route_meta = match &claims.route {
         crate::offscreen_renderer_contract::OffscreenRendererRoute::StudioPreview {
             composition_id,
             revision,
         } => json!({
             "kind": "studio_preview",
             "composition_id": composition_id,
             "revision": revision,
         }),
         crate::offscreen_renderer_contract::OffscreenRendererRoute::CanvasRender { action } => {
             json!({
                 "kind": "canvas_render",
                 "action": action,
             })
         }
     };
     Ok(json!({
         "authorized": true,
         "lease_id": lease_id,
         "project_id": claims.project_id,
         "run_id": claims.run_id,
         "url": claims.canonical_url,
         "route": route_meta,
     }))
     ```
3. Dans **`src/ui_v2/agent_live_osr.rs` (`mod tests`)**, renforcer `agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict` pour tester réellement :
   - rejet de `"http://localhost:17384/?projectId=proj_1"` (`is_err()`),
   - rejet d'une URL canonique valide appartenant à un autre projet (`projectId=proj_2` alors que le bail est sur `proj_1`, `is_err()`),
   - rejet d'une URL préfixée ambiguë (`projectId=proj_10`, `is_err()`),
   - acceptation d'une URL canonique valide (`http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=proj_1&runId=run_1&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1`) avec `authorized == true` et `route["kind"] == "canvas_render"` (nota : sous Windows si `webview_host` headless n'a pas de vue CEF ouverte et que `set_offscreen_renderer_authorization` retourne `Err`, vérifier que l'erreur vient bien du host CEF et non de `PRECONDITION_FAILED` URL, ou tester `validate_offscreen_renderer_url_for_project` directement en complément).

### 0.2 Parsing `track_depths` dans `editing-studio motion camera-25d` (`motion_studio.rs`)
Dans **`native/track-content-desktop/src/agent_cli/editing_studio/motion_studio.rs`** (`handle_motion_cli`, bras `camera-25d`) :
1. Remplacer `track_depths: Default::default(),` par le parsing réel de `req.get("track_depths").or_else(|| req.get("trackDepths"))` :
   ```rust
   track_depths: parse_track_depths(req),
   ```
   où :
   ```rust
   fn parse_track_depths(req: &Value) -> std::collections::HashMap<String, f64> {
       req.get("track_depths")
           .or_else(|| req.get("trackDepths"))
           .and_then(Value::as_object)
           .map(|obj| {
               obj.iter()
                   .filter_map(|(k, v)| v.as_f64().filter(|n| n.is_finite()).map(|n| (k.clone(), n)))
                   .collect()
           })
           .unwrap_or_default()
   }
   ```
   *(Adapter le type de retour à `BTreeMap<String, f64>` si `Camera25dOptions::track_depths` est un `BTreeMap`.)*
2. Ajouter un test dans `motion_studio.rs::c3_tests` vérifiant `parse_track_depths` en `snake_case`, `camelCase`, valeurs non-finies filtrées, et objet absent.

---

## Étape 1 — Preuve CI 100 % Couverture & Intégrité du Registre (`src/agent_registry/tests.rs` & `parity_contract_tests.rs`)

### 1.1 Deux tests CI bloquants dans `native/track-content-desktop/src/agent_registry/tests.rs`
Ajouter deux tests dédiés qui verrouillent définitivement la couverture agent-first contre toute régression future :

1. **`agent_full_coverage_contract` :**
   - Appelle `build_index_payload()` et vérifie :
     - `counts["unwired_live"] == 0`
     - `counts["wired_live"] == 33`
     - `counts["by_surface"]["live"] == 33`
     - `counts["by_surface"]["cli"] >= 195`
     - `counts["by_surface"]["skill"] >= 25`
     - `counts["total"] >= 305`
   - Charge les sources de dispatch live via `include_str!("../ui_v2/agent_live.rs")`, `include_str!("../ui_v2/agent_live_studio.rs")` et `include_str!("../ui_v2/agent_live_osr.rs")` et vérifie :
     - aucune chaîne `"non encore câblée"` ou `"TODO"` dans les handlers de dispatch,
     - présence effective des routes clés (`CanvasRendererAcquire`, `StudioAssembleBroll`, `StudioRenderControl`, `StudioSilenceControl`, `StudioSkillsControl`, `StudioCapcutControl`, `defer_to_ui_v2`, `validate_offscreen_renderer_url_for_project`).
   - Vérifie que chaque commande CLI clé livrée en C2/C3 est bien indexée dans `registry()` (`cli.desktop.inspect`, `cli.settings.show`, `cli.settings.update`, `cli.projects.archive`, `cli.projects.unarchive`, les 9 sous-commandes `editing-studio motion *` : `scene-export`, `scene-apply`, `bake-audio-reactive`, `camera-25d`, `import-svg`, `combine-graphics`, `align-clips`, `upsert-transform-group`, `batch-keyframes`, et les 5 sous-commandes `editing-studio audio *` : `duck`, `results`, `review-result`, `track-flags`, `clip-update`).

2. **`agent_registry_integrity_and_zero_egui_leak` :**
   - Parcourt **tous** les `CommandDescriptor` de `registry()` et vérifie :
     - aucune occurrence insensible à la casse de `"egui"` ni de `"wants_keyboard_input"` dans `title`, `summary`, `command_template`, `example_invocation` ;
     - tous les `screens` déclarés appartiennent à la liste canonique UI v2 :
       `["home", "projects", "editing_studio", "production", "motion", "browser", "hyperframes_studio", "agent_scripts", "settings", "import"]` ;
     - tous les `studio_views` déclarés appartiennent à la liste canonique des 10 vues Studio :
       `["montage_video", "timeline", "text_audio_workshop", "audio_workshop", "script_visuals", "rhythm", "code_artefacts", "reference_comparison", "frame_review", "video_review"]` ;
     - aucun élément vide dans `aliases`, `keywords`, `ui_rpc_equivalents`, `unblock_with`, `typical_next`.
   - Vérifie via `include_str!("../agent_cli/shortcuts.rs")` qu'il y a **0 occurrence** de `"egui"` (insensible à la casse) et **0 occurrence** de `"wants_keyboard_input"` dans `shortcuts.rs`.

### 1.2 Mise à jour de `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`
Ajouter dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
- `resources/ui-v2/src/lib/agentControlHandler.ts`
- `resources/ui-v2/src/components/screens/scripts/AgentRegistrySuggestionsBar.svelte`

---

## Étape 2 — Stabilisation des tests parallèles (`ProjectRootEnvGuard` dans `src/project_root.rs`)

L'audit exhaustif des 29 modules Rust a identifié que `src/agent_cli/editing_studio/script_visuals.rs` mute `TRACK_CONTENT_PROJECT_ROOT` avec un mutex privé local (`PROJECT_ROOT_ENV_LOCK`), créant un risque de course dès qu'un autre module de test touche aussi `TRACK_CONTENT_PROJECT_ROOT` ou `TRACK_CONTENT_MEDIA_ROOT`.

### 2.1 Garde RAII partagé dans `native/track-content-desktop/src/project_root.rs`
Ajouter un bloc `#[cfg(test)]` propre exposant :
```rust
#[cfg(test)]
pub(crate) mod test_env {
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::{Mutex, MutexGuard, OnceLock};

    static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    fn lock_env() -> MutexGuard<'static, ()> {
        ENV_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) struct ProjectRootEnvGuard {
        _lock: MutexGuard<'static, ()>,
        previous_project_root: Option<OsString>,
        previous_media_root: Option<OsString>,
        restore_media_root: bool,
    }

    impl ProjectRootEnvGuard {
        pub(crate) fn set(project_root: &Path) -> Self {
            let lock = lock_env();
            let previous_project_root = std::env::var_os("TRACK_CONTENT_PROJECT_ROOT");
            // SAFETY: serialized across test threads by ENV_LOCK.
            unsafe {
                std::env::set_var("TRACK_CONTENT_PROJECT_ROOT", project_root);
            }
            Self {
                _lock: lock,
                previous_project_root,
                previous_media_root: None,
                restore_media_root: false,
            }
        }

        pub(crate) fn set_with_media_root(
            project_root: &Path,
            media_root: Option<&Path>,
        ) -> Self {
            let lock = lock_env();
            let previous_project_root = std::env::var_os("TRACK_CONTENT_PROJECT_ROOT");
            let previous_media_root = std::env::var_os("TRACK_CONTENT_MEDIA_ROOT");
            // SAFETY: serialized across test threads by ENV_LOCK.
            unsafe {
                std::env::set_var("TRACK_CONTENT_PROJECT_ROOT", project_root);
                match media_root {
                    Some(path) => std::env::set_var("TRACK_CONTENT_MEDIA_ROOT", path),
                    None => std::env::remove_var("TRACK_CONTENT_MEDIA_ROOT"),
                }
            }
            Self {
                _lock: lock,
                previous_project_root,
                previous_media_root,
                restore_media_root: true,
            }
        }
    }

    impl Drop for ProjectRootEnvGuard {
        fn drop(&mut self) {
            // SAFETY: still holds `_lock` until after `drop` finishes.
            unsafe {
                match &self.previous_project_root {
                    Some(val) => std::env::set_var("TRACK_CONTENT_PROJECT_ROOT", val),
                    None => std::env::remove_var("TRACK_CONTENT_PROJECT_ROOT"),
                }
                if self.restore_media_root {
                    match &self.previous_media_root {
                        Some(val) => std::env::set_var("TRACK_CONTENT_MEDIA_ROOT", val),
                        None => std::env::remove_var("TRACK_CONTENT_MEDIA_ROOT"),
                    }
                }
            }
        }
    }
}
```
*(Ne garder que les méthodes réellement appelées par les tests afin de maintenir 0 warning `dead_code` ! Si `set_with_media_root` n'est utilisé que dans le test de `project_root.rs`, l'y exercer explicitement.)*

### 2.2 Migration de `script_visuals.rs` & audit exhaustif local
1. Dans **`native/track-content-desktop/src/agent_cli/editing_studio/script_visuals.rs`**, remplacer le mutex local `PROJECT_ROOT_ENV_LOCK` et le `Drop` manuel de `ProjectRootEnvironment` par un champ `_guard: crate::project_root::test_env::ProjectRootEnvGuard` initialisé via `ProjectRootEnvGuard::set(root)`.
2. Exécuter en local un balayage exhaustif :
   ```powershell
   Select-String -Path native/track-content-desktop/src/**/*.rs,native/track-content-desktop/tests/*.rs -Pattern "set_var|remove_var"
   ```
   Si un autre test touche `TRACK_CONTENT_PROJECT_ROOT` ou `TRACK_CONTENT_MEDIA_ROOT`, le migrer également sur `crate::project_root::test_env::ProjectRootEnvGuard` et documenter le résultat exact du balayage dans `LOT-C4-REPORT.md`.
3. Ajouter le test unitaire `project_root_env_guard_restores_previous_value_and_serializes` dans `src/project_root.rs` couvrant `set` et `set_with_media_root` (y compris la restauration de l'état initial après `drop`).

---

## Étape 3 — Recherche & Suggestions SSOT dans UI v2 (`CommandPaletteModal.svelte` & `AgentScriptsScreen.svelte`)

### 3.1 Enrichissement de `CommandPaletteModal.svelte` (`Ctrl+K`)
Fichier : `native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` *(rester strictement < 24 Ko, zéro couleur hex/rgba en dur)*.

1. **Conserver intact** tout le comportement local instantané (Vues Studio, Écrans, Projets actifs, Actions globales).
2. **Suggestions contextuelles à l'ouverture (`query === ''`) :**
   - Lorsqu'`app.commandPaletteOpen` passe à `true`, appeler de façon non-bloquante :
     ```ts
     bridge.call('agent.registry.suggest', { limit: 5 })
     ```
   - Stocker les suggestions dans un état local `registrySuggestions` (protégé par un compteur de génération `suggestSeq` pour éviter toute course à la fermeture/réouverture).
   - Quand `query.trim() === ''` et `registrySuggestions.length > 0`, afficher en tête ou juste après les actions rapides une section claire **`Suggestions Agent`** (chaque entrée affiche `title`, `reason`, un badge `surface`, et exécute l'action ou copie `command_template` / `example_invocation` dans le presse-papiers).
3. **Recherche temps réel dans le Registre SSOT (`query.trim().length >= 2`) :**
   - Déclencher un debounce de **140 ms** (nettoyé via `clearTimeout` dans le retour de `$effect`) appelant :
     ```ts
     bridge.call('agent.registry.search', { query: q, limit: 8 })
     ```
   - Protéger par un `searchSeq` monotone.
   - Ajouter les résultats renvoyés sous la catégorie `Registre Agent` (avec badges `surface` : `CLI` / `Live` / `Script` / `Skill`, et un indicateur visuel discret `Prêt` vs `Bloqué` basé sur `executable_now` ; si bloqué, afficher la raison dans `detail`).
   - **Action au clic / `Entrée` sur un résultat du registre :**
     - Si le descripteur est un `script` (`surface === 'script'`) et qu'un `script_id` correspond : fermer la palette, ouvrir l'écran `agent_scripts` (`app.openScreen('agent_scripts')`) et sélectionner le script si disponible dans `scriptsStore`.
     - Si le descripteur a une seule vue Studio dans `studio_views` et `surface === 'live'` (`live_action === 'studio_reveal'`) : ouvrir directement cette vue Studio (`app.openStudioView(...)`).
     - Dans tous les autres cas (CLI, Live paramétré, Skill) : copier `example_invocation || command_template` dans le presse-papiers (`navigator.clipboard?.writeText(...)`) et afficher un court message de confirmation (ex. `Copié : <commande>`) dans la barre de statut du footer avant de fermer (ou via un état `copiedNotice` visible 1,5 s si clic sur un bouton dédié « Copier »).
4. **Accessibilité & clavier :** `ArrowUp` / `ArrowDown` / `Enter` / `Escape` naviguent de manière transparente à travers la liste unifiée (items locaux + suggestions/résultats SSOT).

### 3.2 Barre de Recommandations SSOT dans `AgentScriptsScreen.svelte`
1. Créer **`native/track-content-desktop/resources/ui-v2/src/components/screens/scripts/AgentRegistrySuggestionsBar.svelte`** (< 8 Ko) :
   - Appelle `bridge.call('agent.registry.suggest', { limit: 4 })` à l'initialisation et à chaque changement de `app.activeProject?.projectId` (ainsi qu'au clic sur un bouton **Actualiser**).
   - Affiche une barre compacte repliable (ouverte par défaut si au moins 1 suggestion est disponible, repliable en 1 clic pour préserver l'espace vertical) contenant :
     - En-tête : titre **`Recommandations Agent (SSOT)`**, badge `loop_guard` (avertissement si `loop_guard?.triggered === true` indiquant la commande répétée et la remédiation), bouton **Actualiser** et bouton **Replier/Déplier**.
     - Jusqu'à 4 cartes compactes en grille horizontale (`repeat(auto-fit, minmax(220px, 1fr))`) affichant : titre de l'action, badge `surface`, `reason` court, et bouton 1-clic **Copier CLI** (copie `example_invocation` / `command_template` avec feedback « Copié » pendant 1,5 s) ou **Sélectionner** si c'est un script présent dans `scriptsStore.scripts`.
   - **CSS 100 % `tokens.css`** (`--bg-panel`, `--bg-surface`, `--bg-surface-hover`, `--border` / `--separator`, `--text-primary`, `--text-secondary`, `--text-muted`, `--accent`, `--accent-soft`, `--accent-stroke`, `--warning` / `--danger`), compatible Clair & Sombre.
2. Monter `<AgentRegistrySuggestionsBar />` juste sous `<AgentScriptsHeader {compact} />` dans **`native/track-content-desktop/resources/ui-v2/src/components/screens/scripts/AgentScriptsScreen.svelte`**.

---

## Étape 4 — Synchronisation Documentaire (SSOT ↔ Docs)

1. **`native/track-content-desktop/docs/agent-first/coverage-matrix.md` :**
   - Actualiser les compteurs vérifiés (`agent index` : `total`, `by_surface.cli`, `wired_live: 33`, `unwired_live: 0`, `by_surface.skill >= 25`).
   - Documenter la couverture complète UI v2 ↔ CLI ↔ Live :
     - Découverte & suggestions (`agent index`, `agent search`, `agent suggest`, `agent history`),
     - Observabilité (`desktop inspect --depth summary|full`, `desktop.ui_state.sync`, `settings show`),
     - Parité CLI C3 (`projects archive/unarchive`, `settings update`, 9 ops `editing-studio motion *`, 5 ops `editing-studio audio *`),
     - Acquittement UI v2 réel (`UiDecision::Deferred` + `agent.live.ack` + `agentControlHandler.ts`),
     - Durcissement OSR (`offscreen_renderer_contract::validate_offscreen_renderer_url_for_project`) et purge totale `egui`.
   - Conserver explicitement le tableau des **frontières d'autorité humaine** (`HUMAN_GATE_REQUIRED`).
2. **`native/track-content-desktop/docs/agent-first/INDEX.md` :**
   - Référencer les nouvelles commandes de découverte/observabilité/parité, les 4 nouveaux schémas JSON v1 (`agent-command-index.v1`, `agent-search-response.v1`, `agent-suggest-response.v1`, `desktop-inspect.v1`) et le dossier `docs/agent-control-evolution/` (`MASTER-PLAN.md` + `LOT-C1..C4`).
3. **`native/track-content-desktop/docs/maintenance-roadmap.md` :**
   - Ajouter une section synthétique de clôture du Plan Directeur *Pilotage Agent 100 % Scriptable* (Lots C1–C4 validés, preuve CI 100 % couverture, `ProjectRootEnvGuard`, UI v2 branchée sur `agent.registry.*`).

---

## 6. Portes de Validation Finale Obligatoires (Clôture du Plan C1–C4)

Exécuter **séquentiellement** toutes les portes ci-dessous (fermer d'abord toute instance de `track-content-desktop.exe`) et consigner chaque sortie exacte dans `native/track-content-desktop/docs/agent-control-evolution/LOT-C4-REPORT.md` :

1. **Intégrité des fichiers protégés :** vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` sont **intouchés**.
2. **Plafonds de modularité :** vérifier les tailles exactes en octets (`0 fichier UI v2 > 46 080 o`, `agentControlHandler.ts < 12 288 o`, `CommandPaletteModal.svelte < 24 576 o`, `AgentRegistrySuggestionsBar.svelte < 8 192 o`, `agent_live.rs < 35 840 o`, `inspect.rs < 30 720 o`, `agent_cli.rs < 69 632 o`).
3. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** → **code 0 (`0 errors`)**.
4. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** → **code 0 (`dist/index.html` régénéré)**.
5. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** → **code 0**.
6. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** → **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**.
7. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** → **code 0 (0 failed)**, incluant :
   - `agent_full_coverage_contract`
   - `agent_registry_integrity_and_zero_egui_leak`
   - `project_root_env_guard_restores_previous_value_and_serializes`
   - `agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict`
   - `parity_contract_tests`
8. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2`** → **code 0**.
9. **Smoke tests CLI réels :**
   - `agent index` → code 0 (`wired_live: 33`, `unwired_live: 0`)
   - `agent search "couper silence" --limit 5` → code 0
   - `agent suggest --limit 5` → code 0
   - `desktop inspect --depth summary` → code 0
10. **Porte de Maintenance Unifiée (BLOQUANT CLÔTURE) :**
    ```powershell
    powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2
    ```
    → **BLOQUANT : 6/6 PASS (`FAIL: 0, WARN: 0`)**.
11. **Rapport final :** rédiger `native/track-content-desktop/docs/agent-control-evolution/LOT-C4-REPORT.md` avec toutes les preuves ci-dessus et le résultat exact du balayage `set_var|remove_var`.
