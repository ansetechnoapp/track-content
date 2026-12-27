# Rapport d’exécution — Réorganisation `backend/` & `frontend/` (Lots 0 à 5)

Date : 27 décembre 2026  
Branche : `reorg/backend-frontend` (issue de `main` à `e8b723de`)  
Référence d’audit : [REPO-REORG-LOCAL-OPINION.md](REPO-REORG-LOCAL-OPINION.md)  
Répartition : Lots 0 à 5, Maintenance Gate 6/6 et rebuild du bundle agent exécutés par Claude Code ; audit indépendant post-passe, correctif `Use-SourceDesktopShortcut.ps1`, vérifications finales (`scripts:doctor`, `typecheck`, `pnpm test`, CLI officielle, `project:registry-audit`) et ce rapport réalisés ensuite.

---

## 1. Résumé exécutif

La **Variante A (Lots 0 à 5)** est exécutée et validée. Le dépôt adopte désormais la séparation :

- `frontend/desktop-ui/` (ex `native/track-content-desktop/resources/ui-v2/`)
- `backend/desktop/` (ex `native/track-content-desktop/`, sans `ui-v2`)
- `backend/domain/` (modules actifs extraits de `app/domain/` et `app/lib/motion-export-canvas.ts`)
- `tools/` reste à la racine jusqu’au **Lot 6**.

L’application web est archivée derrière le tag Git `archive-web-app` et retirée de l’arbre courant. Le dossier `native/` et l’ancien `backend/desktop/resources/ui-v2/` n’existent plus. Aucune jonction Windows (`mklink`) n’a été créée et aucune base SQLite n’a été ouverte directement.

**Correctif apporté pendant l’audit final :** `backend/desktop/packaging/Use-SourceDesktopShortcut.ps1` refusait toute cible de raccourci pointant vers `target/agent-updates/<bundle>/track-content-desktop.exe` ou un ancien chemin `native/track-content-desktop/`. Sa liste d’autorisation a été élargie (fichier vérifié ASCII pur, 0 erreur de syntaxe PowerShell).

---

## 2. Tags et commits sur `reorg/backend-frontend`

### Tags Git

| Tag | Commit cible | Objet tag |
| :--- | :--- | :--- |
| `pre-reorg` | `f984ea6f` | `0b2fd453acef840aa5763b882447ebe885dd91f0` |
| `archive-web-app` | `6768a62c` | `ca6ca4a4c3e887e15ac2648d28b6569590989e2b` |

### Historique des commits (depuis `main` / `e8b723de`)

| Commit | Lot | Message |
| :--- | :--- | :--- |
| `f2a02991` | Audit | `docs(architecture): record the repository reorganisation audit` |
| `f984ea6f` | Lot 0 (`pre-reorg`) | `test(reorg): drop assertions on removed egui screens and declare tsx` |
| `0ef7b313` | Lot 1 | `chore(reorg): archive heavy folders outside git and tidy the root` |
| `d5057319` | Lot 2 | `refactor(registry): audit and sync project/ without the web D1 base` |
| `52d38ffb` | Lot 2 | `refactor(reorg): move the domain modules used by tools to backend/domain` |
| `d5c25fe7` | Lot 2 | `refactor(reorg): move demo media into the desktop resources` |
| `6768a62c` | Lot 2 (`archive-web-app`) | `test(reorg): point the tests at backend/domain and the desktop demos` |
| `93ccc6db` | Lot 2 | `chore: remove all deprecated and unused configuration and type definition files` |
| `4a83fe69` | Lot 2 | `chore(reorg): retire the web application` |
| `48e1b9b5` | Lot 3 | `chore(reorg): accept both the old and the new desktop layout` |
| `611356a6` | Lot 4a (`git mv` pur) | `refactor(reorg): move the desktop UI to frontend/desktop-ui` |
| `74e77788` | Lot 4b | `chore(reorg): point builds and docs at frontend/desktop-ui` |
| `132ec9d1` | Lot 4b | `docs(reorg): point the UI/UX skill at frontend/desktop-ui` |
| `272e9ece` | Lot 5a (`git mv` pur) | `refactor(reorg): move the desktop to backend/desktop` |
| `c5024f0b` | Lot 5b | `chore(reorg): point every active path at backend/desktop` |
| `4bc7e8ea` | Correctif annexe | `fix(flow_browser): protect every Google Flow address from extension restarts` |
| `be21ce75` | Clôture | `chore(reorg): fix shortcut guard and record execution report` |
| `06adc439` | Clôture | `fix(reorg): restore the previous lint scope and a dropped catalogue assertion` |

Les renommages purs (`611356a6`, `272e9ece`) sont bien séparés des commits de correction de chemins pour préserver le suivi d’historique Git.

---

## 3. Archive externe (hors Git)

Dossier : `C:\Users\kevin\Allproject\_archives\track_content_reorg_20261227\`

| Entrée | Type | Fichiers | Taille (Mo) |
| :--- | :--- | ---: | ---: |
| `analysis` | dossier | 54 | 157,30 |
| `assets` | dossier | 5 | 7,03 |
| `Ecran` | dossier | 2 | 88,48 |
| `generated_images` | dossier | 19 | 77,68 |
| `media` | dossier | 4 | 278,51 |
| `web` | dossier | 97 | 85,23 |
| `work` | dossier | 5 357 | 208,37 |
| `wrangler-state-backup` | dossier | 10 | 6,17 |
| `video.86605038.mp4` | fichier | 1 | 6,08 |
| **Total** | | **5 549** | **914,85** |

Les éléments protégés (`.local/dola-browser-profiles/`, `.tmp/cef/`, `models/`, `tools/whisper/`, `.venv-*`, `bridge-report.md`) ont été conservés.

---

## 4. Résultats exacts des vérifications

### 4.1 Maintenance Gate Desktop (6/6 — `PASS`)

Source : `backend/desktop/docs/maintenance-gate-report.md` (exécutée le `2026-12-27 18:50:05`, durée totale `1 615,1 s`, `8` jobs Cargo soit 100 % des cœurs logiques, `FAIL: 0`, `WARN: 0`).

| Gate | Statut | Durée | Résultat exact |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 4,1 s | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | 0,4 s | Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0 s | 0 compile errors (`--workspace --bins --tests`), proven by the clippy pass. |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | 379,9 s | 0 Clippy warnings/errors (`--workspace --bins --tests`). |
| 5. Cargo Test | **PASS** | 1 120,8 s | 2 655 passed, 0 failed, 5 ignored (`304/0/0`, `133/0/1`, `1 297/0/0`, `457/0/2`, `457/0/2`, `7/0/0`). |
| 6. UI v2 (`pnpm check` & `pnpm build`) | **PASS** | 109,7 s | 0 svelte-check errors ; `dist/` bâti (entry: 87,1 KB / limite 205 KB, largest: 180,9 KB, total: 2 864,4 KB, 134 assets). |

### 4.2 Vérifications Node, catalogue et structure (passe finale)

| Contrôle | Statut | Résultat exact |
| :--- | :--- | :--- |
| `pnpm run scripts:doctor` | **PASS** | `118` scripts agent, `5` raccourcis, `102` commandes pnpm ; liens, chemins, tailles et renvois de skills conformes. Relancé après `06adc439`. |
| `pnpm run desktop:e2e` (binaire de `c5024f0b`) | **PASS** au 2e passage | 1er passage : 37/38, échec de `e2e-hover-zero-rpc` (un appel `workspace.lease.list`). 2e passage : **38/38**. |
| `pnpm run lint` | **ÉCHEC** (54 erreurs) | Surtout des variables inutilisées et `no-undef` dans `tools/`. `git blame` : une seule des 56 erreurs mesurées tombait sur une ligne écrite pendant la réorganisation (corrigée dans `06adc439`). |
| `pnpm run typecheck` | **PASS** | `tsc --noEmit`, code de sortie `0`. |
| `pnpm test` (`TRACK_CONTENT_DESKTOP_DATA_DIR` isolé en temp) | **PASS** | `613` tests, `612` réussis, `0` échec, `0` annulé, `1` ignoré (`304,97 s`). |
| Présence de `native/` | **PASS** | `False` (aucun résidu). |
| Présence de `backend/desktop/resources/ui-v2/` | **PASS** | `False` (aucun piège silencieux d’ancien `dist/`). |
| Présence de `frontend/desktop-ui/dist/index.html` | **PASS** | `True` (`1 848` octets, `2026-12-27 18:50:03`). |
| Suivi Git de `backend/desktop/runtime/` | **PASS** | `0` fichier suivi, `0` fichier non-ignoré ; `git check-ignore` renvoie `backend/desktop/runtime`. |
| ASCII pur & syntaxe `Use-SourceDesktopShortcut.ps1` | **PASS** | `0` octet > 127, `0` erreur de parsing PowerShell, match `True` sur le raccourci actuel. |
| `pnpm run project:registry-audit` (lecture seule, sans D1) | **INFO** | 20 dossiers canoniques : `Index.md: 20`, `Desktop Dossiers: 20`, `SQLite Desktop: 20 (actifs 19, archivés 1)`, CapCut 15/37. Code de sortie `1` dû à un écart préexistant hors réorg (titre CapCut du projet `00000012` : `Experience-avec-une-bouteille-Mirinda-1792943835588-0dcd6629` vs `Expérience avec une bouteille Mirinda`). |

### 4.3 Configuration CI & règles actives

- `.github/workflows/ci.yml` : filtre `node` couvre `backend/**`, filtre `rust` couvre `backend/desktop/**` et `frontend/desktop-ui/**`.
- `backend/desktop/build.rs`, `backend/desktop/src/ui_bridge/mod.rs` et `frontend/desktop-ui/vite.config.ts` : pointent tous vers `frontend/desktop-ui` et `backend/desktop/resources/motion-runtimes`.
- `memory/index.md` : contient la table de correspondance « ancien chemin → nouveau chemin ».
- L’ancien chemin `native/track-content-desktop` reste cité, pour compatibilité ou contrôle, dans `tools/desktop-root.mjs`, `crates/tc-core/src/runtime_paths.rs`, `src/worker.rs` (donnée de test), `src/editing_studio/subject_mask.rs` et six scripts de `backend/desktop/packaging/`.

---

## 5. Bundle agent, raccourci menu Démarrer et CLI officielle

- **Raccourci :** `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Track Content Desktop.lnk`
- **Cible active :** `C:\Users\kevin\Allproject\track_content\backend\desktop\target\agent-updates\8f113624e37dcc4dcacd209c654e00c720ad6c0e8469ea4c921b39f0608f720b\track-content-desktop.exe` (`Exists: True`)
- **Manifeste (`latest.json` / `bundle.json`) :**
  - `bundle_id` : `8f113624e37dcc4dcacd209c654e00c720ad6c0e8469ea4c921b39f0608f720b`
  - `sha256` : `853cb956bb6e9b434e7fb53d1f8b77556bcf5ec99a42f945504810823a2afac9` (`91 654 144` octets)
  - `built_at` : `2026-12-27T18:06:00.268Z` (postérieur au build `frontend/desktop-ui/dist/index.html` de `17:50:03Z`)
  - `development_distribution_root` : `C:\Users\kevin\Allproject\track_content\`
- **Vérification CLI officielle (`--compact projects list`) :** `EXIT=0`, `STDERR_LEN=0`, `STDOUT_LEN=7328`, `total: 20`, `active: 19`, `archived: 1`, `verified: true`, `first_folder: 00000001`.
- **Correctif `Use-SourceDesktopShortcut.ps1` :** accepte désormais le binaire debug source, les anciens chemins `LOCALAPPDATA\Programs\Track Content Desktop\{backend\desktop,native\track-content-desktop}\track-content-desktop.exe`, ainsi que les bundles `target\agent-updates\<id>\track-content-desktop.exe` sous le dépôt.

**Activation :** le raccourci a été activé par `Build-AgentUpdate.mjs --activate` (session « Synchronisation des extensions Chromium », à votre demande), et non par `Use-SourceDesktopShortcut.ps1`. Le bundle `8f113624…` a été compilé sur `c5024f0b` avec la modification de `lifecycle.rs`, commitée ensuite en `4bc7e8ea`. Cette session a vérifié le démarrage et le chargement d’une page dans un bac à sable.

**Attention avec le script élargi :** s’il est lancé maintenant, il remplace le raccourci vers ce bundle par `target/debug/track-content-desktop.exe`. L’ancienne version refusait de le faire.

---

## 6. État du bridge Drive

- **Processus watcher :** `scripts/bridge-watch.ps1` actif (PID `58572`, démarré à 18:24:47). Revérifié à 19:21 : `heartbeatAt` à jour et `gitHead: "be21ce75"`. Les valeurs ci-dessous sont un relevé antérieur.
- **`04_reports/bridge-status.json` :** `state: "idle"`, `fastPathReady: true`, `gitHead: "4bc7e8ea"`, `activeScope: ["backend/desktop/src/workspace_hub/store.rs"]`, `heartbeatAt: "2026-12-27T19:11:41+01:00"`.
- **`05_context/repo-pulse.json` :** branche `reorg/backend-frontend`, `uiDistMtimeUtc: "2026-12-27T17:50:03Z"`, `debugExeKb: 89597.5`, `ephemeralCount: 1` (2 après dépôt de ce rapport, sous le plafond de 3).
- **`05_context/bridge-rules.md` :** mis à jour ; interdit explicitement de recréer, restaurer ou référencer `native/` et rejette tout bundle sous `native/`.

---

## 7. Points restants pour les Lots 6–7 et suite

1. **Fusion sur `main` :** `reorg/backend-frontend` n’est ni fusionnée ni poussée (`main` reste à `e8b723de`). La fusion attend votre décision.
2. **Lot 6 (facultatif) — `tools/` → `backend/tools/` :** toujours à la racine comme décidé. Touche les `include_str!` Rust, le registre agent, `package.json`, les tests, le packager, les skills et la variable Windows `WHISPER_CPP_BIN`.
3. **Lot 7 — Retrait de la compatibilité dual-path :** une fois le Lot 6 stabilisé (ou si le Lot 6 est reporté durablement), retirer les fallbacks `native/track-content-desktop` introduits au Lot 3 dans `tools/desktop-root.mjs`, `tc-core` et `backend/desktop/packaging/`.
4. **Écart préexistant hors réorg :** réconcilier le titre CapCut du projet `00000012` signalé par `pnpm run project:registry-audit`.
5. **Test instable `e2e-hover-zero-rpc` :** l’interface interroge `workspace.lease.list` toutes les 10 s ; cet appel peut tomber dans la fenêtre mesurée par le test. Le code de l’interface n’a changé que d’une chaîne depuis `pre-reorg`.

---

## 8. Ce qu’il faut savoir en plus

### Écarts au déroulement prévu
- **`93ccc6db` n’a pas été commité par Claude Code.** Il porte votre identité Git et contient exactement les 345 suppressions du site qui étaient indexées. Auteur de l’action non identifié ; rien n’est perdu et l’historique n’a pas été réécrit.
- **`be21ce75`** (ce rapport dans sa première version et la garde du raccourci) a été commité par une passe que la session d’exécution n’a pas identifiée.
- Une autre session a travaillé sur la même branche pendant la validation (`4bc7e8ea`, deux activations de bundle).
- **Extraction du domaine :** 50 fichiers de `app/domain/` (et non 49), plus `motion-export-canvas.ts`.
- **Tests :** depuis `main`, 44 fichiers supprimés dans `tests/` et 48 modifiés.
- **Processus arrêtés :** le watcher du bridge (PID 57484) dès le début, avant le Lot 5, et le HyperFrames `node.exe` (PID 31440).

### À connaître après la réorganisation
- **Média d’un brouillon CapCut :** le brouillon « old » référence `media/projet/1/Craftsman Goes All Out Building His Dream Country Cabin.mp4` (85 Mo), parti à l’archive au Lot 1. Le recopier au même endroit le rétablit. 25 autres références étaient déjà absentes, dont la narration du brouillon du projet `00000001`.
- **Voix en duo :** `tools/generate-voice-narration-duo.mjs` dépendait de la session web ; le propriétaire est désormais la constante `desktop-local`.
- **Outils liés au site, restés dans `tools/` et hors d’usage** (à traiter au Lot 6) : `verify-production.mjs`, `seed-streetball-prompts`, `channel-niche-manager.mjs sync-web`, `project-dossier-server.mjs`, `project-services.mjs`, `dev-local.mjs`, `dev-app.mjs`, `reset-local-db.mjs`, les anciens scripts de voix et `voice-review-client`.
- **Tests sensibles à la charge :** `agent-script-worker`, `native-script-bridge`, `resource-scheduler-inheritance`, `audacity-native-runner` et `capcut-frame-animation-append-integration` ont échoué pendant qu’une autre charge tournait, puis réussi relancés.
- Le verrou `cargo-target:native-track-content-desktop` garde son nom (ce n’est pas un chemin).
