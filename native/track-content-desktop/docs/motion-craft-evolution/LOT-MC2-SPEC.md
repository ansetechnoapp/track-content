# LOT-MC2-SPEC — Actifs Réels (20 Logos SVG + 8/8 Composants 30 fps), SFX Tactiles v2, Capture UI Ciblée CEF & Mini-Export Test Rapide

- **Date :** 2026-12-22
- **Base Git :** `e20354f1` (`main`, MC1 validé)
- **Mode de livraison :** Code livré directement via Auto-Bridge v3 en 2 bundles atomiques (**MC2-1** puis **MC2-2**), suivi d'une **passe finale d'exécution pure** côté agent local (Maintenance Gate 6/6, build debug, `sync-agent-standard`, smoke tests réels et commit Git propre).

---

## 0. Fichiers protégés (NE JAMAIS MODIFIER)

- `native/track-content-desktop/Cargo.toml`, `Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`, `pnpm-lock.yaml`
- `native/track-content-desktop/src/storage/mod.rs`
- `native/track-content-desktop/browser-runtime/**`
- `scripts/bridge-watch.ps1`
- `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`
- `project/00000020/**` et `EP01-BENCHLAB-*.md`

---

## 1. Bundle MC2-1 — Logos SVG, 8/8 Composants 30 fps, Fix Runner CDP & SFX Tactiles v2

1. **Fix runner `resources/motion-runtimes/studio-motion-craft-render.mjs` :**
   - Nettoyage garanti de `%TEMP%\tc-mc-cdp-*` sous Windows : fermeture CDP, terminaison complète de `browserProc` (attente sortie + `taskkill /PID <pid> /T /F` sous Windows si nécessaire), puis jusqu'à 6 tentatives de `fs.rmSync(profileDir, { recursive: true, force: true })` espacées de 150 ms.
   - Dernier instant par défaut de `DomPreRenderAudit` aligné sur `durationSec * 0.95`.
2. **Bibliothèque locale de 20 logos vectoriels SVG (`src/editing_studio/brand_logos.rs`) :**
   - 20 marques clés Tech/SaaS (`zapier`, `make`, `n8n`, `github`, `slack`, `openai`, `anthropic`/`claude`, `google`, `stripe`, `notion`, `python`, `typescript`, `docker`, `aws`, `gmail`, `shopify`, `figma`, `vscode`, `discord`, `youtube`) avec couleur officielle et SVG propre sans réseau.
   - Injection automatique (`enrich_brand_object`) sur les marques/items/nœuds/compteurs/cartes/colonnes de tous les composants Motion Craft.
3. **3 derniers composants 30 fps (`8/8` au total dans `motion_craft.rs`, `motion-craft-stage.html`, `studio-motion-craft-request.v1.schema.json`) :**
   - `stacked_ui_cards` : 2 à 4 cartes en cascade inclinées (façon **CodeHead**) avec logos SVG, étiquette, titre et sous-texte.
   - `split_verdict_matrix` : matrice comparative 2 à 4 colonnes × 2 à 5 lignes révélée ligne par ligne avec coches vertes `✓` / croix rouges `✕` / valeurs mises en avant (façon **ByteByteGo**).
   - `chapter_card_clean` : ouverture de chapitre minimaliste avec numéro, logo SVG optionnel, titre, sous-titre et indicateur de progression.
   - Auto-lecture de `<capture>.meta.json` (`targetRectPx` + `sourceDate`) dans `ui_zoom_spotlight` + curseur animé et surligneur calé au pixel près.
4. **Refonte audio `src/editing_studio/sfx_pack.rs` (v2 tactile & audible) :**
   - Synthèse multi-couches avec filtre biquad 2ᵉ ordre, attaque transitoire `0,3 ms` sur les SFX percussifs/UI (`pop_badge`, `click_ui`, `hit_editorial`, `camera_shutter`, `typewriter_burst`), saturation douce `tanh`, normalisation crête `-1,5 dBFS` (et `room_tone_doc` bruit rose calibré à `-30 dBFS`).
   - Fichier marqueur `.sfx-version` (`sfx-v2`) pour régénérer automatiquement les anciens WAV v1 mis en cache.

---

## 2. Bundle MC2-2 — Capture UI Ciblée CEF (`browser capture-target`) & Mini-Export Test Rapide (`motion fast-preview`)

1. **`browser capture-target` (`src/browser_agent_cli.rs` + `catalog_cli_tools.rs`) :**
   - Ouvre ou cible l'URL dans le navigateur CEF intégré (`1920×1080`), localise l'élément ciblé (`--selector <css>` ou `--text <texte>`), mesure son `getBoundingClientRect()` dans le viewport exact, capture `<out.png>` et écrit `<out>.meta.json` (`url`, `capturedAt`, `label`, `viewport`, `targetRectPx: { x, y, w, h }`).
2. **`editing-studio motion fast-preview` (`src/editing_studio/fast_preview.rs` + CLI/RPC/SSOT) :**
   - Assemble rapidement une plage `[startSec, endSec]` (ex. `0–30 s`) d'une composition en MP4 H.264 + AAC via `ffmpeg.exe` embarqué (zéro flash `Chargement...`), calcule la **mesure audio réelle par bus** (`voiceover`, `effect`, `music`, `mix` en RMS / crête / LUFS estimé) et alerte si les SFX ou la voix sont sous-mixés ou écrêtés.
3. **Mise à jour Skill `visual_production_director.{md,json}` :**
   - Documente les 8 composants Motion Craft, les 20 logos SVG intégrés, `browser capture-target` + auto-lecture `.meta.json`, et le contrôle audio obligatoire via `editing-studio motion fast-preview`.
