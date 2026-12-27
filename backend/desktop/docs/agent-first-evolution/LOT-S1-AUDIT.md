# LOT-S1-AUDIT — Audit Architecte Cloud & 6 Correctifs Chirurgicaux Post-S1

Date : 2026-12-09  
Périmètre audité : **25 fichiers** (rapport `LOT-S1-REPORT.md` + 9 fichiers Rust + 15 fichiers UI v2)  
Verdict : **CLIPPY `--all-targets` SOLDÉ (0 warning), MAIS 6 CORRECTIFS REQUIS AVANT VALIDATION S1** (1 faille de sécurité sandbox `/api/media`, 1 crash Svelte 5 `each_key_duplicate` dans `Sidebar.svelte`, 1 bug contrat push `navigation.changed` & `agent.messages.updated`, 1 mismatch icône/classes/jetons CSS dans `WorkPanelMediaViewer.svelte` + timeout `rfd`, 1 bug de désarchivage `Info.md` + galerie médias archivés, et contrat `parity_contract_tests.rs`).

---

## Correctif 1 (BLOQUANT Sécurité) — Verrouillage sandbox `/api/media` dans `work_panel.open_media_file`

**Problème détecté :**
Dans `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs`, `handle_work_panel_open_media_file` vérifie uniquement `path_ref.exists()` puis appelle aveuglément `context.allow_picked_media_path(path_ref)` (ou lance `explorer` / `xdg-open` si `external: true`). Un appel RPC avec n'importe quel chemin arbitraire sur le disque contourne donc le confinement de `/api/media`.

**Correction exacte :**
1. Dans `native/track-content-desktop/src/ui_bridge/mod.rs` :
   - Changer la visibilité de `fn is_allowed_ui_media_path(path: &Path, context: &BridgeContext) -> bool` en `pub(crate) fn is_allowed_ui_media_path(path: &Path, context: &BridgeContext) -> bool`.
2. Dans `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs` (`handle_work_panel_open_media_file`) :
   - Résoudre le chemin via `let resolved = crate::project_media_paths::resolve_existing_media_path(path);`
   - Vérifier `if !resolved.is_file()` -> `Err(("not_found", format!("Fichier introuvable : {path}")))`.
   - Vérifier immédiatement **avant** les branches `external: true` et ouverture intégrée :
     ```rust
     if !crate::ui_bridge::is_allowed_ui_media_path(&resolved, context) {
         return Err((
             "forbidden_path",
             "Ce chemin média est en dehors des dossiers autorisés.".to_owned(),
         ));
     }
     ```
   - **Supprimer** l'appel `context.allow_picked_media_path(path_ref);` dans `handle_work_panel_open_media_file` : seul le dialogue OS interactif `rfd` dans `handle_work_panel_pick_media_file` est autorisé à ajouter un fichier externe dans `picked_media_paths`.
   - Utiliser `&resolved` (et `resolved.to_string_lossy()`) pour `explorer` / `xdg-open`, `name`, `kind` et le payload retourné/diffusé.
3. Dans `native/track-content-desktop/src/ui_bridge/mod.rs` (`#[cfg(test)] mod tests`) :
   - Ajouter le test `open_media_file_rejects_paths_outside_allowed_roots` créant un fichier temporaire dans `std::env::temp_dir()`, appelant `handlers::dispatch` avec `"work_panel.open_media_file"` sur ce chemin non autorisé, vérifiant `!resp.ok` + code `"forbidden_path"`, puis vérifiant `!ctx.is_picked_media_path(&tmp_path)` (nettoyage `std::fs::remove_file` en fin de test).

---

## Correctif 2 (BLOQUANT Crash Svelte 5) — Clé dupliquée dans `Sidebar.svelte`

**Problème détecté :**
Dans `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte`, `QUICK_SPACES` contient deux entrées identiques `{ id: 'projects', label: 'Projets & Médias', icon: 'folder' }`. Comme le rendu utilise `{#each QUICK_SPACES as entry (entry.id)}`, Svelte 5 lève `each_key_duplicate` dès l'ouverture du tiroir **Espaces & Moteurs** (`workspaces`).

**Correction exacte :**
Dans `Sidebar.svelte`, ne conserver qu'une seule entrée `'projects'` dans `QUICK_SPACES` :
```ts
const QUICK_SPACES = [
  { id: 'editing_studio', label: 'Studio de montage', icon: 'play' },
  { id: 'projects', label: 'Projets & Médias', icon: 'folder' },
  { id: 'settings', label: 'Paramètres', icon: 'settings' },
] as const;
```

---

## Correctif 3 (BLOQUANT Sync live A1 & Timeout `rfd`) — `state.svelte.ts` & `ipc.ts`

**Problèmes détectés :**
1. `shell_handlers.rs` émet `navigation.changed` avec `{ activeScreen, activeStudioView }`, mais `state.svelte.ts::handlePushEvent` lisait `{ screen, studioView }` -> toutes les navigations live initiées par un agent (`Command::Navigate`, `Command::StudioReveal`) étaient silencieusement ignorées côté UI v2.
2. `agent.messages.updated` transporte les enregistrements `recent_messages()` de SQLite (où les champs `message_id`, `agent_id`, `text`, `links` sont dans `entry.payload`), alors que `WorkPanel.svelte` lit `msg.agent_id` / `msg.text` / `msg.links` à la racine.
3. `closeTab()` ne resynchronisait pas `activityDrawer` sur le nouvel écran actif.
4. `work_panel.pick_media_file` n'est pas listé dans `LONG_METHODS` de `src/lib/ipc.ts` -> timeout après 25 s si l'utilisateur choisit un fichier dans l'Explorateur `rfd`.

**Correction exacte :**
1. Dans `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` :
   - Dans `handlePushEvent` pour `'navigation.changed'` :
     ```ts
     if (event === 'navigation.changed' && payload && typeof payload === 'object') {
       const nav = payload as {
         activeScreen?: string;
         activeStudioView?: string;
         screen?: string;
         studioView?: string;
       };
       const rawScreen = nav.activeScreen ?? nav.screen;
       const rawView = nav.activeStudioView ?? nav.studioView;
       if (rawScreen === 'import') {
         this.projectsScreenTab = 'import';
         this.screen = 'projects';
         if (!this.openTabs.includes('projects')) this.openTabs = [...this.openTabs, 'projects'];
         this.syncActivityDrawerToScreen();
       } else if (rawScreen && isScreenId(rawScreen)) {
         this.screen = rawScreen;
         if (!this.openTabs.includes(rawScreen)) this.openTabs = [...this.openTabs, rawScreen];
         this.syncActivityDrawerToScreen();
       }
       if (rawView) this.studioView = rawView;
       return;
     }
     ```
   - Dans `handlePushEvent` pour `'agent.messages.updated'`, normaliser chaque élément (`const src = (item?.payload && typeof item.payload === 'object' ? item.payload : item)`) pour extraire `{ message_id, agent_id, text, project_id, links }` de manière homogène.
   - Dans `handlePushEvent` pour `'settings.changed'`, retirer l'appel inutile `this.syncActivityDrawerToScreen()`.
   - Dans `closeTab(screen: ScreenId)`, ajouter `this.syncActivityDrawerToScreen();` juste après la mise à jour de `this.screen`.
2. Dans `native/track-content-desktop/resources/ui-v2/src/lib/ipc.ts` :
   - Ajouter `'work_panel.pick_media_file'` dans `LONG_METHODS`.

---

## Correctif 4 (HAUT) — Finition icône, classes boutons & jetons CSS de `WorkPanelMediaViewer.svelte`

**Problèmes détectés dans `native/track-content-desktop/resources/ui-v2/src/components/WorkPanelMediaViewer.svelte` :**
1. `<Icon name="folder-open" size={13} />` référence un nom inexistant dans `Icon.svelte`.
2. Les boutons utilisent `btn btn-sm` / `btn btn-primary btn-sm` au lieu des classes `shell.css` (`btn sm` / `btn sm primary`).
3. Le `<style>` utilise des variables absentes de `tokens.css` (`--bg-elev-1`, `--bg-elev-2`, `--radius-md`, `--radius-sm`).

**Correction exacte :**
1. Remplacer `<Icon name="folder-open" size={13} />` par `<Icon name="folder" size={13} />`.
2. Remplacer `class="btn btn-sm"` par `class="btn sm"` et `class="btn btn-primary btn-sm"` par `class="btn sm primary"`.
3. Remplacer dans `<style>` :
   - `var(--bg-elev-1)` -> `var(--bg-surface)`
   - `var(--bg-elev-2)` -> `var(--bg-surface-hover)`
   - `var(--border)` -> `var(--separator)`
   - `var(--text)` -> `var(--text-primary)`
   - `var(--radius-md)` -> `8px` et `var(--radius-sm)` -> `6px`.

---

## Correctif 5 (MOYEN) — Désarchivage `Info.md` persistant & ergonomie `ProjectsScreen.svelte`

**Problèmes détectés :**
1. Dans `native/track-content-desktop/src/project_registry_sync.rs` (ligne ~124), `read_canonical_projects_for_display_at` calcule :
   `archived = info_value(..., "- État de la liaison").starts_with("studio archivé") || info_value(..., "- Statut du projet") == "archivé"`.
   Si un projet historiquement archivé a `- État de la liaison : Studio archivé ...`, appeler `projects.set_archived(id, false)` écrit `- Statut du projet : actif` mais l'opérateur `||` le maintient archivé !
2. Dans `native/track-content-desktop/resources/ui-v2/src/components/screens/ProjectsScreen.svelte` :
   - Cliquer sur **Médias** sur un projet archivé ouvre la galerie du projet actif (autre projet) au lieu d'être désactivé.
   - Les boutons filtres de la galerie affichent `'video'`, `'image'`, `'audio'` en anglais brut au lieu de `'Vidéo'`, `'Image'`, `'Audio'`.

**Correction exacte :**
1. Dans `native/track-content-desktop/src/project_registry_sync.rs` (`read_canonical_projects_for_display_at`) :
   ```rust
   let explicit_status = info_value(&contents, "- Statut du projet").to_lowercase();
   let archived = if explicit_status == "actif" {
       false
   } else if explicit_status == "archivé" {
       true
   } else {
       info_value(&contents, "- État de la liaison")
           .to_lowercase()
           .starts_with("studio archivé")
   };
   ```
   Ajouter un test unitaire dans `project_registry_sync.rs` (ou `projects_handlers.rs`) vérifiant qu'un `Info.md` contenant `- État de la liaison : Studio archivé` ET `- Statut du projet : actif` est lu comme `archived == false` (désarchivé).
2. Dans `native/track-content-desktop/resources/ui-v2/src/components/screens/ProjectsScreen.svelte` :
   - Masquer le bouton `Médias` lorsque `proj.archived` est `true` (placer dans `{#if !proj.archived}` avec `Activer dans le Studio`).
   - Afficher les libellés français `Tous`, `Vidéo`, `Image`, `Audio` sur les 4 boutons filtres de la galerie médias.

---

## Correctif 6 (Contrat modularité) — `parity_contract_tests.rs`

Dans `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`, ajouter les 2 nouveaux composants créés au Lot S1 dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
- `"resources/ui-v2/src/components/WorkPanelMediaViewer.svelte"`
- `"resources/ui-v2/src/components/screens/ProjectsImportTab.svelte"`

---

## Portes de revalidation obligatoires (séquentielles — TOUTES à code retour 0)

Consigner tous les résultats dans une section `## 4. Revalidation post-audit S1` de `native/track-content-desktop/docs/agent-first-evolution/LOT-S1-REPORT.md` :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` -> **code 0 (0 erreur)**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` -> **code 0 (`dist/index.html` régénéré)**
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0**
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (0 failed, incluant les nouveaux tests sandbox & désarchivage)**
6. Vérification modularité : **0 fichier UI v2 > 46 080 octets** (notamment `state.svelte.ts`) et **0 fichier `.rs` > 204 800 octets**.
