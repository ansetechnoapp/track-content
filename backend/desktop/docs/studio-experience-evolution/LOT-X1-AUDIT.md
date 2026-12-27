# LOT-X1-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-X1

Date : 2026-12-16  
Périmètre audité : **100 % des fichiers créés/modifiés du Lot X1** (`LOT-X1-REPORT.md`, `studio.svelte.ts`, `studioSilence.ts`, `studioClipboardHistory.ts`, `studioProxies.svelte.ts`, `cef_idle_reaper.rs`, `proxies.rs`, `studio_proxies.rs`, `media-proxies-request.v1.schema.json`, `InspectorProjectDetails.svelte`, `PreviewCanvasLayers.svelte`, `hyperframes_studio.rs`, `ui_v2/mod.rs`, `sites/media_helpers.rs`, `ui_bridge/inspect.rs`, `studio_dispatch.rs`, `timeline_assets.rs`, `catalog_cli_studio_ext.rs`, `Capture-PerfBaseline.ps1`, `maintenance-gate-report.md`, `perf-baseline.json`).  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 bugs fonctionnels critiques + 1 finition UI/garde-bail + 2 dépassements légers de budget modularité) avant validation définitive du Lot X1 et passage au Lot X2.**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **8 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`.
- **Portes qualité au vert :** `pnpm check` (`0 errors, 0 warnings`), `pnpm build` (97 assets), `cargo clippy --bins --tests -- -D warnings` (`0 warning`, `0 #[allow(dead_code)]`), `no_unprotected_commands` (`7/7 PASS`), `Invoke-MaintenanceGate.ps1` (`PASS`, `FAIL: 0, WARN: 0`), `Capture-PerfBaseline.ps1` (`0` non-ASCII, `0` erreur AST), et `desktop inspect --depth summary` en release en **`23 ms`**.
- **T02 HyperFrames lazy boot (`hyperframes_studio.rs`) & `CefIdleReaper` (`cef_idle_reaper.rs`) :** gardes `visible` sur `auto_open_pending` + `open(...)`, `sleep_idle_surface`, et 3+6 tests verts.

---

## Correctif 1 (CRITIQUE — Résolution projet, composition et CLI cassées sur les vrais projets) — `src/editing_studio/proxies.rs` & `src/agent_cli/editing_studio/timeline_assets.rs`

### Défauts constatés dans le code
1. **`resolve_canonical_project_dir(project_id)` (`proxies.rs:244`) :** fait `root.join(project_id)` au lieu de résoudre `project.folder_id` via le registre canonique (`crate::project_registry_sync::read_canonical_projects(&[])`). Sur tout vrai projet dont `project_id != folder_id` (ex. UUID vs `00000017`), l'appel échoue avec `"Projet introuvable"`. De plus, `raw_dir.starts_with(&root)` est testé **avant** `canonicalize()`, ce qui ne protège pas contre `..`.
2. **`load_project_video_assets(...)` (`proxies.rs:369`) :** replie `composition_id == None` sur `"default"`. Or les compositions réelles ont des IDs UUID (jamais `"default"`) : tout appel sans `compositionId` (CLI par défaut, ainsi que `setEnabled` / `buildAll` / `cancel` / `clear` dans `studioProxies.svelte.ts`) retourne toujours `totalVideoCount: 0, items: []` !
3. **CLI `media_proxies` (`timeline_assets.rs:906`) :** quand `--project` est omis, lit la première entrée arbitraire de `fs::read_dir(&root)` au lieu du projet actif enregistré dans SQLite (`Database::open()?.setting_value("active_project_id")`).
4. **Audio perdu en aperçu proxy (`proxies.rs::encode_540p_proxy`) :** l'option `-an` supprime la piste audio des proxies, rendant muets en aperçu les clips vidéo qui ont leur son source actif (non muté).

### Corrections exactes
1. **`resolve_canonical_project_dir(project_id)` :**
   - Résoudre `canonical_root = discover_canonical_project_root()?.canonicalize()?`.
   - Chercher `project` dans `crate::project_registry_sync::read_canonical_projects(&[])?` par `p.project_id == trimmed || p.folder_id == trimmed` (repli direct sur `canonical_root.join(trimmed)` uniquement si `trimmed` ne contient aucun séparateur ni `..`).
   - Canonicaliser `project_dir` **puis** vérifier `project_dir.starts_with(&canonical_root)` et `project_dir.is_dir()`.
2. **`load_project_video_assets(...)` :**
   - Retourner `(Option<String>, Vec<CompositionAsset>)` avec le vrai `composition_id` résolu : si `composition_id` est `Some(id)` chercher cet ID, sinon sélectionner la première composition (ou la plus récemment modifiée, `comps.sort_by_key(|c| c.updated_at_ms); comps.pop()`) et renseigner `ProjectProxyStatus.composition_id` avec cet ID réel.
3. **`encode_540p_proxy` :**
   - Remplacer `"-an"` par `"-c:a", "aac", "-b:a", "96k"` (FFmpeg préserve proprement le son si un flux audio existe et ignore automatiquement s'il n'y en a pas, évitant toute coupure sonore en aperçu).
4. **CLI `media_proxies` (`timeline_assets.rs`) :**
   - Lorsque `--project` est omis, lire en priorité `active_project_id` depuis `crate::storage::Database::open()` (`setting_value("active_project_id")`), puis en repli le premier projet non archivé de `read_canonical_projects(&[])`.
5. **Test unitaire supplémentaire dans `proxies.rs` :** vérifier le rejet d'un traversal `"../etc"` dans `resolve_canonical_project_dir`.

---

## Correctif 2 (CRITIQUE — Veille CEF `Sites` inopérante sur `FlowBrowser` + `hf_running` incomplet) — `src/sites/flow_browser/lifecycle.rs`, `src/sites/media_helpers.rs` & `src/ui_v2/mod.rs`

### Défauts constatés dans le code
1. **`sites::Workspace::is_cef_running()` (`sites/media_helpers.rs:1081`) :** teste `self.flow_browser.presentation_phase_label() != "hidden"`. Dès que l'utilisateur quitte l'écran `Navigateur`, la phase passe à `"hidden"` → `is_cef_running()` renvoie `false` → `CefIdleReaper` croit que CEF est arrêté et **ne démarre jamais le compte à rebours de 180 s**.
2. **`sites::Workspace::sleep_idle_browser()` (`sites/media_helpers.rs:1104`) :** ne vérifie que `host.has_view(Surface::Sites)` et n'appelle jamais la fermeture de `self.flow_browser`. Or en mode `FlowBrowser`, le processus `track-content-browser.exe` vit dans `self.flow_browser.session` (et `host.has_view(Surface::Sites)` vaut `false`) : **les processus CEF du navigateur ne sont jamais mis en veille**.
3. **`sites::Workspace::is_busy_for_idle_reaper()` :** ignore `import_busy()`, le picker actif (`controller.state.phase.picking()`), `restore_pending()`, `background_requested` et `controlled` (session contrôlée par un agent).
4. **`src/ui_v2/mod.rs:553` :** `hf_running` ne vérifie que `host.has_view(Surface::HyperframesStudio)` sans inclure un éventuel serveur `owned_previews` encore actif dans `hyperframes_workspace`.

### Corrections exactes
1. Dans `src/sites/flow_browser/lifecycle.rs`, ajouter sur `FlowBrowser` :
   - `pub(in crate::sites) fn is_process_running(&self) -> bool` → `self.session.is_some() || self.startup_task.is_some()`
   - `pub(in crate::sites) fn is_busy_for_idle_reaper(&self) -> bool` → `self.closing_started.is_some() || self.startup_task.is_some() || self.resume_picker_after_mode_switch || self.import_busy() || self.controller.as_ref().is_some_and(|c| c.state.phase.picking()) || self.session.as_ref().is_some_and(|s| s.component.restore_pending()) || self.background_requested || self.controlled`
   - `pub(in crate::sites) fn sleep_idle_session(&mut self) -> bool` → si `!self.is_process_running()` retourner `false` ; sinon marquer `self.restore_on_next_open = true;` et déclencher la fermeture propre existante de `FlowBrowser` (réutiliser la méthode de fermeture de session existante dans `flow_browser.rs`), retourner `true`.
2. Dans `src/sites/media_helpers.rs` :
   - `is_cef_running()` délègue à `self.flow_browser.is_process_running()`.
   - `is_busy_for_idle_reaper()` délègue à `self.flow_browser.is_busy_for_idle_reaper() || self.restore_snapshot_requested`.
   - `sleep_idle_browser(host)` appelle `let closed_flow = self.flow_browser.sleep_idle_session();` ET `let closed_host = host.close_cef(Surface::Sites);` ; si l'un des deux est `true`, positionne `self.restore_snapshot_requested = true;` et retourne `true`.
3. Dans `src/hyperframes_studio.rs` + `src/ui_v2/mod.rs` :
   - Ajouter `pub fn has_active_resources(&self, host: &crate::webview_host::EmbeddedWebViewHost) -> bool` (`host.has_view(Surface::HyperframesStudio) || !self.owned_previews.is_empty()` sous `#[cfg(windows)]`, `false` sinon) et l'utiliser pour `hf_running` dans `src/ui_v2/mod.rs`.
4. Ajouter un test unitaire dans `src/sites/flow_browser/lifecycle.rs` validant `is_process_running()` / `is_busy_for_idle_reaper()` (y compris `controlled == true` et `background_requested == true`).

---

## Correctif 3 (CRITIQUE — Cycle de vie UI `studioProxies`, fallback `onerror` & style bouton `Proxy vidéo`)

### Défauts constatés dans le code
1. **`InspectorProjectDetails.svelte` :**
   - Utilise `class="insp-segmented proxy-segmented"` alors que `.insp-segmented` n'existe nulle part dans le CSS (les boutons `Activé` / `Désactivé` s'affichent sans style). Utiliser le même motif `.seg-btn` déjà utilisé 20 lignes plus haut pour `16:9 Paysage` / `9:16 Vertical` (dans une `.flat-row` propre 100 % `tokens.css`).
   - `studioProxies.init()` + `refresh(...)` n'est appelé que dans `InspectorProjectDetails.svelte`, qui est démonté dès qu'un clip est sélectionné ! Résultat : les proxies ne s'activent jamais pendant le montage si un clip est sélectionné au chargement.
2. **`studioProxies.svelte.ts` :**
   - `setEnabled`, `buildAll`, `cancel`, `clear` ne transmettent jamais `compositionId` (provoquant un reset de la liste sur la mauvaise composition). Mémoriser `activeCompositionId` (ou passer `compositionId` depuis `refresh` / `studio.activeCompId`).
   - Ne réinitialise pas et ne rafraîchit pas automatiquement sur changement de projet (`app.onProjectChanged`).
   - Ajouter un ensemble réactif `failedProxyPaths` + `markProxyFailed(proxyPath)` pour que si un fichier proxy est supprimé ou illisible en lecture, `resolvePlaybackPath(...)` bascule immédiatement et proprement sur `sourcePath`.
3. **`PreviewCanvasLayers.svelte` :**
   - Retirer l'appel inutile `studioProxies.resolvePlaybackPath(...)` sur la balise `<img>` (ligne 128 — réservé aux `<video>` uniquement).
   - Sur les `<video>` (ligne 103 et ligne 144), dans `onerror`, si l'URL en échec provient d'un proxy (`resolvedPath !== layer.path`), appeler `studioProxies.markProxyFailed(resolvedPath)` pour basculer automatiquement sur la source originale au lieu d'afficher une erreur bloquante.
4. **Initialisation globale :** appeler `studioProxies.init()` dans `studio.svelte.ts::init()` (et rafraîchir dans `studio.bootstrap` / `selectComposition` sans bloquer) afin que les proxies soient toujours connus dès l'ouverture du Studio, même lorsqu'un clip est sélectionné.

---

## Correctif 4 (HAUT — Parité garde-bail `workspace_leases` & propreté `studio_proxies.rs`)

1. **`src/workspace_leases/guard.rs` :** vérifier que `"studio.media.proxies.status"` est classé en lecture seule (non bloqué lorsqu'un agent détient un bail sur le projet), et que `studio.media.proxies.toggle` / `build` / `cancel` / `clear` sont bien gérés par la politique de bail (sans erreur inattendue).
2. **`src/ui_bridge/studio_proxies.rs` :** supprimer l'import inutilisé `json` et la ligne morte `let _ = json!({});`.

---

## Correctif 5 (HAUT — Respect strict des budgets de modularité fixés en `LOT-X1-SPEC.md`)

1. **`resources/ui-v2/src/lib/studio.svelte.ts` (actuellement `33 567 o` → ramener strictement `< 32 000 o`) :**
   - Déplacer les helpers/actions de pistes & marqueurs (`addTrackAtEnd`, `insertTrackRelative`, `duplicateTrack`, `copyTrack`, `renameTrack`, `moveTrack`, `deleteTrack`, `addMarkerAtPlayhead`, `addMarkerAtTime`, `deleteMarker`, `toggleWorkAreaTrack`, `toggleLinkSelection`, `moveOrTrimClip`) dans `studioClipboardHistory.ts` (ou `studioActions.ts`) en gardant 100 % des signatures publiques de `StudioState` intactes.
   - Vérifier la taille finale : **`studio.svelte.ts < 32 000` octets** (et `studioClipboardHistory.ts < 14 000` octets).
2. **`src/editing_studio/proxies.rs` (actuellement `26 667 o` → ramener `< 26 000 o`) :**
   - Compacter légèrement les fixtures répétitives de `mod tests` (helper `make_video_asset(id, path, w, h)`) afin que `proxies.rs` passe confortablement sous **`25 500` octets** tout en ajoutant le test traversal.

---

## Portes de Revalidation Séquentielles Obligatoires (`--jobs 2`, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter une section **`## 4. Revalidation post-audit X1`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X1-REPORT.md` :

1. Vérifier les 8 fichiers protégés (`0` modification), les tailles exactes (`studio.svelte.ts < 32 000 o`, `proxies.rs < 26 000 o`, `ui_v2/mod.rs < 34 000 o`, `0` Rust `> 204 800 o`, `0` UI v2 `> 46 080 o`) et `0 #[allow(dead_code)]`.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **code 0 (0 warning)**.
5. Tests ciblés (`-- --test-threads=1`, tous `0 failed`) :
   - `cef_idle_reaper`
   - `hyperframes_studio`
   - `flow_browser::lifecycle`
   - `proxies`
   - `workspace_leases`
   - `agent_registry`
   - `schemas`
   - `parity_contract_tests`
   - `--test no_unprotected_commands`
6. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **`PASS` (`FAIL: 0, WARN: 0`)**.
7. Builds incrémentaux `debug` + `release` (`--jobs 2`) + smoke tests CLI réels sur le binaire `release` :
   - `target/release/track-content-desktop.exe editing-studio media proxies status` *(vérifier que `projectId` est le vrai projet actif et que `compositionId` est résolu, plus `totalVideoCount` réel)*
   - `target/release/track-content-desktop.exe desktop inspect --depth summary` *(vérifier `< 1 s` et présence de `cefLifecycle`)*.
