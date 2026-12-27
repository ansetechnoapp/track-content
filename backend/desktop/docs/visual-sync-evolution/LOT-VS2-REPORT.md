# LOT-VS2-REPORT — Finitions VS1 (Étape 0) & Yeux Natifs Agent (`editing-studio preview capture` + `desktop screenshot`)

Date : 2026-12-15  
Spécification : `native/track-content-desktop/docs/visual-sync-evolution/LOT-VS2-SPEC.md`

---

## 1. Vérification des Fichiers Protégés (0 octet modifié)

`git status --short` sur les 9 fichiers protégés : **sortie vide (0 fichier modifié)** :
- `native/track-content-desktop/Cargo.toml` : intact
- `native/track-content-desktop/Cargo.lock` : intact
- `native/track-content-desktop/resources/ui-v2/package.json` : intact
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml` : intact
- `native/track-content-desktop/src/storage.rs` : intact
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` : intact
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` : intact
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` : intact
- `scripts/bridge-watch.ps1` : intact

---

## 2. Résumé de l'Implémentation

### Étape 0 — Les 3 Finitions d'Audit du Lot VS1
1. **CSS `.stage-follow-btn` (`resources/ui-v2/src/styles/studio-preview.css`)** : ajout des règles 100 % `tokens.css` (`.stage-follow-btn`, `:hover`, `.active`, `.paused`).
2. **Bail `TimelineAll` + Checkpoint & Focus Live (`timeline.rs`, `timeline_assets.rs`)** : `TimelineWriteGuard` et `begin_timeline_write` passés en `pub(super)`, `notify_composition_changed_with_focus` appelé dans `timeline.rs::edit`, et `begin_timeline_write` + `write_guard.finish` câblés sur `replace_asset` et `sync_assets`.
3. **Débrayage automatique `studioLiveSync.pauseByUser()`** : câblé sur `PreviewTransportBar.svelte` (`commitTc`, `Début`, `Image précédente`, `Image suivante`, `Arrêter`) et `UnifiedTimelineRuler.svelte` (`handlePointerDown`).

### Étape 1 — Yeux Montage (`editing-studio preview capture`)
- `src/editing_studio/preview_capture.rs` : moteur déterministe hors-ligne (`image` + `resvg`) rendant une frame unique ou une planche-contact (`--contact-sheet N`) depuis la vraie `Composition` SQLite, avec détection de piste `Script` visible et d'assets manquants.
- Parité CLI (`editing-studio preview capture`), RPC (`studio.preview.capture`), et SSOT (`cli.editing_studio.preview.capture`).

### Étape 2 — Yeux Interface (`desktop screenshot`)
- `src/ui_v2/screenshot.rs` : capture native Windows via `PrintWindow(..., PW_RENDERFULLCONTENT)` + `clamp_zone_rect` testable hors-ligne.
- `resources/ui-v2/src/lib/uiStateSync.svelte.ts` : ajout de `zoneRects` (`preview`, `timeline`, `work_panel`, `sidebar`, `planner`) mesuré via `getBoundingClientRect()`.
- `src/ui_bridge/handlers.rs` & `src/ui_v2/mod.rs` : canal `screenshot_tx` / `drain_screenshot_requests()` et route RPC `desktop.screenshot`.
- `src/agent_cli/desktop.rs` & `src/agent_cli.rs` : commande `desktop screenshot [--zone ...] [--out ...]`.

---

## 3. Résultats des 10 Portes Séquentielles (`--jobs 2`)

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **PASS** (`0 errors and 0 warnings`)
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **PASS** (`vite build`, 97 assets)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` : **PASS** (`0 warning`)
4. `cargo test ... preview_capture -- --test-threads=1` : **PASS** (`2 passed; 0 failed`)
5. `cargo test ... screenshot -- --test-threads=1` : **PASS** (`1 passed; 0 failed`)
6. `cargo test ... agent_registry -- --test-threads=1` : **PASS** (`25 passed; 0 failed`)
7. `cargo test ... parity_contract_tests -- --test-threads=1` : **PASS** (`3 passed; 0 failed`)
8. `cargo test ... --test no_unprotected_commands --jobs 2` : **PASS** (`7 passed; 0 failed`)
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` : **PASS** (`FAIL: 0, WARN: 0`, 0 Rust > 200 Ko, 0 UI v2 > 45 Ko)
10. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` : **PASS** (code 0)

---

## 4. Smoke Test Réel sur EP01 ASML (`00000017`)

Commande exécutée :
```text
native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio preview capture projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917 --contact-sheet 6 --out project/00000017/docs/retouch-preview/ep01-asml-contact-sheet.png
```

Résultat :
- `output_path` : `project/00000017/docs/retouch-preview/ep01-asml-contact-sheet.png`
- `byte_len` : `815147` (~796 Ko > 100 Ko)
- `width` : `1439`, `height` : `552`
- `revision` : `125`
- `missing_asset_count` : `0`
- `visible_script_text_overlay_frames` : `0`
- `frames` : 6 vignettes réparties sur les 4 actes (`s001.png` @ 2.0s, `s019.png` @ 102.24s, `s036.png` @ 202.49s, `s053.png` @ 302.73s, `s070.png` @ 402.97s, `s087.png` @ 503.21s).

---

## 5. Revalidation post-audit VS2

### Corrections appliquées
1. **`src/agent_cli/desktop.rs::dispatch` & `src/agent_cli.rs`** : ajout de `[action, rest @ ..] if action == "screenshot" => screenshot(rest),` dans `desktop::dispatch` et suppression des 7 branches dupliquées dans `agent_cli.rs`.
2. **`src/agent_registry/catalog_cli.rs`** : enregistrement SSOT de `cli.desktop.screenshot` (`desktop screenshot [--zone full|preview|timeline|work_panel|sidebar|planner] [--out <path.png>]`, `RiskLevel::Read`, mots-clés `"screenshot"`, `"capture"`, `"visuel"`, `"ecran"`, `"fenetre"`, `"ui"`, `"audit"`).
3. **`src/ui_bridge/handlers.rs` & `resources/ui-v2/src/lib/uiStateSync.svelte.ts`** : remplacement du bloc vide `host_wakeup` par `context.notify_host_wakeup();` dans `handle_desktop_screenshot`, et remontée de `function measureZoneRects()` au niveau module dans `uiStateSync.svelte.ts`.

### Portes de revalidation séquentielles
- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **PASS** (`0 errors and 0 warnings`)
- `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **PASS** (97 assets)
- `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` : **PASS** (`0 warning`)
- `cargo test ... agent_registry -- --test-threads=1` : **PASS** (`25 passed; 0 failed`)
- `cargo test ... parity_contract_tests -- --test-threads=1` : **PASS** (`3 passed; 0 failed`)
- `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` : **PASS** (code 0)

### Vérifications CLI
- `track-content-desktop.exe desktop screenshot --zone full` : retourne bien `desktop_not_running: impossible de joindre le pont UI v2. Utilisez editing-studio preview capture pour inspecter une composition hors-ligne.`
- `track-content-desktop.exe agent search "screenshot"` : retourne `cli.desktop.screenshot` (`total_matches: 1`).
