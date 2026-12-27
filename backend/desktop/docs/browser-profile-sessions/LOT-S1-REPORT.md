# LOT-S1-REPORT — Correctif Chrome Web Store, Extensions Partagées du Profil & Protocole CEF v13

- **Date :** 2026-12-27
- **Plan parent :** `native/track-content-desktop/docs/browser-profile-sessions/MASTER-PLAN.md`
- **Spécification :** `native/track-content-desktop/docs/browser-profile-sessions/LOT-S1-SPEC.md`
- **Légende de preuve :** **[observé]** = sortie réelle d’exécution ou mesure disque ; **[lu]** = inspection directe du code source.

---

## 1. Résumé exécutif

Toutes les livrables techniques du Lot S1 ont été implémentés, recompilés et vérifiés sans toucher à aucun fichier protégé :

1. **Correctif Chrome Web Store (`browser-runtime/src/host.rs`)** : délégation native (`return 0` dans `on_before_download`, `return 1` dans `can_download`) des paquets `.crx` / `application/x-chrome-extension` / origines CWS sur la surface Navigateur non restreinte (`navigation_origins: None`), et suivi strict des téléchargements gérés (`managed_downloads: HashSet<u32>` dans `State`) pour éliminer définitivement les faux `Event::DownloadCompleted` vides.
2. **Protocole CEF `12 → 13` unique** :
   - `Config.shared_extension_dirs: Vec<PathBuf>` dans `browser-runtime/src/protocol.rs` et passage `--load-extension=...` dans `BrowserApp::on_before_command_line_processing` (avec déduplication, suppression du préfixe Windows verbatim `\\?\`, rejet des chemins contenant `,`, plafond 32 extensions).
   - `ShellShortcut::ToggleSessions` (`Ctrl+Maj+S`, `VK_S = 0x53` → `"toggle_sessions"`) dans `browser-runtime/src/keyboard_relay.rs` (préservation AZERTY/AltGr intacte) et relais scopé à l’écran `browser` dans `shell_link.rs`, `shellShortcuts.ts` et `App.svelte` (aucun conflit avec `Ctrl+Shift+S` de `montage_timeline`).
   - Gardes protocole mis à jour (`12 → 13`) dans `Build-DesktopPackage.ps1`, `src/editing_studio/native_export/engine_tests.rs`, `src/sites/flow_browser/embed.rs` et `browser-runtime/src/protocol.rs`.
   - Runtime CEF `154.0.34` reconstruit et installé via `node native/track-content-desktop/browser-runtime/build.mjs --incremental`.
3. **Catalogue d’extensions partagées du profil (`src/sites/browser_extensions.rs`)** : miroir auto `store/` depuis `Default/Extensions/` et `<uuid>/Extensions/`, import local dossier décompressé + `.crx` CRX2/CRX3 pur Rust (`zip 9.0.0`, anti Zip-Slip, rejet symlinks, plafonds `64 MiB` CRX / `256 MiB` décompressés / `4 096` entrées), `tombstones` bornés (`256`), exclusion stricte des fichiers privés (`Cookies`, `Network`, `Local Storage`, `IndexedDB`, `Local Extension Settings`, `Sync Extension Settings`, `Secure Preferences`).
4. **RPCs, redémarrage propre & tiroir UI v2** : bloc `extensions` dans `initial_snapshot()` et `browser_snapshot()`, 6 RPCs `browser.extensions.{sync,pick_local,install_local,set_enabled,remove,apply_restart}`, redémarrage CEF isolé préservant les onglets (`apply_extensions_restart`), et tiroir inline `NavigatorExtensionsDrawer.svelte` (`6 412` octets, 100 % `tokens.css`, strictement dans les `224 px` du rail).

---

## 2. Fichiers créés, modifiés et vérification des fichiers protégés

### Fichiers protégés — vérifiés intacts **[observé]**
Sortie `git diff --name-only` vide sur l’ensemble des 6 fichiers protégés :
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/browser-runtime/Cargo.toml`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`

### Tailles mesurées **[observé]**

| Fichier | Taille (octets) | Seuil / note |
| :--- | ---: | :--- |
| `src/sites/browser_extensions.rs` | `37 605` | Porte Rust `< 204 800` PASS *(au-dessus de l’estimation indicative `< 28 Ko` de la spec : parseur protobuf CRX3 pur Rust, résolution `_locales`, garde-fous privés/Zip-Slip ; tests extraits dans `browser_extensions_tests.rs`)* |
| `src/sites/browser_extensions_tests.rs` | `10 601` | 8 tests unitaires hors-ligne |
| `src/sites/flow_browser.rs` | `153 765` | `< 204 800` PASS |
| `src/sites/flow_browser/embed.rs` | `76 843` | `< 204 800` PASS |
| `src/sites/flow_browser/session_worker.rs` | `21 639` | `< 204 800` PASS |
| `browser-runtime/src/host.rs` | `170 411` | `< 204 800` PASS |
| `browser-runtime/src/protocol.rs` | `23 684` | `< 204 800` PASS |
| `browser-runtime/src/keyboard_relay.rs` | `10 459` | `< 204 800` PASS |
| `resources/ui-v2/src/components/browser/NavigatorExtensionsDrawer.svelte` | `6 412` | `< 14 Ko` spec & `< 46 080` PASS |
| `resources/ui-v2/src/components/browser/NavigatorRail.svelte` | `25 663` | `< 46 080` PASS |
| `resources/ui-v2/src/styles/navigator-workspace.css` | `27 843` | `< 46 080` PASS |

### Runtime CEF 154.0.34 installé **[observé]**
`native/track-content-desktop/runtime/cef/154.0.34/runtime.json` :
```json
{
  "schema_version": 2,
  "protocol_version": 13,
  "offscreen_renderer": true,
  "offscreen_capture": true,
  "cef": "154.0.34",
  "chromium": "154.0.8037.98",
  "architecture": "x64",
  "sandbox": "cef_bootstrap",
  "proprietary_codecs": true,
  "ffmpeg_branding": "Chrome",
  "completedAt": "2026-12-26T23:13:11.786Z",
  "files": {
    "track-content-browser.exe": "cddab4dccb6c4d0ac01416864a9db5a021341514bb66570fa9716ce0a56a935c",
    "track-content-browser.dll": "cb915915e4d8a01138a54d8bfd13e9b7b56fffac618a486cab7ec2c43b5a0895",
    "libcef.dll": "66397adf92e7a9265e50d89e14d16fdf00f34b96bec35aca8099e16658e80534"
  }
}
```
Durée build incrémental `build.mjs --incremental` : `1m07s` (`release` `49.74s`).

---

## 3. Résultats des tests & vérifications

### 3.1 `browser-runtime` (`cargo test` & `cargo clippy --all-targets -- -D warnings`) **[observé]**
- **Tests unitaires :** `63 passed; 0 failed; 0 ignored` (`0.06s`), incluant :
  - `host::tests::extension_download_is_delegated_on_navigator_surface` (`ok`)
  - `host::tests::extension_download_stays_blocked_on_restricted_local_surface` (`ok`)
  - `host::tests::non_extension_rejected_download_is_never_marked_managed` (`ok`)
  - `host::tests::sanitize_load_extension_dirs_filters_deduplicates_and_strips_verbatim_prefix` (`ok`)
  - `keyboard_relay::tests::relays_whitelisted_shortcuts_and_protects_azerty_altgr` (`ok`, couvre `Ctrl+Maj+S`, `Ctrl+Alt+Maj+S` AltGr et `Ctrl+S`)
  - `keyboard_relay::tests::shortcut_tokens_match_the_shell_contract` (`ok`, couvre `"toggle_sessions"`)
- **Clippy (`--all-targets -- -D warnings`) :** `0` erreur, `0` warning.

### 3.2 Tests unitaires Rust ciblés Lot S1 (`track-content-desktop`) **[observé]**
Commande : `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- browser_extensions shell_link flow_browser::embed::tests session_worker::profile_lock_tests engine_tests parity_contract_tests --test-threads=1`
- **Résultat :** `25 passed; 0 failed; 0 ignored` (`2.11s`), incluant les **8** tests de `sites::browser_extensions::tests` :
  - `catalog_roundtrips_and_rejects_corrupted_or_oversized_files` (`ok`)
  - `local_dir_install_validates_manifest_and_excludes_private_files` (`ok`)
  - `crx2_and_crx3_unpack_and_reject_bad_headers_or_zip_slip` (`ok`)
  - `webstore_sync_picks_newest_version_and_respects_tombstones` (`ok`)
  - `toggle_enabled_updates_dirs_and_pending_restart_state` (`ok`)
  - `version_comparison_handles_multi_digit_segments` (`ok`)
  - `fingerprint_changes_when_new_extension_directory_appears` (`ok`)
  - `relative_dir_validator_blocks_traversal_and_private_names` (`ok`)
- `sites::shell_link::tests::only_protocol_shortcuts_reach_the_shell` (`ok`, inclut `"toggle_sessions"`)
- `sites::flow_browser::embed::tests::runtime_manifest_checks_versions_and_component_hashes` (`ok`, protocole `13`)
- `sites::flow_browser::session_worker::profile_lock_tests::stale_protocol_session_record_is_marked_for_purge` (`ok`)
- `ui_bridge::parity_contract_tests::tests::*` (4/4 `ok`, inclut `browser_extensions.rs` et `NavigatorExtensionsDrawer.svelte`)

*(Note : dans la suite globale `Invoke-MaintenanceGate.ps1`, `tc-agent-cli` a échoué sur un test sans rapport avec S1, détaillé en §3.4 ; `native_export::engine_tests` fait partie de `track-content-desktop` et a été mis à jour sur `protocol_version: 13`, vérifié par la compilation complète Clippy.)*

### 3.3 Micro-test réel isolé CEF 154.0.34 v13 (profil temporaire nettoyé) **[observé]**
Exécuté contre `runtime/cef/154.0.34/track-content-browser.exe` (`schema_version: 13`, script scratch `verify-cef154-s1.ps1`, profils temporaires supprimés en `finally`) :

1. **Test 1 — Extension partagée multi-sessions + isolation cookies + anti-doublon :**
   - `default_ext_marker`: `"shared-s1-ok"` (`document.readyState === "complete"`)
   - `uuid_ext_marker`: `"shared-s1-ok"` (`document.readyState === "complete"`)
   - `uuid_cookie_when_default_set`: `""` (cookie `tc_iso=from_default` strictement invisible dans UUID)
   - `default_cookie_after_uuid_set`: `"tc_iso=from_default"` (cookie `tc_iso=from_uuid` n’écrase pas `Default`)
   - `chrome.management.getAll()` : **`count: 1`** sur chacune des 4 cibles `chrome://extensions/` inspectées (`id: "gfeoapbmmpbfhffjnblfokgilmlbenfp"`, `name: "TC S1 Probe Extension"`, `enabled: true`, `installType: "development"`). **Aucun doublon d’extension.**
2. **Test 2 — `SurfaceDownloads` en mode manuel (`navigation_origins: null`) :**
   - Requêtes HTTP loopback observées : `["/test", ..., "/dl-trigger", ..., "/probe.crx", "/probe.crx", "/blocked.exe"]`.
   - Événements IPC reçus : `[{ "event": "download_rejected", "filename": "blocked.exe" }]`.
   - `crx_rejected`: **`false`** (le `.crx` servi en `application/x-chrome-extension` est délégué nativement à Chromium).
   - `empty_download_completed`: **`false`** (aucun événement `DownloadCompleted` vide pour `.crx` ni pour `.exe` rejeté).
   - `exe_rejected`: **`true`** (les téléchargements non autorisés restent rejetés proprement).

### 3.4 `Invoke-MaintenanceGate.ps1` (8 cœurs logiques, sans bridage) **[observé]**
Dernière exécution complète (`2026-12-27 05:33:58`, durée `865.7s`, rapport miroir `native/track-content-desktop/docs/maintenance-gate-report.md`) :

| Gate | Statut | Durée | Résumé |
| :--- | :--- | ---: | :--- |
| `1. Workspace Hygiene` | **PASS** | `7.6s` | Aucun artefact résiduel ni `.ps1` non-ASCII |
| `2. Modularity Budget` | **PASS** | `0.6s` | `Rust >200KB: 0 \| Rust 100-200KB: 16 \| UI v2 >45KB: 0` |
| `3. Cargo Check` | **PASS** | `0.0s` | `0` erreur de compilation (`--workspace --bins --tests`) |
| `4. Cargo Clippy (-D warnings)` | **PASS** | `52.1s` | `0` warning / `0` erreur (`--workspace --bins --tests`) |
| `5. Cargo Test` | **FAIL** | `683.8s` | `tc-agent-cli`: `301 passed; 1 failed` — `agent_registry::tests::zero_isolated_tools_contract` : `Unclassified tools: ["tools/channel-niche-manager.mjs"]` |
| `6. UI v2 (pnpm check & build)` | **PASS** | `121.4s` | `0` erreur `svelte-check`, `dist` compilé (`entry: 87.1 KB` / limite `205 KB`, `largest: 180.9 KB`, `total: 2870.6 KB`, `134` assets) |

> **Constat d’honnêteté sur Gate 5 :** le seul échec du workspace (`Unclassified tools: ["tools/channel-niche-manager.mjs"]`) provient d’un changement concurrent dans ce même worktree (`src/workspace_hub/store_niche_links.rs`, `WorkspaceChannelNichesTab.svelte`, `tools/channel-niche-manager.mjs`), **totalement hors périmètre du Lot S1**. Conformément à l’isolation des lots, ces fichiers n’ont pas été modifiés. Une fois cet outil classé dans `agent_registry` par la tâche propriétaire, `Invoke-MaintenanceGate.ps1` passera `6/6 PASS (FAIL: 0, WARN: 0)`.

---

## 4. Incidents rencontrés & corrections appliquées

1. **Erreur `zip 9.0.0` (`E0599`) sur `entry.name().to_owned()`** (`src/sites/browser_extensions.rs:611`) : `zip 9.0.0` renvoie `Result<Cow<'_, str>, ZipError>`. Corrigé avec `.map_err(...)?.into_owned()`.
2. **Avertissement Clippy `dead_code`** sur la variante `ExtensionIoOperation::PickLocal(String)` (`src/sites/flow_browser.rs:237`) : l’enum `ExtensionIoOperation` étant redondant (les 3 opérations suivent exactement le même chemin de réconciliation `ExtensionIoResult`), il a été supprimé.
3. **Préfixe Windows verbatim `\\?\` dans `--load-extension`** : `std::fs::canonicalize()` retourne `\\?\C:\...` sous Windows ; ajout de `strip_windows_verbatim_prefix` dans `browser-runtime/src/host.rs` pour transmettre un chemin standard compatible Chromium.
4. **Concurrence `EBUSY` sur `DevToolsActivePort` dans le script scratch** : ajout d’un `try/catch` de retry pendant l’écriture initiale par Chromium.

---

## 5. Limites connues & suites pour Lot S2

- **Clic interactif réel Chrome Web Store (GUI)** : la délégation `.crx` / `application/x-chrome-extension` est prouvée au niveau `SurfaceDownloads` en mode manuel CEF 154 réel, mais le clic interactif complet sur **Ajouter à Google Chrome** depuis la page CWS en ligne (et la vérification de l’absence de doublon d’icône entre une entrée `location: INTERNAL` et `--load-extension=<shared-extensions/store/<id>/<ver>>` dans `Default`) reste à observer lors d’un essai GUI manuel utilisateur.
- **Frappe clavier Win32 réelle `Ctrl+Maj+S`** : la logique de classification, la protection AZERTY/AltGr, le filtrage `shell_link.rs` et le routage scopé `shellShortcuts.ts` / `App.svelte` sont couverts par tests unitaires et compilés ; la frappe interactive dans le navigateur sera vérifiée visuellement avec le panneau Sessions du **Lot S2**.
- **Gate 5 externe (`tools/channel-niche-manager.mjs`)** : à résorber par la tâche propriétaire `workspace_hub` / niche-links avant le lancement final de `Invoke-MaintenanceGate.ps1` `6/6 PASS`.
