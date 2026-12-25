# Plan Directeur — Moteur d'Export Vidéo Long Terme `NativeUnified` (Hybride par Spans + WYSIWYG WebView2/CEF OSR + QSV/FFmpeg) & Correctifs Post-Audit `4639846c`

- **Date :** 2026-12-24
- **Base dépôt vérifiée :** `main` @ `4639846c` (post Lots 0→3 Édition Humaine & Navigation Agent, E2E 37/37)
- **Référence d'arbitrage clôturée :** `docs/architecture-review/EXPORT-ENGINE-LONG-TERM-LOCAL-OPINION.md` (Option 2 retenue — **Zéro réintroduction de PixiJS**, **Zéro runtime HyperFrames externe**)
- **Protocole d'exécution imposé :** **PHASE A (100 % CODE-ONLY SUR TOUS LES LOTS `LOT-EXP-1` → `LOT-EXP-4` + TOUS LES TESTS)** suivie d'une **PHASE B (PASSE UNIQUE DE VALIDATION FINALE)**.

---

## 0. Règle Absolue d'Exécution (Code-Only First → Passe Unique)

1. **PHASE A — Écriture intégrale de tout le code (INTERDICTION ABSOLUE d'exécuter `pnpm`, `cargo`, `clippy`, `test`, `build`, `Invoke-MaintenanceGate.ps1`, `node` ou `desktop:e2e` entre les lots) :**
   - Implémenter séquentiellement dans cet ordre exact :
     1. **`LOT-EXP-1-SPEC.md`** : 3 micro-correctifs post-audit `4639846c` + bascule canonique `CompositionRenderEngine::NativeUnified` (alias serde rétrocompatibles `"pixi_webcodecs"` / `"hyperframes"`) + fix `runtime_paths.rs` + `src/editing_studio/native_export/` (`mod.rs`, `encoder_probe.rs` QSV 64×64, `span_compiler.rs` + LUT 3D `.cube` 33³ isomorphe au GLSL, `audio_master.rs` 2-passes linéaire `-14 LUFS`, `ffmpeg_assembler.rs` BT.709 uniforme) + `scene-engine/` pur TS + worker overlays RGBA dédupliqués RLE.
     2. **`LOT-EXP-2-SPEC.md`** : vrai `WebGL2Compositor` unifié (intégrant `VISUAL_FX_WEBGL2_FRAGMENT_SHADER`, 8 transitions dual-texture, 9 paramètres d'étalonnage, DoF gaussien, masques SDF, vrais `blendMode`) + montage réel de `<canvas bind:this={webglCanvasEl}>` dans `PreviewCanvasLayers.svelte` + passage en **coordonnées logiques natives `comp.width × comp.height`** (suppression des `* stageScale` enfants et de `renderCompositeFrameToPng`) + extraction `QuizClip` / `MOTION_PATTERNS` / `ImageSequencer` dans `scene-engine/` + rendu `Class C` CEF OSR (`osr_composite.rs` + `tc-osr-stage.html`).
     3. **`LOT-EXP-3-SPEC.md`** : transport binaire `OnPaint` BGRA sans PNG (`browser-runtime/` + `osr_pipe.rs` → `ffmpeg -f rawvideo -pix_fmt bgra`) + priorité `h264_qsv` / `-threads 0` dans `studio-motion-craft-render.mjs` & `fast_preview.rs` + cache disque de spans SHA-256 (`.cache/spans/<sha256>.mp4`) intégré à `code_artifacts_scanner.rs`.
     4. **`LOT-EXP-4-SPEC.md`** : suppression définitive des scripts legacy PixiJS & HyperFrames et des faux tests `include_str!`, retrait du sélecteur de moteur dans l'UI v2, mise à jour packaging `.ps1` (ASCII pur) & `memory/agents/08-remotion-hyperframes.md`, migration des tests (`native-export-contracts.test.mjs`, `canvas-osr-render-smoke.mjs`, nouveau Gate bloquant `tests/native-export-parity-e2e.mjs` `SSIM >= 0.995` + `-14 ± 0,5 LUFS`).
2. **PHASE B — Passe Unique de Validation & Corrections Progressives (`FINAL-VERIFICATION-CHECKLIST.md`) :**
   - **UNIQUEMENT** une fois 100 % du code des Lots 1 à 4 et des tests écrit, fermer toute instance de `track-content-desktop.exe`, dérouler `FINAL-VERIFICATION-CHECKLIST.md` à **100 % des cœurs logiques** (zéro `--jobs 2` ni `-threads 1`), corriger d'un bloc les éventuelles erreurs remontées, produire les binaires `debug` et `release` débridés, qualifier un vrai export MP4 sur la suite E2E SSIM/LUFS + les compositions pilotes, rédiger `docs/native-export-unified/ALL-LOTS-FINAL-REPORT.md` et commiter proprement sur `main` (en incluant les 3 rapports de `docs/architecture-review/`).

---

## 1. Vue d'Ensemble des 4 Lots

| Lot | Spécification | Objectif mesurable | Déblocage / Gain |
| :---: | :--- | :--- | :--- |
| **Lot EXP-1** | `LOT-EXP-1-SPEC.md` | Corriger les 3 défauts de `4639846c` + livrer le socle `NativeUnified` (`SpanCompiler`, `h264_qsv`, audio 2-passes `-14 LUFS`, overlays RGBA dédupliqués RLE, LUT `.cube` 33³). | **Débloque immédiatement l'export MP4 des 16 compositions locales** sans jamais réintroduire PixiJS. |
| **Lot EXP-2** | `LOT-EXP-2-SPEC.md` | Activer pour de vrai `WebGL2Compositor` dans `PreviewCanvasLayers.svelte` et en `Class C` CEF OSR, unifier l'aperçu en coordonnées logiques `comp.width × comp.height`, porter `QuizClip` / `MOTION_PATTERNS` / `ImageSequencer` dans `scene-engine/`. | **Élimine les 6 divergences WYSIWYG** aperçu ↔ export (parité `SSIM >= 0.995`). |
| **Lot EXP-3** | `LOT-EXP-3-SPEC.md` | Supprimer le goulot PNG base64 via un flux binaire `OnPaint` BGRA OSR → FFmpeg, activer `h264_qsv` sur `LiveScene` & `fast_preview`, livrer le cache disque SHA-256 par span. | **Export 20 min 1080p30 en ~4–5,5 min à froid, ré-export après retouche en ~15–35 s**, cuisson `LiveScene` ~3× plus rapide. |
| **Lot EXP-4** | `LOT-EXP-4-SPEC.md` | Purger définitivement les 8 runners legacy PixiJS/HyperFrames + 4 faux tests `include_str!`, retirer le sélecteur de moteur UI, livrer le Gate E2E `SSIM >= 0.995` + `-14 LUFS` et remettre à niveau `canvas-osr-render-smoke.mjs`. | Codebase propre, 0 moteur mort, parité pixel & sonie prouvées automatiquement. |

---

## 2. Fichiers Protégés, Invariants & Anti-Priorités

### 2.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`
- `native/track-content-desktop/src/storage/mod.rs`
- `native/track-content-desktop/src/editing_studio/timeline_edit.rs`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte`
- Données de production du pilote `project/00000020/**` et `medias/00000020/01_sources/**` (aucune écriture sur la vraie base SQLite durant les tests).

*(Note : `src/editing_studio/composition.rs` est autorisé uniquement pour la bascule `CompositionRenderEngine::NativeUnified` et la suppression des faux tests `include_str!`, en restant strictement `< 155 000` octets.)*

### 2.2 Invariants Techniques Bloquants (Tous Lots)
1. **Uniformité stricte aux raccords `concat -c:v copy` (`Class A / B / C`) :**
   - Chaque segment vidéo produit par `Class A`, `Class B` ou `Class C` **doit** partager exactement : la résolution paire `width × height`, la grille temporelle rationnelle `fps_num / fps_den` (CFR strict), le format `yuv420p`, les métadonnées colorimétriques `-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv`, un GOP fermé débutant sur IDR, et le même profil H.264 / extradata SPS/PPS issu de l'encodeur sélectionné par `encoder_probe.rs` (avec repli automatique propre `h264_qsv → h264_mf → libopenh264`).
2. **Modularité stricte :**
   - **0 fichier Rust > 200 Ko** (`204 800 o`).
   - **0 fichier UI v2 > 45 Ko** (`46 080 o`) : garder `PreviewCanvasLayers.svelte < 24 Ko`, `StudioPreviewStage.svelte < 42 Ko`, `webgl2Compositor.ts < 22 Ko`, `motionCraftLive.svelte.ts < 42 Ko`.
3. **Hygiène & Sécurité :**
   - **0 `#[allow(dead_code)]`** ajouté.
   - **0 `std::process::Command::new`** brut (`tests/no_unprotected_commands.rs` 100 % PASS ; toujours utiliser `crate::system_command::background_command`).
   - **0 octet non-ASCII** dans tous les scripts `.ps1` (`packaging/Prepare-DesktopRuntime.ps1`, `Build-DesktopPackage.ps1`, `Invoke-MaintenanceGate.ps1`).
   - **100 % variables CSS `tokens.css`** sur tout élément UI v2 (Sombre & Clair).
   - **100 % CPU / zéro bridage :** aucun `-threads 1`, `-threads 2`, `PRODUCER_MAX_WORKERS=1`, `OMP_NUM_THREADS=1` ni `--jobs 2` dans le code ou les validations.
   - **Parité SSOT & Schémas :** `parity_contract_tests` et `schemas` 100 % PASS, **0 exception ajoutée** à `ALLOWED_UNMAPPED_RPCS`.

### 2.3 Sept Anti-Priorités Absolues (NE PAS CODER)
1. **NE JAMAIS réintroduire PixiJS** (`pixi-studio.bundle.js`, `composition-renderer.js`).
2. **NE JAMAIS réintroduire `packaging/hyperframes-runtime/`** ni un 3e binaire Chromium externe.
3. **NE PAS écrire de moteur de layout CSS/SVG/texte custom en Rust pur** (`wgpu`/`tiny-skia`/`cosmic-text`).
4. **NE PAS décoder/seeker des rushs B-roll longs image par image dans Chromium** pour l'export final (réservé à FFmpeg en `Class A`/`Class B`).
5. **NE PAS utiliser `Page.captureScreenshot` PNG base64** dans la boucle vidéo long-format (uniquement le flux binaire BGRA `OnPaint` à partir du Lot 3).
6. **NE PAS conserver de sélecteur de moteur de rendu dans l'UI ou la CLI** (`NativeUnified` est unique et automatique).
7. **NE JAMAIS écrire de test de parité à base de `include_str!(...).contains(...)`** : uniquement des preuves comportementales, pixels décodés (`SSIM`), `ffprobe` et mesures `ebur128`.
