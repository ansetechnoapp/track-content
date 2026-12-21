# FINAL-VERIFICATION-CHECKLIST — Passe Unique de Vérification Globale & Corrections Progressives (UNIQUEMENT APRÈS 100 % DU CODE `PERF-1A` → `PERF-4`)

**Condition bloquante absolue :** NE JAMAIS EXÉCUTER ce fichier tant que les 5 spécifications Code-Only (`LOT-PERF1A-SPEC.md`, `LOT-PERF1B-SPEC.md`, `LOT-PERF2-SPEC.md`, `LOT-PERF3-SPEC.md`, `LOT-PERF4-SPEC.md`) ne sont pas **toutes 100 % codées** sur disque.

---

## Protocole de Vérification & Corrections Progressives

Exécuter dans cet ordre exact. À chaque étape, relever **toutes** les erreurs d'un coup, les corriger proprement petit à petit sans contournement (`0 #[allow(dead_code)]`, `0` suppression de test de sécurité), puis relancer uniquement l'étape corrigée jusqu'au code retour `0` avant de passer à la suivante :

1. **Contrôle statique rapide (hygiène & suppressions) :**
   - Vérifier que les fichiers Voice Studio AV1/AV2 et `src/storage.rs` sont strictement intacts.
   - Vérifier que `pixi-studio.bundle.js`, `composition-renderer.js`, `renderer-runtime/`, `packaging/hyperframes-runtime/` et `HyperframesStudioWorkspace.svelte` n'existent plus.
   - Vérifier 0 `#[allow(dead_code)]` ajouté, 0 `std::process::Command::new` brut ajouté, 0 octet non-ASCII dans `packaging/*.ps1`.
2. **Frontend UI v2 (`pnpm check` + `pnpm build`) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → corriger jusqu'à **0 erreur** (0 warning dans tous les fichiers touchés).
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → confirmer **code 0** et chunk d'entrée **< 205 Ko** (cible `< 200 Ko`).
3. **Compilation & Clippy Workspace Rust (4 crates + `browser-runtime`) :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → corriger progressivement toutes les erreurs de compilation/imports/emprunts/lints jusqu'à **code 0 (0 warning)**.
   - `cargo clippy --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings` → corriger jusqu'à **code 0**.
4. **Tests unitaires & contractuels (Workspace + `browser-runtime`) :**
   - `cargo test --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml` → **0 failed** (`PROTOCOL_VERSION = 10`, `DiscardPage`, `DetachPage`).
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace` → corriger progressivement chaque échec jusqu'à **0 failed** (incluant `webview_memory_guard`, `tab_suspender`, `capability_lab` tech-watch, `proxies`, `native_motion_scene`, `parity_contract_tests`, `agent_registry`, `no_unprotected_commands`).
5. **Porte Qualité Unifiée (`Invoke-MaintenanceGate.ps1`) :**
   - Exécuter `packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0, WARN: 0`)**, `Rust > 200 KB: 0`, `UI v2 > 45 KB: 0`, `entry <= 205 KB`.
6. **Build final & Smoke Tests CLI hors-ligne :**
   - `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - `cargo build --release --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
   - Smoke tests CLI sur le binaire release :
     - `--compact browser cdp` (0 `hyperframes_studio`)
     - `--compact benchmark tech-watch list`
     - `--compact agent search "veille tech" --limit 5`
     - `--compact editing-studio media proxies status`
7. **Baseline Perf & Rapport Global de Clôture :**
   - Exécuter `packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2 -IncludeCliInspect`.
   - Rédiger `native/track-content-desktop/docs/core-architecture-evolution/CORE-ARCHITECTURE-FINAL-REPORT.md` (comparatif chiffré Avant/Après : RAM, processus CEF, temps de build/clippy, taille chunk d'entrée UI v2, tailles des 4 timelines, poids supprimé PixiJS + HyperFrames, résultats 6/6 Gate).
