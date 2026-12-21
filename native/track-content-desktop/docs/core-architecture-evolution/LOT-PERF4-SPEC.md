# LOT-PERF4-SPEC — Proxies Auto, Compositeur WebGL 2 1-Pass, Absorption Native HTML/GSAP & Suppression Définitive PixiJS / HyperFrames Runtime (100 % Code-Only)

**Plan parent :** `native/track-content-desktop/docs/core-architecture-evolution/MASTER-PLAN.md`  
**Ordre :** Lot 5 / 5 — **Dernier lot d'implémentation Code-Only**. Une fois ce lot entièrement écrit, passer à `FINAL-VERIFICATION-CHECKLIST.md`.

---

## 0. RÈGLE ABSOLUE : 100 % CODE-ONLY — ZÉRO COMMANDE LONGUE

- **INTERDICTION STRICTE** d'exécuter `cargo` (`check`, `clippy`, `test`, `build`, `run`), `pnpm` (`check`, `build`), `node --test`, `Capture-PerfBaseline.ps1` ou `Invoke-MaintenanceGate.ps1` pendant ce lot.
- Écris, modifie et supprime **100 % du code** demandé dans cette spécification (Rust, Svelte/TS, schémas JSON, scripts PowerShell ASCII pur, tests unitaires inclus), puis **arrête-toi immédiatement** avec uniquement la liste des fichiers touchés et leurs tailles en octets.
- **Aucune vérification ne sera lancée avant la fin complète de l'écriture de TOUS les lots (`PERF-1A` → `PERF-4`).** La passe globale de build / `clippy` / `pnpm` / tests et corrections progressives est regroupée exclusivement dans `FINAL-VERIFICATION-CHECKLIST.md`.

### Objectif d'architecture (Option A complète — Zéro PixiJS, Zéro HyperFrames externe)
1. **Proxies automatiques à l'import :** déclencher automatiquement `ProxyJobManager` (`src/editing_studio/proxies.rs`) en arrière-plan non bloquant dès l'import d'un rush vidéo lourd (> 8 Mo ou > 1080p) pour garantir un scrub instantané sans jamais altérer la qualité master à l'export MP4.
2. **Compositeur temps réel WebGL 2 1-pass unifié :** étendre `visualFxWebgl2.ts` en véritable compositeur GPU multi-calques (textures vidéo/proxies/images/SVG rasterisés, caméra 2.5D, lumières plateau, masques sujet, transitions et LUTs issus de `visual_fx_ir.rs`) afin d'éliminer la latence de seek et les décalages de l'empilement DOM dans `PreviewCanvasLayers.svelte`.
3. **Absorption native des 4 concepts clés d'HyperFrames :**
   - Type de clip natif **Scène Motion HTML/GSAP seekable** (`window.__tcSeek(timeSec)` compatible avec la grammaire `data-start` / `data-duration` + GSAP 3.14.2 déjà embarqué dans `resources/motion-runtimes/gsap-3.14.2/`).
   - **Audit DOM pré-rendu** natif (détection hors-écran, collisions de boîtes, contraste faible, zones mortes > 1 s sans mouvement) branché dans le vérificateur avant export.
   - **Rendu hybride natif (OSR interne + FFmpeg pur) :** `CanvasRenderer` (CEF OSR interne déjà présent) capture uniquement les blocs Motion/HTML/WebGL par hash de cache, puis **FFmpeg pur** assemble toute la timeline (B-roll, voix, musique -14 LUFS, blocs motion cachés) à vitesse native.
4. **Retrait définitif des 2 piles legacy :**
   - Suppression de PixiJS (`src/editing_studio/pixi-studio.bundle.js`, `src/editing_studio/composition-renderer.js`, `renderer-runtime/`).
   - Suppression du runtime externe Node/HyperFrames (`packaging/hyperframes-runtime/`).

### Fichiers protégés dans PERF-4
- `src/storage.rs`, `src/editing_studio/voice_studio/*`, `resources/ui-v2/src/components/studio/audio/*` (hors `AudioTimeline.svelte`), `scripts/bridge-watch.ps1`.
- Aucune nouvelle dépendance npm ou Cargo (GSAP 3.14.2 et Three.js 0.180.0 sont déjà dans `resources/motion-runtimes/`, WebGL 2 est natif WebView2).

---

## Étape 1 — Proxies FFmpeg Automatiques à l'Import (`src/editing_studio/proxies.rs` + points d'import)

1. Dans `src/editing_studio/proxies.rs` (ou `crates/tc-studio/src/editing_studio/proxies.rs` après PERF-2) :
   - Ajouter `pub fn enqueue_auto_proxy_if_heavy(&self, project_id: &str, composition_id: Option<&str>, asset_path: &Path, event_hub: Option<Arc<EventHub>>)` :
     - Vérifie rapidement les métadonnées fichier (`size > SMALL_PROXY_THRESHOLD_BYTES` = 8 Mo ou résolution > 1080p) sans bloquer le thread appelant.
     - Si lourd et proxy absent, démarre la génération FFmpeg 540p GOP court (`-g 15 -keyint_min 15 -bf 0 -preset ultrafast`) dans le pool arrière-plan existant de `ProxyJobManager` et pousse `studio.proxies.updated` dès que prêt.
     - Ne modifie **jamais** le fichier source original utilisé lors de l'export MP4 final.
2. Appeler `enqueue_auto_proxy_if_heavy` aux points d'import vidéo canoniques (`studio_assets.rs` / `media.rs` / `timeline_assets.rs`).
3. Activer par défaut l'utilisation des proxies prêts dans `studioProxies.svelte.ts` (`autoUseReadyProxies = true` avec toggle utilisateur conservé dans `InspectorProjectDetails.svelte`).
4. Ajouter 2 tests unitaires hors-ligne dans `proxies.rs` (`heavy_asset_detection_respects_threshold`, `proxy_never_mutates_source_master_path`).

---

## Étape 2 — Compositeur Temps Réel WebGL 2 1-Pass (`visualFxWebgl2.ts` + `PreviewCanvasLayers.svelte`)

1. Créer `resources/ui-v2/src/lib/studio/webgl2Compositor.ts` (< 18 Ko) s'appuyant sur les shaders `GLSL ES 3.00` de `visualFxWebgl2.ts` :
   - Gère un unique `<canvas>` WebGL 2 couvrant la scène de prévisualisation (`StudioPreviewStage`).
   - Upload efficace par frame (`texImage2D` / `texSubImage2D`) des calques actifs dans l'ordre Z : vidéos décodées (via proxies GOP court en mémoire, pool réutilisé de 3 `<video>` hors-DOM au lieu de recréer des nœuds DOM à chaque coupe), images, calques SVG/texte/vector-rig rasterisés sur `OffscreenCanvas` (mis en cache par clé de révision/hash).
   - Évalue en **1 seul passage GPU** : transformée affine 2D + parallaxe caméra 2.5D + delta Puppet (`motionStageHelpers.ts`) + masque sujet (`subject_mask`) + étalonnage/LUT/calque d'ajustement + transitions (`visual_fx_ir.v1`) + éclairage plateau (`stage_lights`).
   - Gère proprement `webglcontextlost` / `webglcontextrestored` avec repli automatique propre.
2. Mettre à jour `PreviewCanvasLayers.svelte` (< 12 Ko) :
   - Monter l'unique `<canvas>` WebGL 2 piloté par `webgl2Compositor.ts` pour le compositing visuel (conserver en DOM uniquement les overlays interactifs : poignées de transformation `PreviewTransformOverlay`, guides `PreviewGuidesOverlay`, édition texte inline et scènes HTML/GSAP interactives).

---

## Étape 3 — Absorption Native HTML/GSAP Seekable, Audit DOM Pré-Rendu & Rendu Hybride (OSR + FFmpeg)

1. **Contrat natif `NativeHtmlMotionScene` (`src/editing_studio/native_motion_scene.rs`, < 20 Ko) :**
   - Définit le contrat d'un bloc motion HTML/CSS/SVG + GSAP 3.14.2 / Three.js 0.180.0 (chargés 100 % hors-ligne depuis `resources/motion-runtimes/`).
   - Injecte le micro-harnais `resources/motion-runtimes/native-scene-bridge.js` (< 6 Ko) qui expose `window.__tcSeek(timeSec)` (pilote à la fois `window.__timelines`, GSAP `gsap.globalTimeline.pause(timeSec)` et les éléments `[data-start][data-duration]` — compatibilité directe avec la syntaxe HyperFrames pour les agents IA).
   - Fournit `audit_dom_snapshot_json(report: &Value) -> DomPreRenderAudit` qui valide avant encodage : **0 élément texte critique hors-écran**, **0 collision majeure entre boîtes texte**, **contraste suffisant**, **0 zone morte > 1,0 s sans changement de propriété/frame**.
   - Intègre la lecture directe des blocs HTML/GSAP dans la prévisualisation WebView2 (iframe sandboxée `srcdoc` pilotée en `postMessage({ type: 'tc:seek', timeSec })` synchrone avec `playheadUs`).
2. **Rendu Hybride Unifié (`src/editing_studio/composition_bake.rs` + `src/editing_studio/workspace/composition_render.rs`) :**
   - Remplacer les 2 moteurs concurrents (`PixiWebCodecs` et `Hyperframes`) par un unique moteur canonique **`NativeUnified`** (tout en gardant la désérialisation rétro-compatible serde des anciens projets `"pixi_webcodecs"` / `"hyperframes"` → mappés silencieusement vers `NativeUnified` afin de ne casser **aucune** composition SQLite existante).
   - Pipeline d'export hybride :
     1. **Blocs Motion / HTML-GSAP / WebGL FX complexes :** rendus frame-par-frame via le worker OSR interne (`CanvasRenderer` + `native-scene-bridge.js` + `webgl2Compositor` headless, mis en cache disque par SHA-256 du bloc).
     2. **Assemblage final complet :** **FFmpeg pur** assemble directement les rushs master (vidéo/images), les blocs motion cachés, la voix, la musique et les SFX normalisés `-14 LUFS` en MP4 H.264/AAC final.
   - Ajouter 4 tests unitaires hors-ligne dans `native_motion_scene.rs` : injection harnais hors-ligne, compatibilité désérialisation legacy `"pixi_webcodecs"`/`"hyperframes"`, détection de collision/hors-écran/zone morte dans `audit_dom_snapshot_json`, et déterminisme du hash de cache bloc.

---

## Étape 4 — Suppression Définitive de PixiJS Legacy & de `packaging/hyperframes-runtime/`

1. **Supprimer définitivement les artefacts legacy :**
   - `native/track-content-desktop/src/editing_studio/pixi-studio.bundle.js` (578 Ko)
   - `native/track-content-desktop/src/editing_studio/composition-renderer.js` (210 Ko)
   - `native/track-content-desktop/renderer-runtime/` (entier)
   - `native/track-content-desktop/packaging/hyperframes-runtime/` (entier)
2. **Mettre à jour tous les points de référence vérifiés :**
   - `src/editing_studio/composition_bake.rs` (lignes 201–202) : basculer vers le harnais natif `resources/motion-runtimes/native-scene-bridge.js` + module WebGL 2 natif.
   - Tests contractuels dans `src/editing_studio/composition.rs` (lignes 3395, 3972, 3993), `src/editing_studio/stage_puppet.rs` (ligne 347), `src/editing_studio/visual_fx_ir.rs` (ligne 791) et `tests/composition-renderer-text-spacing.test.mjs` : réorienter les assertions de parité vers le moteur unique (`webgl2Compositor.ts` / `native-scene-bridge.js`) pour prouver le vrai 100 % WYSIWYG.
   - `packaging/Build-DesktopPackage.ps1` (lignes 316, 454, 455) et `packaging/Prepare-DesktopRuntime.ps1` (lignes 172, 173, 184) : retirer la copie de `pixi-studio.bundle.js`, `composition-renderer.js` et le staging `hyperframes-runtime` (garder **0 octet non-ASCII** dans tous les `.ps1`).
   - UI v2 (`catalog.ts` `RENDER_ENGINE_LABELS`, `TextCreativeSystemSection.svelte`, `InspectorProjectDetails.svelte`, `MotionTemplatesView.svelte`) : afficher le moteur unique **`Moteur Natif Unifié (WebGL 2 + HTML/GSAP + FFmpeg)`**.
   - Mettre à jour `src/ui_bridge/parity_contract_tests.rs` et `src/agent_registry/` (`catalog_cli.rs` / `tests.rs`) pour refléter le moteur unifié sans aucun RPC non mappé.
