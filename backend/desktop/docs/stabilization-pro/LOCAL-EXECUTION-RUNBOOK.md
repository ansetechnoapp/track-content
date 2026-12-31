# LOCAL-EXECUTION-RUNBOOK — Finalisation Locale `STAB-1` → `STAB-4` (Phase A Résiduelle + Passe Unique Phase B)

- **Date :** 2026-12-30
- **Prérequis vérifié :** Tous les fichiers non protégés de `STAB-1` → `STAB-4` (38 fichiers) ont déjà été déposés sur le dépôt local via Auto-Bridge v3 en mode `code-only`.
- **Rôle de ce runbook :**
  1. Appliquer uniquement les **6 modifications locales hors périmètre Auto-Bridge** (`Cargo.toml`, `browser-runtime/Cargo.toml`, `frontend/desktop-ui/package.json`, `.github/workflows/ci.yml`, `backend/desktop/rustfmt.toml`, et chiffrement AEAD `chacha20poly1305` dans `b2_backup.rs`).
  2. Exécuter **UNE SEULE passe complète de validation** à 100 % CPU (zéro `--jobs 2`) et corriger tout avertissement/erreur remonté d'un bloc.
  3. Rédiger `backend/desktop/docs/stabilization-pro/STAB-1-TO-4-FINAL-REPORT.md`.

---

## 1. Phase A Résiduelle (Modifications Protégées — Code-Only avant tout build)

### 1.1 `backend/desktop/Cargo.toml` (`STAB-2` + `STAB-4`)
1. Dans `[workspace.lints.clippy]`, **retirer les 5 `= "allow"` anti-bugs** (ou passer à `"warn"` / supprimer les lignes pour réactiver la détection sous `-D warnings`) :
   - `if_same_then_else`
   - `drop_non_drop`
   - `neg_cmp_op_on_partial_ord`
   - `assertions_on_constants`
   - `unnecessary_unwrap`
   *(Conserver tous les autres `allow` existants comme `too_many_arguments`, `type_complexity`, etc.)*
2. Dans `[workspace.dependencies]`, ajouter la crate RustCrypto épinglée pour `STAB-4` :
   - `chacha20poly1305 = "=0.10.1"` (et l'ajouter dans `crates/tc-studio/Cargo.toml` sous `[dependencies]`).

### 1.2 `backend/desktop/src/editing_studio/asset_vault/b2_backup.rs` (`STAB-4` — Chiffrement AEAD client)
- Le slot Keyring 256 bits est déjà prêt dans `asset_vault/keyring.rs` (`resolve_b2_backup_key()`, `decode_b2_backup_key(...)`).
- Ajouter un format d'enveloppe authentifiée simple et autonome dans `b2_backup.rs` :
  - Magic `b"TCB2ENC1"` (8 octets) + nonce aléatoire 12 octets (généré via `Uuid::new_v4()` ou `OsRng`) + ciphertext `ChaCha20Poly1305` avec tag Poly1305 16 octets.
  - Exposer `pub fn encrypt_backup_bytes(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String>` et `pub fn decrypt_backup_bytes(key: &[u8; 32], envelope: &[u8]) -> Result<Vec<u8>, String>`.
  - Dans `backup_sqlite_from_conn` (ou une fonction appelée par `vault_backup_sqlite`), si `keyring::resolve_b2_backup_key()` retourne une clé valide, chiffrer la copie avant de calculer `sha256` / `sha1` et nommer le fichier `.sqlite.tcenc` (et `application/octet-stream` à l'upload). Sans clé configurée, le comportement existant reste 100 % rétrocompatible.
  - Ajouter 2 tests unitaires dans `b2_backup.rs` : roundtrip chiffrement/déchiffrement + rejet sur octet corrompu ou mauvaise clé.

### 1.3 `backend/desktop/browser-runtime/Cargo.toml` (`STAB-2`)
- Épingler les 3 dépendances non verrouillées à leur version exacte résolue dans `browser-runtime/Cargo.lock` (`serde = "=..."`, `serde_json = "=..."`, `uuid = { version = "=...", features = ["v4"] }`).
- Ajouter une section `[lints.clippy]` cohérente avec le workspace principal.

### 1.4 `backend/desktop/rustfmt.toml` (`STAB-4` — Diff-only)
Créer `backend/desktop/rustfmt.toml` :
```toml
# Minimal rustfmt configuration (STAB-4 — diff-only policy).
# Do NOT run global `cargo fmt` across the repository (preserves git blame).
edition = "2024"
max_width = 100
newline_style = "Unix"
```

### 1.5 `frontend/desktop-ui/package.json` (`STAB-2` — Vitest + Biome)
- Installer en `devDependencies` (via `pnpm --dir frontend/desktop-ui add -D --ignore-workspace vitest @biomejs/biome`, afin de mettre à jour `frontend/desktop-ui/pnpm-lock.yaml` proprement) et ajouter dans `"scripts"` :
  - `"test": "vitest run"`
  - `"lint:ts": "biome check"`
- Les fichiers `frontend/desktop-ui/vitest.config.ts`, `frontend/desktop-ui/biome.json` et les 4 suites sous `frontend/desktop-ui/tests/` (`stageEval.test.ts`, `motionPatterns.test.ts`, `imageSequencer.test.ts`, `dragEntity.test.ts`) sont déjà en place sur disque.

### 1.6 `.github/workflows/ci.yml` (`STAB-1` + `STAB-2` + `STAB-4`)
1. Dans `rust-checks`, passer `cargo test` de `--workspace --bins --tests` à `--workspace --tests` (supprime le doublon des 469 tests de `track-content-desktop-agent-update`).
2. Dans `rust-checks`, ajouter `pnpm test` et `pnpm run lint:ts` sous `working-directory: frontend/desktop-ui` (après `pnpm check`).
3. Ajouter un job Linux léger `security-audit` (`runs-on: ubuntu-latest`, coeff. `1x`, `continue-on-error: false` ou warning contrôlé sur advisories non-critiques) exécutant `pnpm audit --audit-level=high` (root + `frontend/desktop-ui`) et `cargo audit` (via `rustsec/audit-check@v2` ou `taiki-e/install-action@cargo-audit`).

---

## 2. Phase B — Passe Unique de Validation (100 % CPU, Premier Plan)

**Prérequis :** aucune instance de `track-content-desktop.exe` ouverte.

1. **Tests & lint frontend (`frontend/desktop-ui`) :**
   - `pnpm --dir frontend/desktop-ui check` (0 erreur)
   - `pnpm --dir frontend/desktop-ui test` (4/4 suites Vitest PASS)
   - `pnpm --dir frontend/desktop-ui run lint:ts` (corriger uniquement les erreurs Biome bloquantes dans les fichiers `.ts`/`.css`/`.json` ciblés si nécessaire, sans reformater en masse le dépôt)
   - `pnpm --dir frontend/desktop-ui build` (0 erreur, entrée `<= 205 KB`)
2. **Clippy workspace avec les 5 lints anti-bugs réactivés :**
   - `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings`
   - Corriger en un seul lot toute occurrence détectée par les 5 lints anti-bugs nouvellement activés (ou toute erreur liée aux fichiers Cloud `STAB-1`–`STAB-4`).
3. **Porte de Maintenance Unifiée (6/6 PASS obligatoire, 100 % CPU) :**
   - `powershell -NoProfile -ExecutionPolicy Bypass -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1`
   - Vérifier **`Overall Status: PASS (FAIL: 0, WARN: 0)`** (`Rust >200KB: 0`, `UI v2 >45KB: 0`, `Clippy 0 warning`, `Cargo Test 0 failed`, `UI v2 dist built`).
4. **Baseline Performance (`Capture-PerfBaseline.ps1`) :**
   - `powershell -NoProfile -ExecutionPolicy Bypass -File backend/desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -Inspect`
   - Vérifier que `cliInspect` passe `< 2 000 ms` (plus de timeout `> 5 000 ms`) et que `rustFilesOver200Kb` est calculé sans erreur `-Extension`.
5. **Build `--release` débridé (vérification `STAB-4`) :**
   - Vérifier la compilation `cargo build --manifest-path backend/desktop/Cargo.toml --release --bin track-content-desktop` (profil débridé `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_INCREMENTAL=1`).
6. **Rapport final :**
   - Rédiger `backend/desktop/docs/stabilization-pro/STAB-1-TO-4-FINAL-REPORT.md` contenant :
     - Tableau des résultats `Invoke-MaintenanceGate.ps1` (6/6 + durées exactes, dont gain `cargo test`).
     - Résultats `pnpm test` (Vitest) et `biome check`.
     - Mesure `Capture-PerfBaseline.ps1` (`cliInspect`, tailles binaires, compteurs modularité).
     - Liste exacte des occurrences corrigées par les 5 lints anti-bugs.
     - Confirmation du chiffrement B2 AEAD (`encrypt`/`decrypt` tests verts), du build `--release` et du statut `git status`.
   - Mettre à jour `backend/desktop/docs/stabilization-pro/MASTER-PLAN.md` avec le statut **VALIDÉ**.
