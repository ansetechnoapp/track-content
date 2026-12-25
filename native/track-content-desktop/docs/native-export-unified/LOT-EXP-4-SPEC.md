# LOT-EXP-4-SPEC — Purge Définitive Legacy (PixiJS / HyperFrames / Faux Tests), Nettoyage UI/Packaging & Gate E2E Bloquant `SSIM >= 0.995` + `-14 LUFS`

- **Plan parent :** `docs/native-export-unified/MASTER-PLAN.md`
- **Dépendance :** `LOT-EXP-1-SPEC.md`, `LOT-EXP-2-SPEC.md` et `LOT-EXP-3-SPEC.md` implémentés.
- **Mode d'exécution :** **100 % Code-Only** (terminer tous les fichiers de ce lot + les tests, puis passer directement à la Passe Unique `FINAL-VERIFICATION-CHECKLIST.md`).

---

## 1. Suppression Définitive du Code Mort Legacy & des Faux Tests `include_str!`

1. **Supprimer les 10 fichiers obsolètes devenus 100 % inutilisés :**
   - `tools/studio-composition-render.mjs`
   - `tools/studio-composition-render-browser.mjs`
   - `tools/studio-composition-render-client.js`
   - `tools/studio-composition-render-page.html`
   - `tools/studio-hyperframes-composition-render.mjs`
   - `tools/studio-hyperframes-scene.mjs`
   - `tools/studio-hyperframes-audio.mjs`
   - `tools/hyperframes-native-runner.mjs`
   - `native/track-content-desktop/src/editing_studio/creative-motion-renderer.js`
   - `native/track-content-desktop/tests/composition-renderer-text-spacing.test.mjs`
2. **Remplacer les 4 faux tests contractuels `include_str!(...).contains(...)` :**
   - Supprimer les tests textuels factices dans `src/editing_studio/composition.rs`, `src/editing_studio/visual_fx_ir.rs` et `src/editing_studio/stage_puppet.rs`, et les remplacer par de vrais tests unitaires vérifiant le comportement du `SpanCompiler`, de la LUT 3D `.cube` et des évaluations de `stage_puppet` / `visual_fx_ir`.
3. **Mettre à jour la gouvernance « Zéro Outil Isolé » (`src/agent_registry/tool_governance.rs` et tests associés) :**
   - Retirer les entrées des scripts `tools/` supprimés et enregistrer tout nouveau script/module `resources/motion-runtimes/tc-*.{js,mjs,html}` afin que `zero_isolated_tools_contract` et `parity_contract_tests` restent à 100 % PASS.

---

## 2. Retrait du Sélecteur de Moteur dans l'UI v2, Mise à Jour Packaging (ASCII Pur) & Documentation

1. **UI v2 (zéro charge mentale de choix de moteur) :**
   - Retirer tout sélecteur ou mention de choix entre `PixiJS / WebCodecs` et `HyperFrames` dans `resources/ui-v2/src/lib/catalog.ts`, `InspectorProjectDetails.svelte` et `TextCreativeSystemSection.svelte` (l'export est unique et transparent : **Exporter MP4**).
   - Nettoyer les chaînes obsolètes (`"PixiJS 8.19.0"`, `"unsupported_targets": ["HyperFrames engine"]`) dans `src/agent_cli/editing_studio/text_audio.rs`, `src/agent_cli/mod.rs` et `src/agent_registry/`.
2. **Packaging Desktop (`packaging/Prepare-DesktopRuntime.ps1`, `packaging/Build-DesktopPackage.ps1`, `packaging/Invoke-MaintenanceGate.ps1`) :**
   - **Règle absolue : 0 octet non-ASCII** dans tous les fichiers `.ps1`.
   - Retirer toute référence résiduelle à `tools/studio-composition-render*.mjs`, `tools/studio-hyperframes-*.mjs`, `creative-motion-renderer.js` et `runtime/hyperframes/`.
   - Embarquer les nouveaux assets `resources/motion-runtimes/tc-scene-engine.js`, `tc-osr-stage.html` et `tc-osr-overlay-worker.mjs` dans le staging Desktop.
3. **Documentation agent :**
   - Mettre à jour `memory/agents/08-remotion-hyperframes.md` pour acter officiellement le remplacement du duo historique `PixiJS 8 + HyperFrames CLI` par **`NativeUnified` (Chromium Stage partagé + WebGL 2 + FFmpeg/QSV)**, tout en préservant les conventions créatives HTML/GSAP `LiveScene`.

---

## 3. Remise à Niveau des Tests Existants & Nouveau Gate Bloquant WYSIWYG (`SSIM >= 0.995` + `-14 LUFS`)

1. **Migration de `tools/studio-composition-render.test.mjs` → `native/track-content-desktop/tests/native-export-contracts.test.mjs` :**
   - Conserver les tests purs toujours utiles (`render-dimensions.mjs`, découpage temporel, validation non-chevauchement, graphe audio/ducking/enveloppes, parsing `ebur128`, `ffprobe`) et supprimer l'ancien `tools/studio-composition-render.test.mjs` (qui mockait `window.PIXIStudio` et échouait sur `ENOENT`).
2. **Remise à niveau de `native/track-content-desktop/tests/canvas-osr-render-smoke.mjs` :**
   - Corriger l'écran initial attendu (le logiciel ouvre le Studio, plus « Accueil »).
   - Conserver intact `smokeGenericCanvasWebCodecs` (bail OSR, encodage fenêtre minimisée, retour au slot caché).
   - Mettre à jour le parcours `studio_osr` pour exécuter un vrai export **`NativeUnified`** vérifiant le pixel vert `#00FF00` à `t = 0 s` et `t = 1 s`, `ffprobe` et `ffmpeg -xerror`.
3. **Nouveau Gate E2E bloquant : `native/track-content-desktop/tests/native-export-parity-e2e.mjs` :**
   - Construit une composition synthétique de **12 secondes (1920×1080 @ 30 fps, 360 frames exactes)** sur profil/base isolés combinant les 3 classes de spans (`A → B → C → A`) :
     - B-roll vidéo vitesse `1.25x` (`Class A` / `Class B`),
     - `ImageSequencer`,
     - `LiveScene` avec `sceneOverrides` humains,
     - `TextClip` avec contour/ombre/cadre et animation mot-à-mot,
     - `GraphicClip` `VectorRig` trim-path + un `MOTION_PATTERN`,
     - `QuizClip` animé,
     - transitions `cross_dissolve` + `wipe_left` (`Class C`),
     - étalonnage LUT `teal_orange` + `AdjustmentLayerClip`,
     - caméra 2.5D + `StageLight`,
     - mix 3 bus : voix + musique duckée + SFX.
   - Exécute l'export MP4 final `NativeUnified`, puis asserte de façon bloquante :
     1. **`ffprobe` :** `h264`, `yuv420p`, `bt709`, `1920×1080`, **360 frames exactes**, `aac` 48 kHz stéréo ;
     2. **Continuité `concat -c:v copy` :** décodage intégral `ffmpeg -v error -xerror -i output.mp4 -f null -` à code retour `0` (0 erreur aux raccords `A → B → C → A`) ;
     3. **Sonie maître :** mesure `ebur128` confirmant **`-14,0 ± 0,5 LUFS`** et **`TP <= -1,0 dBTP`** ;
     4. **Parité WYSIWYG pixel :** comparaison par `ffmpeg -lavfi ssim` de **10 instants clés** entre l'aperçu WebView2/Chromium (`stageScale = 1.0`, `tc-scene-engine.js`) et les 10 frames décodées du MP4 final → **`SSIM >= 0.995`** sur chacune ;
     5. **Cache incrémental :** modification d'un seul `TextClip` puis 2e export → vérification que seuls les spans touchés sont recalculés et que le ré-export est nettement plus rapide que le 1er passage.
