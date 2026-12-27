# LOT-S1-REPORT — Clôture Clippy A1, Assainissement du Shell & Rationalisation UI v2

Date : 2026-12-09  
Statut : **VALIDÉ (6/6 portes à code retour 0)**

---

## 1. Inventaire des fichiers & tailles exactes

### Nouveaux fichiers UI v2 créés
- `native/track-content-desktop/resources/ui-v2/src/components/WorkPanelMediaViewer.svelte` : **4 977 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/screens/ProjectsImportTab.svelte` : **3 937 octets**

### Fichier UI v2 supprimé
- `native/track-content-desktop/resources/ui-v2/src/components/screens/ImportScreen.svelte` *(absorbé dans `ProjectsImportTab.svelte` et `ProjectsScreen.svelte`)*

### Fichiers Rust modifiés
- `native/track-content-desktop/src/editing_studio/native_playback/video.rs` : **13 954 octets**
- `native/track-content-desktop/src/editing_studio/native_playback/engine.rs` : **65 133 octets**
- `native/track-content-desktop/src/editing_studio/native_playback/mod.rs` : **486 octets**
- `native/track-content-desktop/src/agent_runtime/mod.rs` : **3 670 octets**
- `native/track-content-desktop/src/ui_bridge/mod.rs` : **42 677 octets**
- `native/track-content-desktop/src/ui_bridge/handlers.rs` : **17 521 octets**
- `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs` : **28 482 octets**
- `native/track-content-desktop/src/ui_bridge/handlers/projects_handlers.rs` : **12 457 octets**

### Fichiers UI v2 modifiés
- `native/track-content-desktop/resources/ui-v2/src/lib/activityBar.ts` : **3 289 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` : **42 196 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` : **19 664 octets**
- `native/track-content-desktop/resources/ui-v2/src/App.svelte` : **8 003 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/Tabstrip.svelte` : **1 746 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/ActivityBar.svelte` : **6 768 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` : **21 013 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/PopoverHost.svelte` : **25 264 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/WorkPanel.svelte` : **15 045 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/screens/WorkspaceScreens.svelte` : **1 068 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/screens/ProjectsScreen.svelte` : **9 329 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/screens/home/HomeScreen.svelte` : **6 874 octets**

---

## 2. Portes de validation (Étape 5)

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **code 0** (`svelte-check found 0 errors and 75 warnings in 34 files`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **code 0** (`dist/index.html` régénéré, `✓ 362 modules transformed`).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** : **code 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** : **code 0** (0 warning, 0 erreur sur `--all-targets`, sans aucun `#[allow(dead_code)]` ajouté).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** : **code 0** (`1280 passed; 0 failed; 3 ignored`).
6. **Contrôle modularité & références interdites** :
   - 0 fichier UI v2 > 46 080 octets (`ui_oversize: []`).
   - 0 fichier `.rs` > 204 800 octets (`rs_oversize: []`).
   - 0 occurrence de `ImportScreen`, `contextToast` ou `mode egui` dans `resources/ui-v2/src/` (`bad_refs: []`).

---

## 3. Points d'attention pour le Lot S2
- `state.svelte.ts` atteint **42 196 octets** (sous le plafond de 46 080 octets) : prévoir son découpage modulaire (ex. `state/projects.svelte.ts`, `state/workPanel.svelte.ts`) si le Lot S2 y ajoute de nouveaux états.
- `Cargo.toml` n'a pas été modifié.

---

## 4. Revalidation post-audit S1

Les 6 correctifs chirurgicaux de `LOT-S1-AUDIT.md` ont été appliqués et revalidés séquentiellement :

1. **Correctif 1 (Sécurité sandbox `/api/media`) :** `is_allowed_ui_media_path` passé `pub(crate)` dans `ui_bridge/mod.rs`, vérification stricte ajoutée dans `shell_handlers::handle_work_panel_open_media_file` avant toute ouverture, suppression de `allow_picked_media_path` hors dialogue `rfd`, et ajout du test `ui_bridge::tests::open_media_file_rejects_paths_outside_allowed_roots`.
2. **Correctif 2 (Crash Svelte 5 `each_key_duplicate`) :** Suppression du doublon `'projects'` dans `QUICK_SPACES` de `Sidebar.svelte`.
3. **Correctif 3 (Sync live A1 & Timeout `rfd`) :** Support de `activeScreen` / `activeStudioView` sur `navigation.changed`, normalisation de `payload` sur `agent.messages.updated`, retrait de `syncActivityDrawerToScreen()` dans `settings.changed`, resynchronisation dans `closeTab()`, et ajout de `'work_panel.pick_media_file'` dans `LONG_METHODS` de `ipc.ts`.
4. **Correctif 4 (`WorkPanelMediaViewer.svelte`) :** Icône `folder`, classes `btn sm` / `btn sm primary`, et jetons CSS de `tokens.css` (`--bg-surface`, `--bg-surface-hover`, `--separator`, `--text-primary`).
5. **Correctif 5 (Désarchivage `Info.md` & `ProjectsScreen.svelte`) :** Priorité au champ explicite `- Statut du projet : actif` dans `project_registry_sync.rs` (+ test `explicit_active_status_overrides_historical_archived_link_state`), masquage du bouton `Médias` sur les projets archivés, et libellés français `Tous`, `Vidéo`, `Image`, `Audio`.
6. **Correctif 6 (`parity_contract_tests.rs`) :** Ajout de `WorkPanelMediaViewer.svelte` et `ProjectsImportTab.svelte` dans `expected_paths`.

### Résultats des portes de revalidation
- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **code 0** (`0 errors`)
- `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **code 0** (`dist/index.html` régénéré)
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` : **code 0**
- `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` : **code 0** (0 warning, 0 `#[allow(dead_code)]` ajouté)
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` : **code 0** (`1282 passed; 0 failed; 3 ignored`)
- **Modularité :** 0 fichier UI v2 > 46 080 octets (`state.svelte.ts` : **43 159 octets**), 0 fichier `.rs` > 204 800 octets.
