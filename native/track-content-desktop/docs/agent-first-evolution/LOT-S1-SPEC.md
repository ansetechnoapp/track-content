# LOT-S1-SPEC — Clôture Clippy A1, Assainissement du Shell & Rationalisation UI v2

Date : 2026-12-09  
Dépendances : **Lot A1 implémenté** (`agent_live.rs`, `native_audio_host.rs`, `cli_notify.rs`, `desktop inspect`)  
Objectif : **Soldes finaux Clippy A1 (0 warning sur `--all-targets`) + assainissement complet de la coque UI v2 (Shell) et rationalisation des écrans Projets / Import / Accueil / WorkPanel**, sans aucun fichier UI v2 > 45 Ko, sans aucun fichier Rust > 200 Ko, et avec `pnpm check` + `pnpm build` + `cargo check/clippy/test` tous à code retour **0**.

---

## 0. Inventaire exact des fichiers

### Nouveaux fichiers UI v2 à créer (tous < 16 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/components/WorkPanelMediaViewer.svelte` *(visionneuse intégrée vidéo / image / audio via `/api/media`, sélecteur `rfd` et aperçu d'artefacts)*
2. `native/track-content-desktop/resources/ui-v2/src/components/screens/ProjectsImportTab.svelte` *(onglet Import SQLite D1 & Export navigateur JSON absorbé dans `ProjectsScreen.svelte`)*

### Fichier UI v2 obsolète à supprimer
1. `native/track-content-desktop/resources/ui-v2/src/components/screens/ImportScreen.svelte` *(remplacé par `ProjectsImportTab.svelte` dans `ProjectsScreen.svelte` ; vérifier `parity_contract_tests.rs` si le nom y apparaît)*

### Fichiers Rust à modifier
1. `native/track-content-desktop/src/editing_studio/native_playback/{video.rs, engine.rs, mod.rs}` *(Étape 0 : élimination définitive des derniers warnings `dead_code` sous `--all-targets`)*
2. `native/track-content-desktop/src/agent_runtime/mod.rs` *(vérification 0 warning `dead_code` sous `--all-targets`)*
3. `native/track-content-desktop/src/ui_bridge/mod.rs` *(liste sécurisée `picked_media_paths` autorisée dans `is_allowed_ui_media_path` pour les fichiers choisis via `rfd`)*
4. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(ajouter `picked_media_paths: Mutex<VecDeque<PathBuf>>` dans `BridgeContext` + router `"work_panel.pick_media_file"` et `"projects.set_archived"`)*
5. `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs` *(implémenter `handle_work_panel_pick_media_file` via `rfd` + améliorer `handle_work_panel_open_media_file` pour supporter l'ouverture intégrée vs `external: true`)*
6. `native/track-content-desktop/src/ui_bridge/handlers/projects_handlers.rs` *(implémenter `handle_projects_set_archived` + 1 test unitaire en mémoire)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(mettre à jour la liste des sous-modules UI v2 si nécessaire)*

### Fichiers UI v2 à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/activityBar.ts` *(ajouter `drawerForScreen(screen: ScreenId): ActivityDrawerId | null`)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(retirer `contextToast` automatique, synchroniser `activityDrawer` sur `openScreen`/`openStudioView`, ajouter `workPanelMedia`, `projectsScreenTab`, `pickAndOpenMediaInWorkPanel`, `openMediaInWorkPanel`, `setProjectArchived`, `openProjectsImportTab`, et raccorder les push events live A1 `navigation.changed`, `project.changed`, `agent.work_panel.command`, `agent.message`, `agent.messages.updated`, `work_panel.media_opened`)*
3. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(supprimer le toast automatique `.context-auto-toast`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/Tabstrip.svelte` *(garder `Tabstrip` visible sur `browser` : masquer uniquement sur `editing_studio`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/ActivityBar.svelte` *(indicateur actif unique synchronisé avec `app.screen` — aucun tiroir primaire actif quand `app.screen === 'settings'`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` *(retirer les boutons doublons `'import'` dans le tiroir Projets et `QUICK_SPACES`)*
7. `native/track-content-desktop/resources/ui-v2/src/components/PopoverHost.svelte` *(câbler `homeStore.focusZone` sur *Opérations et résultats* et *Sites et médias* ; câbler *Ouvrir une image ou une vidéo…* sur `app.pickAndOpenMediaInWorkPanel()` ; activer le bouton *Archiver / Désarchiver le projet* ; rediriger *Fichier → Importer les projets* vers `app.openProjectsImportTab()` ; câbler *Médias du projet* vers `app.openProjectsTab('media')`)*
8. `native/track-content-desktop/resources/ui-v2/src/components/WorkPanel.svelte` *(remplacer les coquilles vides `artifact_preview` / `media_viewer` par `<WorkPanelMediaViewer />`, unifier la carte outil `Visionneuse média` et afficher les messages live Agent dans l'onglet `home`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/screens/WorkspaceScreens.svelte` *(supprimer le bloc mort `app.screen === 'editing_studio'` citant `egui`, supprimer `ImportScreen`, router `import` vers `ProjectsScreen`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/screens/ProjectsScreen.svelte` *(refonte en hub 3 onglets : **Projets** + **Galerie médias** + **Importer**)*
11. `native/track-content-desktop/resources/ui-v2/src/components/screens/home/HomeScreen.svelte` *(lier `sitesEl` et scroller aussi sur `homeStore.focusZone === 'sites'`)*

### Garde-fous stricts
* **Ne pas modifier `Cargo.toml`** (0 nouvelle dépendance).
* **Zéro `#[allow(dead_code)]` ajouté.**
* **0 fichier UI v2 > 45 Ko** (`46 080` octets) et **0 fichier `.rs` > 200 Ko** (`204 800` octets). Ne pas toucher `studio.svelte.ts` ni `StudioPreviewStage.svelte`.
* **Thèmes sombre & clair :** utiliser uniquement les jetons de `src/styles/tokens.css` (aucune couleur codée en dur).
* **Synchroniser `resources/ui-v2/dist/index.html`** via `pnpm check && pnpm build`.

---

## Étape 0 (BLOQUANT — Clôture Clippy A1 : 0 warning sur `--all-targets`)

**Pourquoi Clippy échouait encore :** `cargo clippy --all-targets -- -D warnings` compile aussi la cible `--tests`. Marquer `#[cfg(test)]` une fonction/méthode qui n'est appelée par **aucun test** laisse le warning `dead_code` actif dans la cible test !

Appliquer exactement ceci sans ajouter aucun `#[allow(dead_code)]` :
1. **`src/editing_studio/native_playback/video.rs`** :
   - Dans `DecodedFrame` : supprimer `width` et `height` (jamais lus même en test) ; annoter `#[cfg(test)]` sur `pts_us` (utilisé uniquement dans `pop_latest_at_or_before` et `bounded_ring_drops_oldest_frames_and_keeps_newest`), et ne renseigner `pts_us` dans `run_decoder_attempt` que sous `#[cfg(test)]`.
   - Dans `AsyncClipDecoder` : supprimer `ring` (le thread worker possède son propre `Arc` via `VideoTrackRingBuffer::new(...)`) et supprimer `error_rx` + `take_error()` (jamais appelés ni en prod ni en test).
   - Supprimer `preview_dimensions_capped` (jamais appelée ni en prod ni en test) et retirer son ré-export dans `native_playback/mod.rs`.
2. **`src/editing_studio/native_playback/engine.rs`** :
   - Supprimer le champ `status: String` de `MotionCacheState` (écrit, jamais lu).
   - Supprimer les champs/méthodes jamais appelés **ni en prod ni en test** : `review_actual_size`, `set_review_actual_size`, `motion_cache_status`, `current_media_signature`, `error()`, `sync_review`, `sync_reference_file`, `sync_single_video_file`, `start_review_audio_plan`, `decode_review_audio_plan`, `capture_composition_frame_png`, `cached_motion_covers`, `select_top_video`, `select_top_image`, ainsi que les 2 commentaires orphelins juste avant `fn seconds_arg` et tout import devenu inutilisé (`Cursor`, `Version`, `MAX_PREVIEW_LONG_EDGE`, `preview_dimensions_capped`).
   - **Conserver intacts** les 5 tests unitaires de `engine.rs` (`native_playback_does_not_abort_when_sequencer_has_unrendered_styles`, `review_audio_signature_changes_when_media_hash_changes`, `seeking_outside_an_inflight_audio_window_cancels_that_worker`, `native_quiz_preview_evaluates_opacity_position_and_scale_keyframes`, `quiz_blur_uses_the_nearest_visible_active_video_below_its_track`, `native_video_preview_applies_crop_and_slow_zoom`) ainsi que le cœur audio (`AudioOutput`, `metering.rs`, `clock.rs`, `motion_cache.rs`).
3. **`src/agent_runtime/mod.rs` & `actor.rs`** :
   - Lancer `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` et corriger tout dernier warning `dead_code` (ex. `SnapshotWorkerOutcome::Failed` s'il n'est pas construit en test, etc.) jusqu'à obtenir **code retour 0 (0 warning)** avant de passer à l'Étape 1.

---

## Étape 1 — Backend Rust S1 : Sélecteur média `rfd` sécurisé & Archivage de projet

### 1.1 Liste sécurisée des médias choisis par l'utilisateur (`src/ui_bridge/handlers.rs` + `mod.rs`)
1. Dans `BridgeContext` (`src/ui_bridge/handlers.rs`) :
   - Ajouter `pub picked_media_paths: Mutex<std::collections::VecDeque<std::path::PathBuf>>` (initialisé vide dans `BridgeContext::build`).
   - Ajouter une méthode `pub(crate) fn allow_picked_media_path(&self, path: &std::path::Path)` : canonicalise `path`, l'insère dans `picked_media_paths` (en plafonnant la file à **64** entrées max via `pop_front()`).
   - Ajouter `pub(crate) fn is_picked_media_path(&self, path: &std::path::Path) -> bool` : vérifie si `path.canonicalize()` est présent dans `picked_media_paths`.
2. Dans `src/ui_bridge/mod.rs` :
   - Passer `context: &BridgeContext` à `serve_local_media` et `is_allowed_ui_media_path(path, context)` afin que les fichiers explicitement choisis par l'utilisateur via `rfd` puissent être lus par `/api/media` en streaming HTTP Range 206, **sans jamais ouvrir `/api/media` à des chemins arbitraires**.

### 1.2 RPC `work_panel.pick_media_file` & amélioration `work_panel.open_media_file` (`shell_handlers.rs` + `handlers.rs`)
1. Helper pur `fn media_kind_for_path(path: &Path) -> &'static str` :
   - `"video"` pour `mp4 | m4v | mov | webm | mkv | avi`
   - `"image"` pour `png | jpg | jpeg | webp | gif | svg | bmp`
   - `"audio"` pour `mp3 | wav | m4a | aac | ogg | opus | flac`
   - `"file"` sinon.
2. **`"work_panel.pick_media_file"`** (`shell_handlers::handle_work_panel_pick_media_file(context, &mut events)`) :
   - Ouvre `rfd::FileDialog::new().set_title("Ouvrir un média dans Track Content").add_filter("Médias vidéo, image et audio", &["mp4", "mov", "webm", "mkv", "png", "jpg", "jpeg", "webp", "gif", "mp3", "wav", "m4a", "ogg"]).pick_file()`.
   - Si `None` : retourne `Ok(json!({ "cancelled": true }))`.
   - Si `Some(path)` : appelle `context.allow_picked_media_path(&path)`, extrait `name` et `kind = media_kind_for_path(&path)`, émet `PushEvent::new("work_panel.media_opened", payload.clone())`, et retourne :
     `Ok(json!({ "cancelled": false, "path": path.to_string_lossy(), "name": name, "kind": kind }))`.
3. **`"work_panel.open_media_file"`** (`shell_handlers::handle_work_panel_open_media_file(params, context, &mut events)`) :
   - Si `params["external"].as_bool() == Some(true)` : ouvre dans l'Explorateur OS (`explorer` / `xdg-open`) comme avant.
   - Sinon : vérifie que le fichier existe, vérifie qu'il est autorisé (`is_allowed_media_path` ou dans le dossier projet / `editing-studio` / `picked_media_paths`), l'enregistre dans `context.allow_picked_media_path(path_ref)`, émet `PushEvent::new("work_panel.media_opened", { path, name, kind })`, et retourne `Ok(json!({ "ok": true, "path": path, "name": name, "kind": kind }))`.

### 1.3 RPC `projects.set_archived` (`projects_handlers.rs` + `handlers.rs`)
1. Dans `src/ui_bridge/handlers.rs` : ajouter `"projects.set_archived" => projects_handlers::handle_projects_set_archived(&request.params, context, &mut events),`.
2. Dans `src/ui_bridge/handlers/projects_handlers.rs` :
   - Lire `projectId` (non vide) et `archived: bool` (obligatoire).
   - Ouvrir `Database::open()`, localiser le projet dans `load_project_lists(&database)` (erreur `"project_not_found"` sinon).
   - Mettre à jour le statut archivé dans SQLite (vérifier les tables `project_registry` et `projects` dans `src/storage.rs` pour utiliser la méthode existante ou `UPDATE project_registry SET archived = ?2 WHERE project_id = ?1` + mise à jour de `projects` si présent).
   - Mettre à jour le fichier `Info.md` canonique du dossier projet si présent (`- Statut du projet : archivé` / `- Statut du projet : actif`) de façon sûre (sans jamais toucher `docs/Info.md` ni écraser d'autres champs — remplacer uniquement la ligne commençant par `- Statut du projet :`).
   - Si `archived == true` et que `project_id` était le projet actif : basculer `active_project_id` sur le premier projet actif restant (ou `""` s'il n'en reste plus) et mettre à jour `context.session`.
   - Reconstruire `shell_handlers::build_bootstrap_payload(context)` et pousser `PushEvent::new("projects.updated", bootstrap)`.
   - Retourner `Ok(json!({ "projectId": project_id, "archived": archived }))`.
3. Ajouter un test unitaire dans `projects_handlers.rs` vérifiant la mise à jour de la ligne `- Statut du projet :` (`update_info_md_archived_status` pur sur chaîne de texte, sans dépendance disque).

---

## Étape 2 — Assainissement du Shell UI v2

### 2.1 `CONTEXTE ACTIF` strictement manuel (`App.svelte` + `state.svelte.ts`)
1. Dans `src/App.svelte` : supprimer tout le bloc `<!-- Toast automatique CONTEXTE ACTIF ... -->` (`{#if app.contextToast ...}`).
2. Dans `src/lib/state.svelte.ts` :
   - Supprimer `contextToast`, `contextToastTimer` et `showContextToast(...)`.
   - Retirer tous les appels `this.showContextToast(...)` dans `openScreen`, `openStudioView`, `activateProject`.
   - Conserver intact le bouton `Contexte actif` de `Titlebar.svelte` (ouverture au clic ou au survol volontaire de l'icône).

### 2.2 `Tabstrip` visible sur `browser` (`Tabstrip.svelte`)
1. Dans `src/components/Tabstrip.svelte` :
   - Remplacer `const hidden = $derived(app.screen === 'editing_studio' || app.screen === 'browser');` par :
     `const hidden = $derived(app.screen === 'editing_studio');`
   - Mettre à jour le commentaire en conséquence.
2. Vérifier que dans `NavigatorWorkspace.svelte`, le rectangle CEF est mesuré via `getBoundingClientRect()` (donc décalé automatiquement sous le Tabstrip sans aucun chevauchement).

### 2.3 Synchronisation stricte `ActivityBar` / `Sidebar` ↔ `app.screen` (`activityBar.ts` + `state.svelte.ts` + `ActivityBar.svelte`)
1. Dans `src/lib/activityBar.ts` : ajouter et exporter :
   ```ts
   export function drawerForScreen(screen: ScreenId): ActivityDrawerId | null {
     switch (screen) {
       case 'editing_studio': return 'studio';
       case 'projects':
       case 'import': return 'projects';
       case 'home':
       case 'agent_scripts':
       case 'production': return 'agents';
       case 'browser':
       case 'hyperframes_studio':
       case 'motion': return 'workspaces';
       case 'settings': return null;
       default: return null;
     }
   }
   ```
2. Dans `src/lib/state.svelte.ts` :
   - Dans `bootstrap()`, `openScreen(screen)` et `openStudioView(viewId)` : synchroniser automatiquement `const targetDrawer = drawerForScreen(this.screen); if (targetDrawer && this.isActivityDrawerVisible(targetDrawer)) this.activityDrawer = targetDrawer;`.
3. Dans `src/components/ActivityBar.svelte` :
   - Quand `app.screen === 'settings'`, le bouton Paramètres en bas/droite est `active`, et aucun des 5 boutons de tiroirs primaires ne doit afficher la classe `active` simultanément (`const primaryScreenActive = $derived(app.screen !== 'settings');`, puis `active = primaryScreenActive && ...`). Ainsi, **un seul indicateur actif** existe à la fois dans `ActivityBar`.

### 2.4 Câblage `homeStore.focusZone` (`PopoverHost.svelte` + `HomeScreen.svelte`)
1. Dans `src/components/PopoverHost.svelte` :
   - Importer `homeStore` depuis `../lib/home.svelte`.
   - Sur *Affichage → Opérations et résultats* : `homeStore.focusZone = 'operations'; app.openScreen('home');` (sans faux toast).
   - Sur *Affichage → Sites et médias* : `homeStore.focusZone = 'sites'; app.openScreen('home');` (sans faux toast).
2. Dans `src/components/screens/home/HomeScreen.svelte` :
   - Ajouter `let sitesEl = $state<HTMLElement | null>(null);` et envelopper `<HomeSitesPanel />` dans `<div bind:this={sitesEl}>` dans les 3 grilles responsives (`isWide3Col`, `isMid2Col`, `else`).
   - Dans le `$effect` existant, gérer `homeStore.focusZone === 'sites' && sitesEl` exactement comme `'operations'` (`sitesEl.scrollIntoView({ behavior: 'smooth', block: 'start' }); homeStore.focusZone = null;`).

### 2.5 Raccordement des événements push live A1 dans `state.svelte.ts`
Dans `src/lib/state.svelte.ts` :
- Ajouter `workPanelMedia = $state<{ path: string; name: string; kind: 'video' | 'image' | 'audio' | 'file' } | null>(null);`
- Ajouter `agentMessages = $state<Array<{ message_id?: string; agent_id?: string; text?: string; project_id?: string | null; links?: Array<{ label: string; url: string }> }>>([]);`
- Ajouter `projectsScreenTab = $state<'projects' | 'media' | 'import'>('projects');`
- Dans `handlePushEvent(event, payload)` :
  - `'navigation.changed'` : synchroniser `this.screen` (si valide), `this.studioView`, `openTabs` et `activityDrawer`.
  - `'project.changed'` : rafraîchir `bootstrap()` (sans boucle infinie).
  - `'work_panel.media_opened'` : remplir `this.workPanelMedia` et ouvrir l'onglet `'media_viewer'` dans `WorkPanel`.
  - `'agent.work_panel.command'` : gérer `action === 'open_tab'` (`openWorkPanelTab(tab)`), `action === 'close_tab'` (`closeWorkPanelTab(tab)`), `action === 'open_dossier'` (`openWorkPanelTab('dossier'); loadDossier(folder_id)`), `action === 'open_media'` (`openMediaInWorkPanel(path)`), `action === 'close_media'` (`workPanelMedia = null`).
  - `'agent.message'` : préfixer dans `this.agentMessages` (max 50 entrées) et afficher une notification discrète.
  - `'agent.messages.updated'` : hydrater `this.agentMessages` depuis `payload.messages`.
  - `'app.refresh_requested'` : appeler `void this.bootstrap();`.

---

## Étape 3 — Visionneuse intégrée `WorkPanelMediaViewer.svelte` & Nettoyage `WorkPanel.svelte`

1. **Créer `src/components/WorkPanelMediaViewer.svelte` (< 12 Ko) :**
   - Construit l'URL authentifiée via `bridge.mediaUrl(path)` (vérifier la méthode exacte dans `src/lib/ipc.ts` — si absente, utiliser `http://127.0.0.1:${bridgePort}/api/media?path=${encodeURIComponent(path)}&token=${token}` via un helper exporté `bridge.mediaUrl(path)` dans `src/lib/ipc.ts`).
   - En-tête compact avec nom du fichier, badge type (`Vidéo` / `Image` / `Audio`), bouton **Choisir un fichier…** (`app.pickAndOpenMediaInWorkPanel()`), bouton **Explorateur** (`work_panel.open_media_file` avec `external: true`), et bouton **Fermer le média**.
   - Rendu selon `kind` :
     - `'video'` : `<video src={mediaUrl} controls class="wp-media-el"></video>`
     - `'image'` : `<img src={mediaUrl} alt={name} class="wp-media-el" />`
     - `'audio'` : `<audio src={mediaUrl} controls style="width:100%;"></audio>`
   - Si aucun média n'est ouvert (`!app.workPanelMedia`) : état vide actionnable avec bouton primaire **Ouvrir une image, vidéo ou audio…** (`app.pickAndOpenMediaInWorkPanel()`) et lien **Parcourir la galerie du projet** (`app.openProjectsTab('media')`).
2. **Mettre à jour `src/components/WorkPanel.svelte` :**
   - Remplacer les deux coquilles vides `artifact_preview` et `media_viewer` par `<WorkPanelMediaViewer />` (les deux onglets pointent proprement vers la visionneuse réelle ; retirer `artifact_preview` de `PANEL_TOOL_CARDS` pour n'avoir qu'une seule carte claire **`Visionneuse média`**).
   - Dans l'onglet `'home'` (Copilote), afficher en plus une section compacte **Messages des agents** quand `app.agentMessages.length > 0` (affiche les 5 derniers messages live reçus via A1, avec liens cliquables).
3. **Mettre à jour `src/lib/catalog.ts` (`WORK_PANEL_TABS`) :**
   - Ajouter `{ id: 'media_viewer', label: 'Visionneuse média', desc: 'Inspecter une vidéo, image ou audio locale' }` dans `WORK_PANEL_TABS` afin que `tabLabel('media_viewer')` affiche *Visionneuse média* dans l'en-tête du `WorkPanel`.
4. **Mettre à jour `src/components/PopoverHost.svelte` :**
   - Dans `work-panel-add`, bouton *Ouvrir une image ou une vidéo…* → `void app.pickAndOpenMediaInWorkPanel()`.

---

## Étape 4 — Rationalisation : Purge `WorkspaceScreens.svelte` & Fusion `Import` dans `Projets`

1. **Purger `src/components/screens/WorkspaceScreens.svelte` :**
   - Supprimer le bloc mort `app.screen === 'editing_studio'` (et l'import `STUDIO_VIEWS` devenu inutile) ainsi que toute mention à `egui` ou `parité 1:1`.
   - Supprimer l'import `ImportScreen`.
   - Router `app.screen === 'projects' || app.screen === 'import'` vers `<ProjectsScreen />`.
2. **Créer `src/components/screens/ProjectsImportTab.svelte` (< 8 Ko) :**
   - Reprendre la logique complète D1 SQLite (`import.d1.preview` / `import.d1.apply`) et Export navigateur JSON (`import.browser.preview` / `import.browser.apply`) d'`ImportScreen.svelte` en utilisant les jetons CSS de `tokens.css` (`--error` au lieu de `--danger` inexistant).
   - Supprimer `src/components/screens/ImportScreen.svelte`.
3. **Enrichir `src/components/screens/ProjectsScreen.svelte` (< 14 Ko) :**
   - Barre d'onglets interne à 3 onglets liés à `app.projectsScreenTab` (`'projects' | 'media' | 'import'`) :
     - **Onglet `Projets` (`projects`) :** recherche instantanée par dossier/titre, bascule *Actifs* (`app.activeProjects.length`) / *Archivés* (`app.archivedProjects.length`), liste claire avec badge CapCut (`link_status`), boutons **Activer dans le Studio**, **Dossier**, **Médias**, **Archiver / Désarchiver** (`app.setProjectArchived`), et **+ Nouveau projet**.
     - **Onglet `Galerie médias` (`media`) :** galerie existante du projet actif, avec rechargement réactif quand `app.activeProject.projectId` change, et bouton **Ouvrir** branché sur `app.openMediaInWorkPanel(item.local_path, item.name, item.kind)` (ouvre la visionneuse intégrée `WorkPanel`).
     - **Onglet `Importer` (`import`) :** rend `<ProjectsImportTab />`.
4. **Nettoyer `Sidebar.svelte`, `PopoverHost.svelte` et `state.svelte.ts` :**
   - Dans `state.svelte.ts` :
     - Ajouter `openProjectsTab(tab: 'projects' | 'media' | 'import')` (positionne `this.projectsScreenTab = tab` et appelle `this.openScreen('projects')`).
     - Si `openScreen('import')` est appelé (compatibilité CLI/agent), rediriger automatiquement vers `this.openProjectsTab('import')`.
   - Dans `Sidebar.svelte` :
     - Retirer le bouton séparé `Importer les projets` du pied du tiroir `projects` et de `QUICK_SPACES` (un seul point d'entrée **Projets & Médias**).
   - Dans `PopoverHost.svelte` :
     - `Fichier → Importer les projets` appelle `app.openProjectsTab('import')`.
     - `proj-kebab → Médias du projet` active le projet si différent puis appelle `app.openProjectsTab('media')`.
     - `proj-kebab → Archiver / Désarchiver le projet` : retirer `disabled`, appeler `void app.setProjectArchived(proj.project_id, !proj.archived)`.

---

## Étape 5 — Portes de validation bloquantes (à exécuter séquentiellement — TOUTES à code retour 0)

1. **Vérification TypeScript / Svelte :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` -> **code 0 (0 erreur)**.
2. **Build frontend UI v2 (`dist/index.html` synchronisé) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` -> **code 0**.
3. **Compilation Rust complète :**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0 (0 erreur)**.
4. **Clippy strict (Clôture définitive A1 + S1) :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **OBLIGATOIRE : code 0 (0 warning, 0 erreur)** !
5. **Suite complète des tests Rust :**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (100 % PASS)**.
6. **Contrôle modularité & zéro `egui` / zéro `#[allow(dead_code)]` ajouté :**
   - **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
   - **0 occurrence** de `ImportScreen` ou `contextToast` ou `mode egui` dans `resources/ui-v2/src/`.
7. **Rapport obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-S1-REPORT.md` contenant :
   - Les fichiers créés, supprimés et modifiés avec leurs tailles exactes en octets.
   - Les codes retour et sorties exactes des 6 portes ci-dessus (notamment la confirmation **Clippy `--all-targets -- -D warnings` = code 0**).
   - Les éventuels points d'attention pour le **Lot S2** (SSOT Timelines, Parcours Prod & Ateliers Studio).
