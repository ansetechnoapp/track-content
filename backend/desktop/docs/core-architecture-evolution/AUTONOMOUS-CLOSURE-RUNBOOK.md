# AUTONOMOUS-CLOSURE-RUNBOOK — Exécution Autonome Complète & Contrat de Rapport Strict (Zéro Aller-Retour)

**Destinataire :** Agent local d'exécution.  
**Objectif unique :** Terminer **de bout en bout**, **au premier plan**, **sans t'arrêter à mi-chemin** et **sans laisser aucune tâche en arrière-plan**, la validation, les corrections éventuelles, la compilation finale, les smoke tests et le rapport de clôture du programme `core-architecture-evolution`.

---

## 0. Règles d'Autonomie Absolues (ZÉRO ALLER-RETOUR)

1. **Ne jamais t'arrêter après un correctif partiel ou sur une commande en arrière-plan :** chaque commande (`cargo`, `pwsh`, `pnpm`, smoke CLI) s'exécute **au premier plan** jusqu'à sa fin réelle.
2. **Boucle d'auto-correction obligatoire :** si `cargo clippy`, `cargo test` ou `Invoke-MaintenanceGate.ps1` retourne un code != 0 :
   - lis les erreurs réelles,
   - corrige-les proprement sur disque (sans ajouter `#[allow(dead_code)]`, sans ajouter `std::process::Command::new` brut, sans modifier `src/storage/mod.rs` ni les fichiers Voice Studio AV1/AV2, sans supprimer de test de sécurité),
   - relance la commande jusqu'au **code retour 0**.
3. **Déjà validés — NE PAS REFAIRE inutilement :**
   - `runtime/cef/154.0.34/runtime.json` est déjà publié à `protocol_version: 10` (`2026-12-20 06:48`) → **ne touche plus à `browser-runtime/`**.
   - `resources/ui-v2/dist/` est déjà compilé avec chunk d'entrée `78.08 kB` (`<= 205 KB`) → ne le reconstruis que lors de la Gate 6 de `Invoke-MaintenanceGate.ps1` (ou si tu modifies un fichier `.svelte`/`.ts`).
4. **Si et seulement si un blocage insurmontable survient après 3 tentatives de correction :**
   - Écris quand même `CORE-ARCHITECTURE-FINAL-REPORT.md` avec en ligne 1 **`VERDICT: BLOQUE_SUR_ERREUR`** et colle dans la section `## Blocages exacts (sortie brute)` la commande exacte, son code retour et les **40 dernières lignes brutes d'erreur** afin qu'une seule passe cloud suffise à le lever sans deviner.

---

## 1. Chaîne d'Exécution Exacte (Phase 1 — Clôture du Socle Vert `PERF-1A + 1B + 2 + 4`)

Exécute ces 6 étapes **dans l'ordre exact** jusqu'au code retour `0` sur chacune :

### Étape 1 — Vérifier `--workspace` dans `packaging/Invoke-MaintenanceGate.ps1`
- Vérifie que `$CargoTargets` dans `native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` inclut bien `"--workspace"` (ex. `@("--workspace", "--bins", "--tests")`) afin que les 4 crates (`tc-core`, `tc-studio`, `tc-agent-cli`, racine) soient toutes vérifiées par la porte qualité.
- Vérifie que `Invoke-MaintenanceGate.ps1` contient **0 octet non-ASCII** (aucun accent dans le `.ps1`).

### Étape 2 — Compilation & Clippy Workspace Rust (0 erreur, 0 warning)
```powershell
cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings
```
- **Boucle d'auto-correction :** corrige toutes les erreurs d'imports, chemins, visibilités ou lints sur les 4 crates jusqu'au **code retour 0**.
- Rappel : `0` `#[allow(dead_code)]`, `0` `std::process::Command::new` brut.

### Étape 3 — Tests Workspace Rust complets (0 failed)
```powershell
cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace -- --test-threads=1
```
- **Boucle d'auto-correction :** si un test échoue (notamment `parity_contract_tests`, `agent_registry`, `capability_lab`, `webview_memory_guard`, `tab_suspender`, `proxies`, `native_motion_scene`, `no_unprotected_commands`), corrige la cause réelle (jamais en supprimant ou désactivant un test de sécurité) et relance jusqu'à **0 failed**.

### Étape 4 — Porte Qualité Unifiée 6/6 Complète (SANS `-SkipTests`)
Ferme d'abord toute instance éventuelle de `track-content-desktop.exe`, puis lance :
```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
```
*(Utilise `powershell` si `pwsh` n'est pas installé.)*
- **Critère bloquant :** `native/track-content-desktop/docs/maintenance-gate-report.md` (et son miroir Drive `04_reports/maintenance-gate-report.md`) doit être horodaté du **jour** avec :
  - **`Overall Status : PASS (FAIL: 0, WARN: 0)`**
  - **6/6 PASS** (dont Gate 5 `Cargo Test` = `PASS`, jamais `SKIP`, et Gate 6 `UI v2` = `PASS` avec `entry <= 205 KB`).

### Étape 5 — Binaires Debug & Release + 4 Smoke Tests CLI + Perf Baseline
```powershell
cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
cargo build --release --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
native/track-content-desktop/target/release/track-content-desktop.exe --compact browser cdp
native/track-content-desktop/target/release/track-content-desktop.exe --compact benchmark tech-watch list
native/track-content-desktop/target/release/track-content-desktop.exe --compact agent search "veille tech" --limit 5
native/track-content-desktop/target/release/track-content-desktop.exe --compact editing-studio media proxies status
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2 -IncludeCliInspect
```
- Si `Capture-PerfBaseline.ps1` ne copie pas automatiquement `perf-baseline.json` dans le dossier Drive `04_reports/`, vérifie le chemin de sortie écrit par le script et copie-le dans `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json` (ou `G:\Mon Drive\...`) si ce dossier existe.

### Étape 6 — Écriture du Rapport Final Verrouillé (`CORE-ARCHITECTURE-FINAL-REPORT.md`)
Réécris **intégralement** `native/track-content-desktop/docs/core-architecture-evolution/CORE-ARCHITECTURE-FINAL-REPORT.md` en respectant **strictement** le gabarit de la Section 3 ci-dessous.

---

## 2. Phase 2 — Vague Dédiée PERF-3 + Délestage `videoReviewStore` (Uniquement APRÈS Phase 1 = `CLOS_VERTE`)

Une fois la Phase 1 entièrement verte et consignée, tu peux soit :
- **l'enchaîner directement** si tu as assez de budget de contexte (en terminant par 1 nouvelle passe `Invoke-MaintenanceGate.ps1` + mise à jour du rapport),
- **soit t'arrêter proprement juste après la Phase 1** en notant `PHASE_2_PERF3: EN_ATTENTE` dans le rapport (l'utilisateur n'aura alors qu'un seul prompt dédié à PERF-3 sur une base déjà 100 % verte).

Périmètre exact de Phase 2 (si exécutée) :
1. Délestage `resources/ui-v2/src/lib/videoReviewStore.svelte.ts` (`40 674 o` → `< 28 000 o`) vers `videoReviewRpc.ts` et `videoReviewAnnotations.ts` (API publique inchangée).
2. Migration réelle des 4 timelines sur `<TimelineCanvasSurface ... />` (0 boucle DOM `{#each clips}` pour les clips) : `TimelineTracksArea.svelte` (< 12 Ko) + `StudioTimelineStrip.svelte` (< 24 Ko), `AudioTimeline.svelte` (< 14 Ko, `audioWaveformFast.ts` 320 bins + `V1 · Frames` préservés), `VisualsTimeline.svelte` (< 14 Ko) et `TextAudioTimeline.svelte` (< 12 Ko).
3. Passe finale `Invoke-MaintenanceGate.ps1` **6/6 PASS** + mise à jour de `CORE-ARCHITECTURE-FINAL-REPORT.md`.

---

## 3. Contrat de Rapport Obligatoire (`CORE-ARCHITECTURE-FINAL-REPORT.md`)

Le fichier `native/track-content-desktop/docs/core-architecture-evolution/CORE-ARCHITECTURE-FINAL-REPORT.md` DOIT contenir exactement ces 7 blocs (aucun bloc omis, aucun « lancé en arrière-plan ») :

```markdown
VERDICT: CLOS_VERTE | BLOQUE_SUR_ERREUR
PHASE_1_SOCLE: PASS | FAIL
PHASE_2_PERF3: PASS | EN_ATTENTE
HORODATAGE: YYYY-MM-DD HH:MM:SS

## 1. Porte Qualité Unifiée (Invoke-MaintenanceGate.ps1)
- Date du rapport : <date exacte lue dans docs/maintenance-gate-report.md>
- Statut global : PASS (FAIL: 0, WARN: 0)
- Durée totale : <X> s
- Tableau exact des 6 portes (Hygiene, Modularity, Cargo Check, Cargo Clippy, Cargo Test, UI v2).

## 2. Compteurs de Tests & Builds
- `browser-runtime` (`protocol_version: 10`) : <passed>/<failed>, `runtime.json` horodaté `<completedAt>`.
- `cargo clippy --workspace --bins --tests -- -D warnings` : code `0` (durée `<X>` s).
- `cargo test --workspace` : total `<N>` passed, `0` failed, `<M>` ignored (détail par crate/binaire).
- `pnpm check` : `0` erreur ; `pnpm build` : chunk d'entrée `<X>` KB (limite 205 KB), `<N>` assets.
- Binaires : `target/debug/track-content-desktop.exe` (`<X>` KB, `<mtime>`) ; `target/release/track-content-desktop.exe` (`<X>` KB, `<mtime>`).

## 3. Sorties Exactes des 4 Smoke Tests CLI (release, hors-ligne)
1. `--compact browser cdp` : `<sortie résumée + confirmation 0 hyperframes_studio>`
2. `--compact benchmark tech-watch list` : `<sortie JSON>`
3. `--compact agent search "veille tech" --limit 5` : `<sortie résumée + count>`
4. `--compact editing-studio media proxies status` : `<sortie résumée>`

## 4. Comparatif Perf Baseline (Avant vs Après)
- `perf-baseline.json` horodaté : `<capturedAt>`
- Chunk d'entrée UI v2 : `334.6 KB` -> `<X> KB`
- Runtime CEF : `protocol_version 9` -> `10` (+ `0` surface `hyperframes_studio`)
- Legacy supprimé : `-790 KB` PixiJS (`pixi-studio.bundle.js` + `composition-renderer.js` + `renderer-runtime/`) + `packaging/hyperframes-runtime/` supprimé.

## 5. Correctifs Appliqués Pendant la Clôture
- Liste factuelle des fichiers modifiés pendant la boucle d'auto-correction (avec taille en octets).

## 6. Contrôle Garde-fous
- `src/storage/mod.rs` : `146 818` o (contenu 100 % inchangé)
- Voice Studio AV1/AV2 : intact
- `#[allow(dead_code)]` ajoutés : `0`
- `std::process::Command::new` bruts ajoutés : `0`
- Fichiers Rust > 200 KB : `0` ; Fichiers UI v2 > 45 KB : `0`

## 7. Blocages Exacts (uniquement si VERDICT = BLOQUE_SUR_ERREUR)
- Commande exacte, code retour et 40 dernières lignes brutes stderr.
```
