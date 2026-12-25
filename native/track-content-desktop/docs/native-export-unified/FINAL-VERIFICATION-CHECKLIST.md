# FINAL-VERIFICATION-CHECKLIST — Passe Unique de Validation Globale (`NativeUnified` Lots EXP-1 → EXP-4)

> **RÈGLE ABSOLUE :** n'exécuter cette checklist qu'**UNE SEULE FOIS**, uniquement après que **100 % du code des Lots EXP-1, EXP-2, EXP-3 et EXP-4** + tous les tests sont entièrement écrits. Tout exécuter à **100 % des cœurs logiques** (zéro `--jobs 2`, zéro `-threads 1`).

---

## Séquence Unique de Validation Finale (Phase B — Ordre Strict)

**Prérequis :** fermer toute instance en cours de `track-content-desktop.exe` avant de démarrer les builds.

1. **Contrôle statique, modularité, ASCII & zéro legacy :**
   - Vérifier **0 fichier protégé** de `MASTER-PLAN.md §2.1` modifié.
   - Vérifier **0 `#[allow(dead_code)]`** ajouté et **0 `std::process::Command::new`** brut (`no_unprotected_commands` 100 % PASS).
   - Vérifier **0 octet non-ASCII** dans tous les scripts `packaging/*.ps1`.
   - Vérifier les plafonds exacts : **0 fichier Rust > 204 800 o**, **0 fichier UI v2 > 46 080 o**, `composition.rs < 155 000 o`, `PreviewCanvasLayers.svelte < 24 000 o`, `motionCraftLive.svelte.ts < 42 000 o`.
   - Vérifier l'absence définitive des 10 fichiers legacy supprimés (`pixi-studio.bundle.js`, `composition-renderer.js`, `tools/studio-composition-render*.mjs`, `tools/studio-hyperframes-*.mjs`, `creative-motion-renderer.js`, `composition-renderer-text-spacing.test.mjs`) et **0 test `include_str!(...).contains("WebGL2Compositor")`** restant.

2. **UI v2 (`pnpm` — génère aussi `tc-scene-engine.js`) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**.
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → `dist/index.html` et `resources/motion-runtimes/tc-scene-engine.js` générés.

3. **Rust Clippy, Tests & Porte de Maintenance 6/6 :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **0 warning**.
   - Suites Rust complètes (`tc-core`, `tc-studio`, `tc-agent-cli`, binaire — incluant `native_export`, `motion_craft`, `parity_contract_tests`, `schemas`, `agent_registry`, `no_unprotected_commands`).
   - **Une seule passe complète** de `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0, WARN: 0`)** (après toute correction éventuelle, pour garantir un rapport final frais).

4. **Builds binaires (`debug` + `release` débridé 100 % CPU) :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`.
   - Build `release` débridé (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_INCREMENTAL=1`) → `target/release/track-content-desktop.exe` à jour.

5. **Batterie Complète Navigateur, E2E UI v2 & Parité Export MP4 :**
   - `node native/track-content-desktop/tests/native-export-contracts.test.mjs` → **100 % PASS**.
   - `node native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` → **8/8 PASS** (noter le gain de vitesse apporté par `h264_qsv`).
   - `pnpm run desktop:e2e` → **37/37 PASS** (vérifier aussi 0 appel RPC/loadClip en boucle 60 Hz pendant la lecture sur `LiveScene`).
   - `node native/track-content-desktop/tests/native-export-parity-e2e.mjs` → **100 % PASS** (`ffprobe` OK, `ffmpeg -xerror` OK aux raccords `A → B → C → A`, sonie **`-14,0 ± 0,5 LUFS`**, **`SSIM >= 0.995`** sur les 10 frames clés, cache incrémental prouvé).
   - `node native/track-content-desktop/tests/canvas-osr-render-smoke.mjs` → **100 % PASS** (fenêtre minimisée + pixel vert `#00FF00`).

6. **Qualification Réelle sur Composition Pilote (copie jetable — ne jamais salir la vraie base) :**
   - Exporter en `NativeUnified` une chronologie réelle complète (ex. `a5d280a4` *EP01 BenchLab* ou `1d522a55` *EP01 ASML* sur copie temporaire), relever :
     - encodeur matériel effectivement retenu (`h264_qsv` / `h264_mf` / fallback) ;
     - temps d'export à froid + fps effectif + taille MP4 + résultat `ffprobe` & `ebur128` ;
     - temps de ré-export incrémental après modification d'un seul `TextClip` (objectif `< 35 s`).

7. **Rapport Final Consolidé & Commit Propre :**
   - Rédiger `native/track-content-desktop/docs/native-export-unified/ALL-LOTS-FINAL-REPORT.md` avec :
     - tableau des fichiers créés / modifiés / supprimés et tailles exactes en octets ;
     - preuve des 3 micro-correctifs `4639846c` ;
     - résultats exacts de toutes les portes (1 à 6), incluant `SSIM` min/moyen, `LUFS` mesuré, encodeur matériel utilisé, temps à froid vs incrémental ;
     - limites ou réserves éventuelles (transparence totale).
   - Inclure dans un commit propre (ou commits propres par lot) sur `main` les 3 notes d'architecture de `docs/architecture-review/` encore non suivies (`HUMAN-EDITING-AND-AGENT-NAV-CLOUD-BRIEF.md`, `HUMAN-EDITING-AND-AGENT-NAV-LOCAL-OPINION.md`, `EXPORT-ENGINE-LONG-TERM-LOCAL-OPINION.md`) ainsi que tout le programme `NativeUnified` (sans aucun fichier temporaire ni dump QA).
