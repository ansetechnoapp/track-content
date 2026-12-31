# Plan Directeur — Stabilisation Professionnelle Niveau Tier-1 (`STAB-1` → `STAB-4`)

- **Date de mise à jour :** 2026-12-30
- **Statut global :** **VALIDÉ (6/6 Gate PASS, `browser-runtime` Clippy PASS, Vitest 4/4, Biome 0 erreur, `--release` débridé PASS — 1 réserve suivie : `cliInspect` headless `2 722–5 088 ms` > cible `2 000 ms`)** — voir [STAB-1-TO-4-FINAL-REPORT.md](STAB-1-TO-4-FINAL-REPORT.md).
- **Base vérifiée :** `main` @ `814d9415` · 4 675 fichiers suivis (`1 592` `backend/desktop/`, `575` `frontend/desktop-ui/`)
- **Consensus Cloud + Agent Local :**
  - Brief Cloud : `docs/architecture-review/PRO-STABILIZATION-CLOUD-BRIEF.md`
  - Contre-analyse locale : `docs/architecture-review/PRO-STABILIZATION-LOCAL-OPINION.md`
  - Runbook local final : `docs/stabilization-pro/LOCAL-EXECUTION-RUNBOOK.md`
- **Score de départ retenu (consensus) :** **`66 / 100`** (barème Big Tech / NLE Pro)
- **Score cible fin `STAB-4` :** **`88 – 90+ / 100`**

---

## 1. Règle de Feature Freeze & Protocole d'Exécution

1. **Feature Freeze strict :** zéro nouvelle fonctionnalité métier tant que le cycle `STAB-1` → `STAB-4` n'est pas validé.
2. **Protocole Phase A → Phase B appliqué :**
   - **Phase A (Cloud Auto-Bridge, mode `code-only`, 0 build intermédiaire) :** 37 fichiers livrés atomiquement sur le dépôt local au statut `SUCCES`.
   - **Phase B (Agent Local, `LOCAL-EXECUTION-RUNBOOK.md`) :** application des ajustements sur fichiers protégés (`Cargo.toml`, `browser-runtime/Cargo.toml`, `frontend/desktop-ui/package.json`, `.github/workflows/ci.yml`, `rustfmt.toml`, câblage `chacha20poly1305` dans `b2_backup.rs`), puis **UNE SEULE passe complète de validation** à 100 % des cœurs logiques et rédaction de `STAB-1-TO-4-FINAL-REPORT.md`.
3. **Invariants absolus :**
   - Aucune régression sur les `134` schémas JSON v1 ni sur `tests/no_unprotected_commands.rs`.
   - Tous les scripts PowerShell (`.ps1`) strictement en **ASCII pur**.
   - Zéro secret/jeton dans les logs (`observability.rs` rédige automatiquement `token`/`secret`/`password`/`api_key`/`app_key`).
   - Zéro `#[allow(dead_code)]` ajouté ; `scripts/bridge-watch.ps1` intact.

---

## 2. État Consolidé des 4 Lots (`STAB-1` → `STAB-4`)

| Lot | Nom | Livrables appliqués & vérifiés | Validation locale (`STAB-1-TO-4-FINAL-REPORT.md`) | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **STAB-1** | **Fiabilité Runtime & Boucle Rapide** | • `tc_core::panic_hook` (`logs/panic.log`, rotation 512 KiB) câblé dans `desktop_main.rs` (+ déduplication CLI).<br>• Unification `busy_timeout = 10 s` sur les **12 / 12 stores SQLite** (`tc_core::sqlite_pragmas`).<br>• Élimination des panics production vérifiés (`studio_rhythm.rs`, `peak_profile.rs`, `editing_studio/store.rs`).<br>• Plafond atomique RAII **64 connexions TCP** + HTTP `503` JSON dans `ui_bridge/mod.rs` (fix `r#"..."#.as_bytes()`).<br>• Optimisation `inspect_headless.rs` (1 connexion `Database`) + fix `Capture-PerfBaseline.ps1` + `Invoke-MaintenanceGate.ps1` (`--workspace --tests` + split `pnpm check`/`build`). | • `ci.yml` passé à `--workspace --tests`.<br>• Gate **6/6 PASS** (5 suites, doublon `agent-update` éliminé) ; `Capture-PerfBaseline.ps1` exit `0`.<br>• *Réserve suivie :* `cliInspect` headless chaud `2 722–3 263 ms` (pic froid `5 088 ms`) > cible `2 000 ms`. | **VALIDÉ (réserve latence `cliInspect`)** |
| **STAB-2** | **Vérité Statique, Tests UI & Docs SSOT** | • `frontend/desktop-ui/vitest.config.ts` + `biome.json` (migré v2.6.12, diff-only, `noExplicitAny: "error"`).<br>• 4 suites Vitest (`stageEval`, `motionPatterns`, `imageSequencer`, `dragEntity`) + fix 4 erreurs `layerStyles.ts`.<br>• Exclusion des `50` fichiers de test purs dans Gate 2 (`Rust 100-200KB: 14`, `>200KB: 0`).<br>• Resynchronisation `docs/ARCHITECTURE.md` et `docs/INDEX.md`. | • 5 lints Clippy anti-bugs réactivés (`7` hits corrigés, `0` warning workspace).<br>• `browser-runtime/Cargo.toml` épinglé + `[lints.clippy]` (`0` warning).<br>• Vitest **4/4 (11/11 tests, `1.53s`)**, Biome **`0` erreur (`632ms`)**. | **VALIDÉ** |
| **STAB-3** | **Observabilité, Invariants NLE & Performance Tests** | • `tc_core::observability` (journal JSONL rotatif 2 Mio, `trace_id`, rédaction secrets, 0 dépendance externe) câblé dans `ui_bridge/handlers.rs` (`rpc.error` & `rpc.slow >= 250 ms`) et `dispatch_supervisor/supervisor.rs` (cycle de vie jobs). | • Clippy `0` warning et `2 344` tests verts (`0` échec, `3` ignorés). | **VALIDÉ** |
| **STAB-4** | **Sécurité B2, CI, Hygiène DOM & Release** | • Nettoyage listeners DOM (`codeMotionFrame.ts`, `dragEntity.ts`, `tooltip.ts`).<br>• Slot Keyring 256 bits `b2-backup-key:default` (`B2_BACKUP_ENCRYPTION_KEY`) + AEAD `chacha20poly1305` (`TCB2ENC1`, `OsRng`) câblé dans `b2_backup.rs` / `vault_backup_sqlite`.<br>• Seuil alerte douce RAM **2,0 Gio** dans `cef_idle_reaper.rs::snapshot_json`.<br>• `backend/desktop/rustfmt.toml` diff-only + job CI Linux `security-audit`. | • 2 tests AEAD B2 verts.<br>• Build `--release` débridé **PASS** (`70.00 MiB`, `1 149.8s`).<br>• `scripts/bridge-watch.ps1` intact, 0 `cargo fmt` global. | **VALIDÉ** |

---

## 3. Les 3 Anti-Priorités Définitivement Rejetées (Inchangées)

1. **NE PAS migrer `ui_bridge` vers `tokio`** (le garde atomique RAII 64 connexions sur `std::thread` résout la saturation).
2. **NE PAS déplacer physiquement `src/` vers `crates/tc-*`** (préserve `parity_contract_tests.rs`).
3. **NE PAS lancer de `cargo fmt` global** (préserve `git blame` ; `rustfmt.toml` reste strictement diff-only).
