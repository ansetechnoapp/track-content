# LOT-VS2-SPEC — Finitions VS1 (Étape 0) & Yeux Natifs Agent (`editing-studio preview capture` + `desktop screenshot`)

Date : 2026-12-15  
Plan directeur : `native/track-content-desktop/docs/visual-sync-evolution/MASTER-PLAN.md`  
Protocole agent : `native/track-content-desktop/docs/agent-first/VISUAL-VERIFICATION-PROTOCOL.md`  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/visual-sync-evolution/LOT-VS2-REPORT.md`

---

## 0. Fichiers Protégés, Budgets & Garde-fous Absolus

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

### 0.2 Plafonds de Modularité & Hygiène
- Créer des sous-modules dédiés et compacts :
  - `src/editing_studio/preview_capture.rs` : **`<= 24 Ko`** (rendu déterministe hors-ligne d'une frame ou planche-contact depuis la vraie `Composition` SQLite via `image` + `resvg` + helper FFmpeg protégé existant pour les clips vidéo)
  - `src/ui_v2/screenshot.rs` : **`<= 14 Ko`** (capture native Windows via `windows-sys` `PrintWindow(..., PW_RENDERFULLCONTENT)` + recadrage par zone `image::imageops::crop_imm`, 0 nouvelle crate Cargo)
- **0 fichier Rust `> 204 800` o**, **0 fichier UI v2 `> 46 080` o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** (`tests/no_unprotected_commands.rs` 100 % PASS — utiliser uniquement `crate::process_utils` / helpers protégés existants si FFmpeg est appelé), **0 `<form>` sous `components/planner/`**, **0 nouvelle couleur hex** dans UI v2 (100 % `tokens.css`).
- **`svelte-check` à `0 errors and 0 warnings`**, **`cargo clippy --bins --tests -- -D warnings` à `0 warning`**.

---

## 1. Étape 0 — Les 3 Finitions d'Audit du Lot VS1 (Bloquantes)

Appliquer ces 3 retouches chirurgicales avant d'implémenter VS2 :

### 1.1 Style CSS manquant sur `.stage-follow-btn` (`resources/ui-v2/src/styles/studio-preview.css`)
- Ajouter les règles 100 % `tokens.css` (Clair & Sombre) pour le bouton `◎ Suivre l’agent` déjà rendu dans `PreviewHeaderBar.svelte` :
  ```css
  .stage-follow-btn {
    height: 24px;
    padding: 0 8px;
    border: 1px solid var(--separator);
    border-radius: 999px;
    background: var(--bg-panel-raised, var(--bg-surface-hover));
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .stage-follow-btn:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .stage-follow-btn.active {
    border-color: var(--accent-stroke, var(--accent));
    background: var(--accent-soft);
    color: var(--accent);
  }
  .stage-follow-btn.paused {
    border-color: var(--warning);
    background: var(--warning-soft);
    color: var(--warning);
  }
  ```

### 1.2 Bail `TimelineAll` + Checkpoint & Focus Live sur `timeline edit`, `replace-asset`, `sync-assets`
1. Dans `src/agent_cli/editing_studio/timeline.rs` :
   - Passer `TimelineWriteGuard` et `begin_timeline_write` en `pub(super)` (`#[cfg(not(test))]`).
   - Dans `pub fn edit(request_path: &str)` : après `write_guard.finish(&saved)`, extraire un `focus_timecode_us: Option<i64>` depuis le premier clip inséré/modifié dans `request.operations` (ou `operation_results` / premier `start_us` disponible) et appeler `crate::ui_bridge::cli_notify::notify_composition_changed_with_focus(&request.project_id, &request.composition_id, saved.revision, false, focus_timecode_us, Some(&format!("{} opération(s) timeline", request.operations.len() + request.sequence_operations.len())), Some(&owner_label))`.
2. Dans `src/agent_cli/editing_studio/timeline_assets.rs` :
   - Dans `replace_asset` : charger la composition avant remplacement et acquérir `begin_timeline_write(&request.project_id, &comp, "Remplacement média")` (`#[cfg(not(test))]`), puis appeler `write_guard.finish(...)` avec la composition sauvegardée.
   - Dans `sync_assets` : lorsque `!dry_run`, charger la composition avant synchronisation, acquérir `begin_timeline_write(project_id, &comp, "Synchronisation des médias")`, et appeler `write_guard.finish(...)` si `report.updated_count > 0`.

### 1.3 Débrayage automatique `studioLiveSync.pauseByUser()` sur interaction manuelle
- Sans modifier `studio.svelte.ts` ni `StudioPreviewStage.svelte` :
  - Dans `resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` : appeler `studioLiveSync.pauseByUser()` lorsque l'utilisateur saisit un timecode (`commitTc`), clique `Début`, `Image précédente`, `Image suivante` ou `Arrêter`.
  - Dans `resources/ui-v2/src/components/studio/timeline/UnifiedTimelineRuler.svelte` (ou l'écouteur de scrub de la règle dans `StudioTimelineStrip.svelte` — vérifier le plus petit fichier) : appeler `studioLiveSync.pauseByUser()` lorsque l'utilisateur clique/scrubbe manuellement sur la règle temporelle.
  - Garantit que l'agent ne vole jamais la tête de lecture pendant une inspection humaine, et que l'utilisateur reprend le suivi en 1 clic sur `◎ Suivre l’agent`.

---

## 2. Étape 1 — Yeux Montage (Vérité Composition SQLite) : `editing-studio preview capture`

### 2.1 Nouveau Module `src/editing_studio/preview_capture.rs` (`<= 24 Ko`)
Déclarer `pub mod preview_capture;` dans `src/editing_studio/mod.rs` et ré-exporter `PreviewCaptureOptions`, `PreviewCaptureFrameInfo`, `PreviewCaptureReport`, `capture_composition_preview_from_store`.

#### Modèles de sortie (`#[derive(Clone, Debug, Serialize, Deserialize)]`)
- **`PreviewCaptureOptions`** :
  - `project_id: String`
  - `composition_id: String`
  - `timecode_sec: Option<f64>` *(mutuellement exclusif avec `contact_sheet_count` ; si les deux sont `None`, capture `timecode_sec = Some(0.0)`)*
  - `contact_sheet_count: Option<usize>` *(borné `2..=12`, ex. `6` → grille 3 colonnes × 2 lignes)*
  - `width: Option<u32>` *(borné `320..=1920`, défaut `960` pour frame unique, défaut `1440` pour planche-contact soit 3 vignettes de `480×270`)*
  - `output_path: Option<PathBuf>` *(si omis, écrit dans `<project_dir>/docs/agent-captures/preview-<cid-8>-<mode>-<ts>.png` ou repli `<desktop_root>/agent-snapshots/preview-...png`)*
- **`PreviewCaptureFrameInfo`** :
  - `timecode_sec: f64`
  - `active_visual_clip_ids: Vec<String>`
  - `active_visual_asset_names: Vec<String>`
  - `active_text_clip_ids: Vec<String>`
  - `visible_script_text_overlay: bool` *(true si un `text_clip` actif appartient à une piste visible nommée `Script` ou de rôle script/sous-titre superposé)*
  - `missing_asset_paths: Vec<String>`
- **`PreviewCaptureReport`** :
  - `project_id: String`, `composition_id: String`, `revision: u64`
  - `mode: String` (`"single_frame"` ou `"contact_sheet"`)
  - `output_path: String`, `sha256: String`, `byte_len: u64`
  - `width: u32`, `height: u32`
  - `composition_duration_sec: f64`
  - `missing_asset_count: usize`
  - `visible_script_text_overlay_frames: usize`
  - `frames: Vec<PreviewCaptureFrameInfo>`

#### Moteur de rendu déterministe fidèle à la vraie `Composition` SQLite
Pour chaque `timecode_us` demandé, composer un `image::RgbaImage` aux dimensions `(frame_w, frame_h)` (respectant exactement `comp.width / comp.height`) :
1. **Fond & Stage World (`comp.stage_world`) :**
   - Peindre le fond depuis `stage_world.background_hex` (et dégradé vertical doux vers `gradient_hex` s'il est défini), sinon noir ardoise `#0d0f14`.
2. **Sélection des calques actifs au `timecode_us` :**
   - Construire `visible_track_ids` (pistes où `track.visible == true`) et l'index d'ordre de piste (du fond vers le premier plan).
   - Ignorer tout clip dont `clip_id` est dans `comp.disabled_clip_ids` ou dont `track_id` a `visible == false`.
   - **Visuels actifs (`image_clips` + `video_clips` couvrant `start_us <= timecode_us < start_us + duration_us`) :**
     - Pour un `ImageClip` : résoudre l'asset dans `comp.assets` (`asset.path` = **vrai fichier interne de la composition**).
       - Si le fichier n'existe pas ou échoue au décodage : enregistrer dans `missing_asset_paths` et dessiner un bandeau rouge d'alerte visible via `resvg` (`ASSET MANQUANT : <name>`).
       - Si `.svg` : rasteriser avec `resvg` aux dimensions cible ; sinon décoder avec `image::open`.
       - Appliquer le mode de cadrage (`comp.clip_fit_modes` / `comp.default_fit_mode` : `Contain` / `Cover`) + `opacity` / `scale` / `x_percent` / `y_percent` de base et composer en alpha-blending sur le canevas.
     - Pour un `VideoClip` : si un binaire FFmpeg local est disponible via le helper protégé existant du crate (`crate::editing_studio::...` — **zéro `std::process::Command::new` direct**), extraire 1 frame PNG temporaire au temps source exact (`source_in_us + (timecode_us - start_us) * rate`) et la composer ; si FFmpeg est indisponible en test unitaire, dessiner un panneau neutre annoté `VIDEO: <name>` sans paniquer.
   - **Overlays `text_clips` actifs sur pistes `visible == true` :**
     - Détecter `visible_script_text_overlay` si la piste du `text_clip` s'appelle `"Script"` (insensible à la casse).
     - Générer un overlay SVG propre (position `x_percent` / `y_percent`, `font_size_px` mis à l'échelle `frame_h / comp.height`, `color_hex`, fond semi-transparent si `box_style` présent, échappement XML strict) et le rasteriser via `resvg` sur le canevas.
   - **Vignette `stage_world` :** si `stage_world.vignette > 0.0`, appliquer un léger assombrissement radial des coins.
3. **Mode `--contact-sheet N` (`2..=12`) :**
   - Choisir `N` timecodes répartis sur `[min(2.0s, dur*0.05) .. max(0.0, dur - 1.0s)]` de façon déterministe et croissante (couvrant le Hook, les actes intermédiaires et la fin).
   - Disposer les `N` vignettes sur une grille compacte (`cols = 3` si `N >= 3` sinon `2`, `rows = ceil(N / cols)`), séparées par une gouttière de `8 px` sur fond `#0b0e14`, avec une légende nette (`#01 · 00:02.0 · s001.png`) rendue via `resvg` en bas de chaque vignette.
4. **Écriture atomique & empreinte :**
   - Créer le dossier parent si nécessaire, encoder en PNG via `RgbaImage::save`, calculer `sha256` via `hash_file`, et retourner `PreviewCaptureReport`.

### 2.2 Parité CLI / RPC / SSOT pour `editing-studio preview capture`
1. **CLI (`src/agent_cli/editing_studio.rs` + nouveau handler dans `timeline_assets.rs` ou `src/agent_cli/editing_studio/preview_capture.rs`) :**
   - `editing-studio preview capture <project-id> <composition-id> [--timecode <sec> | --contact-sheet <N>] [--width <px>] [--out <path.png>]`
2. **JSON-RPC (`src/ui_bridge/studio_timeline_ops.rs` + `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.preview.capture` (`projectId`, `compositionId`, `timecodeSec?`, `contactSheetCount?`, `width?`, `outputPath?`).
3. **Registre SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer `cli.editing_studio.preview.capture` (RPC `studio.preview.capture`, `RiskLevel::Read`, mots-clés `"preview"`, `"capture"`, `"contact-sheet"`, `"frame"`, `"audit"`, `"visual"`).

---

## 3. Étape 2 — Yeux Interface (Vérité Fenêtre Desktop) : `desktop screenshot`

### 3.1 Nouveau Module `src/ui_v2/screenshot.rs` (`<= 14 Ko`)
1. **Capture native Windows sans aucune nouvelle dépendance Cargo (`#[cfg(windows)]`) :**
   - Déclarer les constantes/structs Win32 nécessaires depuis `windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::{GetClientRect, PrintWindow}}` (déjà activées dans `Cargo.toml`).
   - Implémenter `capture_window_to_png(window: &tao::window::Window, crop_px: Option<CapturePixelRect>, output_path: &Path) -> Result<CapturedImageMeta, String>` :
     - Récupère le `HWND` natif de `window` via `wry::raw_window_handle::HasWindowHandle` (même pattern exact que `src/ui_v2/cef_compositor.rs`).
     - Lit `GetClientRect(hwnd, &mut rect)` → rejette proprement si fenêtre minimisée (`width == 0 || height == 0`).
     - Crée un DIB 32-bit top-down (`biHeight = -(height as i32)`) via `CreateCompatibleDC` + `CreateDIBSection`, sélectionne le bitmap, appelle `PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT)` (`PW_RENDERFULLCONTENT = 0x0000_0002`, avec fallback `PrintWindow(hwnd, mem_dc, 0)` si retourne 0).
     - Convertit le buffer BGRA top-down en RGBA (`image::RgbaImage`), libère proprement tous les handles GDI (`SelectObject`, `DeleteObject`, `DeleteDC`, `ReleaseDC`) via un guard RAII.
     - Si `crop_px` est fourni et valide (borné dans `[0..width, 0..height]` avec largeur/hauteur `>= 16 px`), recadre avec `image::imageops::crop_imm(...).to_image()`.
     - Écrit le PNG sur `output_path` et retourne `{ width, height, byte_len, sha256 }`.
   - Implémenter une fonction pure testable hors-ligne `clamp_zone_rect(logical: ZoneRect, scale: f64, img_w: u32, img_h: u32) -> Option<CapturePixelRect>` (testée sans fenêtre ni GDI).
   - Sous `#[cfg(not(windows))]`, retourner une erreur explicite `"Capture fenêtre native disponible uniquement sur Windows."`.

### 3.2 Coordonnées de Zones DOM (`resources/ui-v2/src/lib/uiStateSync.svelte.ts`)
- Dans `resources/ui-v2/src/lib/uiStateSync.svelte.ts` (sans toucher `state.svelte.ts` ni `studio.svelte.ts`), ajouter dans le payload synchronisé vers `desktop.ui_state.sync` une carte légère `zoneRects` mesurée via `getBoundingClientRect()` sur les sélecteurs stables existants (uniquement si montés et visibles `width > 20 && height > 20`) :
  - `preview` : `.stage-frame` ou `.studio-island:has(.stage-frame)`
  - `timeline` : `.studio-timeline-shield-wrap` ou `.tl-strip`
  - `work_panel` : `.work-panel`
  - `sidebar` : `.sidebar`
  - `planner` : `.pc-screen`

### 3.3 Pont Live RPC `desktop.screenshot` & CLI `desktop screenshot`
1. **Canal synchrone léger sur `BridgeContext` (`src/ui_bridge/handlers.rs` + `src/ui_v2/mod.rs`) :**
   - Ajouter sur `BridgeContext` un canal dédié `screenshot_tx: Sender<ScreenshotRequest>` (où `ScreenshotRequest { zone: String, output_path: PathBuf, reply: Sender<Result<Value, String>> }`), sans modifier `WindowCommand: Copy`.
   - Dans `UiV2HostApp::tick()` (`src/ui_v2/mod.rs`) : drainer `self.bridge.drain_screenshot_requests()`, résoudre le `crop_px` depuis `zone` + `ui_live_state.zoneRects` + `window.scale_factor()`, appeler `screenshot::capture_window_to_png(...)`, et renvoyer la réponse JSON sur `reply`. Réveiller immédiatement la boucle d'événements via `HostWakeup` lors de l'envoi d'une requête RPC (timeout 5 s).
2. **JSON-RPC (`src/ui_bridge/handlers.rs`) :**
   - Route `"desktop.screenshot"` (`zone?: "full"|"preview"|"timeline"|"work_panel"|"sidebar"|"planner"`, `outputPath?: string`) : valide `zone`, résout le chemin de sortie par défaut `<desktop_root>/agent-snapshots/desktop-<zone>-<ts>.png`, envoie sur `screenshot_tx` + réveille la fenêtre, attend la réponse (`<= 5 s`) et retourne `{ path, zone, zoneFallback, width, height, byteLen, sha256, activeScreen, activeStudioView }`.
3. **CLI (`src/agent_cli/desktop.rs`) :**
   - `desktop screenshot [--zone full|preview|timeline|work_panel|sidebar|planner] [--out <path.png>]` : poste vers le pont local vivant (`ui-v2-session.json` → `POST /api/rpc` méthode `desktop.screenshot`, même pattern que `try_inspect_live_bridge`). Si l'application Desktop n'est pas ouverte, retourne une erreur claire `desktop_not_running` pointant vers `editing-studio preview capture`.
4. **Registre SSOT (`src/agent_registry/catalog_cli.rs` + `src/ui_bridge/parity_contract_tests.rs`) :**
   - Enregistrer `cli.desktop.screenshot` (RPC `desktop.screenshot`, `RiskLevel::Read`, mots-clés `"screenshot"`, `"capture"`, `"visuel"`, `"ecran"`, `"fenetre"`, `"ui"`, `"audit"`).
   - Ajouter `src/editing_studio/preview_capture.rs` et `src/ui_v2/screenshot.rs` dans `src/ui_bridge/parity_contract_tests.rs`.

---

## 4. Étape 3 — Tests Unitaires Hors-Ligne & Portes de Validation (`--jobs 2`)

### 4.1 Tests unitaires hors-ligne exigés (0 réseau, 0 fenêtre requise)
1. **`preview_capture_single_frame_renders_real_asset_and_detects_visible_script_track`** (`preview_capture.rs`) :
   - Crée un store isolé avec une `Composition` contenant une image verte `200×200` et un `text_clip` sur une piste `"Script"` (`visible: true`), appelle `capture_composition_preview_from_store` → vérifie PNG valide non vide, pixel central vert (vrai média rendu), `missing_asset_count == 0` et `visible_script_text_overlay == true` ; passe ensuite la piste `"Script"` à `visible: false` → vérifie `visible_script_text_overlay == false`.
2. **`preview_capture_contact_sheet_renders_6_tiles_and_reports_missing_asset`** (`preview_capture.rs`) :
   - Crée une composition avec 2 images (dont 1 fichier interne supprimé) sur 18 s, appelle `--contact-sheet 6` → vérifie 6 frames dans `report.frames`, dimensions grille cohérentes, PNG valide, et `missing_asset_count >= 1`.
3. **`screenshot_clamp_zone_rect_scales_clamps_and_rejects_degenerate_boxes`** (`src/ui_v2/screenshot.rs`) :
   - Teste l'échelle HiDPI (`1.25×`, `1.5×`), le bornage aux limites de l'image, et le rejet propre des rectangles `< 16 px` ou hors cadre.

### 4.2 Portes de Validation Séquentielles (`--jobs 2`)
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error, 0 warning**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 preview_capture -- --test-threads=1`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 screenshot -- --test-threads=1`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **7/7 PASS**
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**
10. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0**

### 4.3 Validation Réelle Immédiate sur EP01 ASML (`00000017`)
Une fois le binaire debug compilé (Porte 10), exécuter le smoke test réel de la nouvelle commande sur EP01 ASML :
```text
native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio preview capture projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917 --contact-sheet 6 --out project/00000017/docs/retouch-preview/ep01-asml-contact-sheet.png
```
Vérifier :
- `exit 0`, fichier `project/00000017/docs/retouch-preview/ep01-asml-contact-sheet.png` créé et `> 100 Ko`,
- `missing_asset_count == 0`,
- `visible_script_text_overlay_frames == 0`,
- 6 frames réparties sur les 4 actes avec leurs vrais `active_visual_asset_names` (`s001.png`…`s087.png`).

### 4.4 Rapport Attendu
Écrire `native/track-content-desktop/docs/visual-sync-evolution/LOT-VS2-REPORT.md` incluant :
- Preuve des 3 finitions VS1 (Étape 0) et tailles exactes en octets de tous les fichiers créés/modifiés (`0` fichier protégé touché, `0` Rust `> 200 Ko`, `0` UI v2 `> 45 Ko`).
- Sorties exactes des 10 portes de validation (`0` error / `0` warning `svelte-check`, `0` warning Clippy, `no_unprotected_commands` 7/7 PASS, `Invoke-MaintenanceGate.ps1` PASS).
- Sortie JSON complète du smoke test réel `editing-studio preview capture --contact-sheet 6` sur EP01 ASML.
- `git status --short` (ne pas faire de commit avant audit Cloud).
