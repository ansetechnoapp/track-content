# FINAL-VERIFICATION-CHECKLIST — Passe Unique de Vérification Globale (Lots UX6-1 → UX6-4)

> **Prérequis absolu :** Les 4 lots (`LOT-UX6-1-SPEC.md`, `LOT-UX6-2-SPEC.md`, `LOT-UX6-3-SPEC.md`, `LOT-UX6-4-SPEC.md`) sont **100 % écrits** sur disque.
> **Note Windows :** Vérifier que `track-content-desktop.exe` est fermé avant la compilation finale pour éviter tout verrou de fichier sur l'exécutable.

---

## 1. Contrôle d'hygiène & Fichiers protégés (avant compilation)

1. Vérifier via `git diff --name-only` qu'**aucun des 7 périmètres protégés** n'a été touché :
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json`
   - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage/mod.rs`
   - `native/track-content-desktop/browser-runtime/**`
   - `scripts/bridge-watch.ps1`
2. Vérifier les garde-fous statiques :
   - **0** `#[allow(dead_code)]` ajouté, **0** `std::process::Command::new` brut ajouté.
   - **0** couleur hex (`#`) ou `rgba(` dans `timeline-canvas-profiles.css` et `navigator-workspace.css`.
   - **0** mojibake UTF-8 dans tous les fichiers touchés (`TextScriptTab.svelte`, `NavigatorRail.svelte`, etc.).
   - Tailles exactes vérifiées :
     - `StudioTimelineStrip.svelte` **< 24 576 o**
     - `AudioTimeline.svelte` **< 14 336 o**
     - `VisualsTimeline.svelte` **< 14 336 o**
     - `TextAudioTimeline.svelte` **< 12 288 o**
     - `TimelineTracksArea.svelte` **< 12 288 o**
     - 0 fichier UI v2 > **46 080 o** (45 Ko), 0 fichier Rust > **204 800 o** (200 Ko).

---

## 2. Diagnostic rapide & 1 seule boucle de corrections groupées

Exécuter séquentiellement :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests`

Si des erreurs TypeScript, Svelte ou Rust apparaissent : **corriger toutes les erreurs ensemble** avant de passer à l'étape 3.

---

## 3. Porte Qualité Complète (1 seule exécution, sans `-SkipTests`)

Exécuter :
```powershell
powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
```

Critères bloquants :
- **Overall Status : `PASS` (`FAIL: 0`, `WARN: 0`)** sur les 6 portes :
  1. Workspace Hygiene — PASS
  2. Modularity Budget — PASS (Rust > 200 Ko : 0 ; UI v2 > 45 Ko : 0)
  3. Cargo Check — PASS
  4. Cargo Clippy (`--workspace --bins --tests -- -D warnings`) — PASS (0 warning)
  5. Cargo Test (`--workspace --bins --tests`) — PASS (0 failed, incluant les nouveaux tests `browser_sessions::delete`, `passage_sync`, `parity_contract_tests`, `agent_full_coverage_contract`, `no_unprotected_commands`)
  6. UI v2 (`pnpm check` & `pnpm build`) — PASS (0 erreur svelte-check, chunk d'entrée < 205 Ko, `dist/index.html` reconstruit)

---

## 4. Build Binaire Final & Vérifications CLI Rapides

1. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
2. Vérifier en mode `--compact` que les smoke tests passent (code retour 0) :
   - `target/debug/track-content-desktop.exe --compact browser cdp`
   - `target/debug/track-content-desktop.exe --compact agent search "session" --limit 5`

---

## 5. Rapport Consolidé Obligatoire

Rédiger `native/track-content-desktop/docs/studio-polish-ux6/UX6-FINAL-REPORT.md` contenant :
- Tableau complet des fichiers créés/modifiés par lot (`UX6-1` à `UX6-4`) avec leurs tailles exactes en octets.
- Preuve d'intégrité des fichiers protégés (`git diff --name-only`).
- Résultats exacts des 6 portes de `Invoke-MaintenanceGate.ps1` (compteurs de tests, taille chunk d'entrée UI v2, 0 erreur / 0 warning).
- Liste des vérifications comportementales couvertes par tests unitaires (sessions CRUD, dérivation `effective_passages`, `studio.audio.peaks`, `studioSnapshot` dans `home.rs`, `AsyncView` cache synchrone).
