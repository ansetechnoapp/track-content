# LOT-S1-SPEC — Correctif Chrome Web Store, Extensions Partagées du Profil (CWS + Local/`.crx`) & Protocole CEF v13

- **Destinataire :** Agent d’implémentation local
- **Date :** 2026-12-26
- **Plan parent :** `native/track-content-desktop/docs/browser-profile-sessions/MASTER-PLAN.md`
- **Diagnostic local de référence :** `native/track-content-desktop/docs/browser-ux-evolution/PROFILE-SESSIONS-EXTENSIONS-LOCAL-CHECK.md`
- **Rapport obligatoire en fin de lot :** `native/track-content-desktop/docs/browser-profile-sessions/LOT-S1-REPORT.md`

---

## 0. Fichiers Protégés & Périmètre Autorisé

### Fichiers STRICTEMENT PROTÉGÉS (ne jamais modifier)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/browser-runtime/Cargo.toml`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `scripts/bridge-watch.ps1`

### Fichiers nouveaux à créer
1. `native/track-content-desktop/src/sites/browser_extensions.rs` *(catalogue du profil, dépaquetage CRX2/CRX3 pur Rust + `zip` déjà présent, validation dossier décompressé, miroir auto CWS `store/` + `local/`, 0 copie de cookies/préférences privées — < 28 Ko)*.
2. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorExtensionsDrawer.svelte` *(tiroir inline dans le rail `224 px` pour gérer les extensions partagées du profil — < 14 Ko)*.

### Fichiers existants dans le périmètre
- Moteur CEF (`browser-runtime/`):
  - `browser-runtime/src/protocol.rs`
  - `browser-runtime/src/host.rs`
  - `browser-runtime/src/keyboard_relay.rs`
- Hôte Rust (`src/`):
  - `src/sites.rs` (déclaration `mod browser_extensions;` et exposition snapshot/actions)
  - `src/sites/flow_browser.rs`
  - `src/sites/flow_browser/embed.rs`
  - `src/sites/flow_browser/session_worker.rs`
  - `src/sites/media_helpers.rs`
  - `src/ui_bridge/browser.rs`
  - `src/ui_bridge/handlers/browser_dispatch.rs`
  - `src/ui_bridge/parity_contract_tests.rs` (si de nouveaux fichiers UI v2 y sont vérifiés)
- Packaging / gardes protocole :
  - Tous les fichiers référençant la version de protocole CEF `12` (`packaging/Build-DesktopPackage.ps1`, `browser-runtime/build.mjs`, `src/sites/flow_browser/embed.rs`, tests associés) → passer proprement à `13`.
- UI v2 (`resources/ui-v2/src/`):
  - `resources/ui-v2/src/lib/types.ts`
  - `resources/ui-v2/src/lib/browser.svelte.ts`
  - `resources/ui-v2/src/components/browser/NavigatorRail.svelte`
  - `resources/ui-v2/src/styles/navigator-workspace.css`

---

## 1. Étape 1 — Correctif Chrome Web Store & Téléchargements dans `browser-runtime/src/host.rs`

### 1.1 Diagnostic exact corrigé
Aujourd’hui (`host.rs:2842–2932`), `SurfaceDownloads` intercepte chaque téléchargement dès que `current_surface_policy()` est `Some(_)`. En mode Navigateur normal (`controlled == false`), `session_worker.rs:342` active cette politique pour capturer les médias Flow/Pixabay. Lors d’un clic sur **Ajouter à Chrome** sur le Chrome Web Store :
1. Chromium télécharge un paquet `.crx` (`application/x-chrome-extension` / `clients2.googleusercontent.com/crx/...`).
2. `before_download_decision` refuse `.crx` (`path: None`, `return_value: 1`) → Chromium annule l’installation (`Download error: Download canceled`).
3. `on_download_updated` émet `Event::DownloadCompleted { filename: "", success: false }` → `native_downloads.rs:632` affiche le bandeau rouge `Le téléchargement CEF est terminé, mais son reçu est invalide; fichier conservé : .`.

### 1.2 Implémentation exacte
1. Ajouter dans `browser-runtime/src/host.rs` une fonction pure testable :
   ```rust
   fn is_chrome_extension_download(
       url: &str,
       suggested_name: &str,
       mime_type: &str,
       policy: &SurfacePolicy,
   ) -> bool
   ```
   - Retourne `false` immédiatement si `policy.navigation_origins.is_some()` (les surfaces locales restreintes comme `/tools` ne doivent jamais installer d’extensions).
   - Sur la surface Navigateur (`policy.navigation_origins.is_none()`), retourne `true` si l’une des conditions suivantes est vérifiée :
     - `mime_type.trim().eq_ignore_ascii_case("application/x-chrome-extension")`
     - `suggested_name.trim().to_ascii_lowercase().ends_with(".crx")`
     - URL `https://` dont l’hôte (parsé proprement, sans correspondance naïve de sous-chaîne) est `clients2.googleusercontent.com`, `clients2.google.com` ou `chromewebstore.google.com` et dont le chemin contient `/crx` ou se termine par `.crx` (insensible à la casse).
2. Dans `SurfaceDownloads::can_download` :
   - Si `is_chrome_extension_download(&url_str, "", "", &policy)` → retourner `1` immédiatement sans émettre `DownloadBlocked`.
3. Dans `SurfaceDownloads::on_before_download` :
   - Lire `mime = CefString::from(&item.mime_type()).to_string()`.
   - Si `is_chrome_extension_download(&target, &suggested, &mime, &policy)` → **ne rien émettre**, ne pas appeler `callback.cont`, et **retourner `0`** pour laisser Chromium Chrome Runtime exécuter son installation d’extension native (dépaquetage `.crx`, confirmation utilisateur, enregistrement dans `<session>/Extensions/<id>/<version>/`).
4. **Suivi strict des IDs de téléchargements gérés (`MANAGED_DOWNLOAD_IDS`) :**
   - Maintenir un `HashSet<u32>` (dans `STATE` ou thread-local UI thread) contenant uniquement les `item.id()` pour lesquels `on_before_download` a effectivement appelé `callback.cont(...)` et émis `Event::DownloadStarted`.
   - Dans `SurfaceDownloads::on_download_updated` :
     - Si `!is_managed_download(item.id())` → retourner immédiatement sans émettre `Event::DownloadCompleted`.
     - Lorsque `is_complete != 0 || is_interrupted != 0 || is_canceled != 0`, retirer `item.id()` du set avant d’émettre `Event::DownloadCompleted` (et ne jamais émettre si `filename.is_empty()`).
5. **Tests unitaires obligatoires dans `browser-runtime/src/host.rs` :**
   - `extension_download_is_delegated_on_navigator_surface` (CWS URL, `.crx`, mime `application/x-chrome-extension`).
   - `extension_download_stays_blocked_on_restricted_local_surface` (`navigation_origins: Some(...)` -> `false`).
   - `non_extension_rejected_download_is_never_marked_managed` (garantit la fin des faux `DownloadCompleted` vides).

---

## 2. Étape 2 — Protocole CEF v13 (`--load-extension` partagé + `Ctrl+Maj+S` préparé pour S2)

Regrouper les deux besoins `browser-runtime` de S1 et S2 dans **une seule montée de protocole `12 → 13`** :

1. **`browser-runtime/src/protocol.rs` :**
   - `pub const PROTOCOL_VERSION: u32 = 13;`
   - Ajouter sur `Config` :
     ```rust
     #[serde(default)]
     pub shared_extension_dirs: Vec<PathBuf>,
     ```
2. **`browser-runtime/src/host.rs` :**
   - Passer `shared_extension_dirs: Vec<PathBuf>` à `BrowserApp` (en lisant `config.shared_extension_dirs` avant `cef::initialize`).
   - Dans `BrowserApp::on_before_command_line_processing` (`host.rs:2348`) :
     - Filtrer chaque dossier via un helper pur `sanitize_load_extension_dirs(dirs: &[PathBuf]) -> Option<String>` :
       - Canonique / existant / dossier réel contenant `manifest.json` (fichier régulier),
       - Rejeter tout chemin contenant `,` (séparateur interne Chromium de `--load-extension`) avec log stderr explicite,
       - Dédupliquer en conservant l’ordre, borner à 32 extensions maximum,
       - Joindre par `,` et passer `line.append_switch_with_value(Some(&CefString::from("load-extension")), Some(&CefString::from(joined.as_str())))`.
3. **`browser-runtime/src/keyboard_relay.rs` :**
   - Ajouter `const VK_S: i32 = 0x53;` et la variante `ShellShortcut::ToggleSessions` -> token `"toggle_sessions"`.
   - Dans `classify_shell_shortcut` : ajouter `(VK_S, true) => Some(ShellShortcut::ToggleSessions)` (conserve intact `if !ctrl || alt || altgr || meta { return None; }`, préserve AZERTY/AltGr et zéro conflit Win32 `WM_SYSCHAR`).
   - Côté hôte Rust / WebView2 (`src/ui_v2/mod.rs` ou le relais `Event::ShellShortcut` existant + `App.svelte`) : relayer `"toggle_sessions"` uniquement quand l’écran actif est `browser` (`app.isBrowser`), pour basculer le panneau Sessions du rail (et déplier le rail s’il est replié).
4. **Gardes de version protocole :**
   - Mettre à jour tous les emplacements qui vérifient la version de protocole CEF (`12 → 13`), recompiler `browser-runtime` via `node native/track-content-desktop/browser-runtime/build.mjs` et vérifier le manifeste installé dans `runtime/cef/154.0.34/`.

---

## 3. Étape 3 — Catalogue d’Extensions Partagées du Profil (`src/sites/browser_extensions.rs`)

Créer `native/track-content-desktop/src/sites/browser_extensions.rs` (< 28 Ko), entièrement isolé et testable hors-ligne :

### 3.1 Stockage sur disque (zéro partage de cookies)
Sous `<cef_profile>/shared-extensions/` :
- `catalog.json` (`schema_version: 1`, taille max lue `256 KiB`, écriture atomique fichier temporaire + rename) :
  - `id: String` (ID Chrome 32 lettres `a..=p` pour les paquets Web Store / CRX, ou identifiant stable `local-<sha256_prefix_16>` pour un dossier local sans `key` dans `manifest.json`)
  - `name: String` (résolu depuis `manifest.json`, avec résolution basique `__MSG_...__` depuis `_locales/fr/messages.json` puis `_locales/en/messages.json` puis `default_locale`, repli propre sur le nom de dossier)
  - `version: String`
  - `source: ExtensionSource` (`WebStore`, `LocalDir`, `LocalCrx`)
  - `enabled: bool`
  - `relative_dir: String` (chemin relatif strictement contenu sous `shared-extensions/`, ex. `store/<id>/<version>` ou `local/<id>`)
  - `discovered_from_session: Option<String>` (traçabilité informative uniquement)
  - `installed_at_ms: i64`
- Sous-dossiers immuables :
  - `shared-extensions/store/<ext_id>/<version>/` (copie du code uniquement des extensions Chrome Web Store détectées dans `Default/Extensions/` ou `<uuid>/Extensions/`)
  - `shared-extensions/local/<id>/` (copie validée d’un dossier local décompressé ou contenu extrait d’un fichier `.crx`)

### 3.2 Garde-fous sécurité & intégrité
- **Zéro fuite de données privées :** ne jamais lire, copier ni lier `Cookies`, `Network/`, `Local Storage/`, `IndexedDB/`, `Local Extension Settings/`, `Sync Extension Settings/` ou `Secure Preferences`.
- **Dépaquetage CRX2 & CRX3 pur Rust :**
  - Vérifier la signature magique `b"Cr24"`, supporter version `2` (`offset = 16 + pubkey_len + sig_len`) et version `3` (`offset = 12 + header_size`), rejeter tout fichier > `64 MiB` ou tronqué, extraire le ZIP résultant avec le crate `zip` déjà présent en bloquant strictement tout `..` / chemin absolu / symlink (anti Zip-Slip) et plafond `256 MiB` décompressés / `4 096` entrées max.
- **Validation `manifest.json` :** vérifier JSON valide + `manifest_version` (`2` ou `3`) + `name` + `version`.
- **Copie dossier local (`LocalDir`) :** refuser symlinks sortants, plafonner à `256 MiB` / `4 096` fichiers, valider `manifest.json` avant bascule atomique.

### 3.3 Découverte & réplication automatique des installations Chrome Web Store
- Fonction `sync_webstore_extensions(profile: &Path, session_ids: &[String]) -> Result<SyncReport, String>` :
  - Parcourt `profile/Default/Extensions` et `profile/<session_id>/Extensions` pour chaque session connue du catalogue.
  - Pour chaque `<ext_id>` valide (32 caractères `a..=p`) et sa version la plus récente contenant `manifest.json` :
    - Si non présent dans `catalog.json` (ou version plus récente disponible) et non explicitement marqué comme supprimé par l’utilisateur (`tombstones` borné dans `catalog.json` pour éviter qu’une extension supprimée du profil ne réapparaisse tant qu’elle existe encore dans le dossier `Extensions/` d’une session) : copie son dossier immuable dans `shared-extensions/store/<ext_id>/<version>/` et l’ajoute au catalogue avec `enabled: true`.
  - Retourne `changed: bool` et le nombre d’extensions synchronisées.
- **Vérification obligatoire anti-doublon CEF 154 lors de l’implémentation :**
  - Tester en conditions réelles CEF 154 (profil temporaire) le comportement de `chrome.management.getAll()` dans `Default` et dans une session UUID lorsqu’une extension installée via CWS dans `Default` est également transmise via `--load-extension=<shared-extensions/store/<id>/<ver>>`.
  - Documenter le résultat exact dans `LOT-S1-REPORT.md`. Si une extension CWS est bien active dans `Default` et `UUID` sans doublon d’icône, conserver la règle simple ; si `Default` affiche deux instances (une `INTERNAL` et une `UNPACKED`), consigner et appliquer le garde-fou propre (sans corruption de `Secure Preferences`).

### 3.4 Cycle de vie & application à chaud (`pendingRestart`)
- Au démarrage du processus CEF (`session_worker.rs` → `embed.rs`), calculer `enabled_extension_dirs(&profile)` et les injecter dans `Config.shared_extension_dirs`, tout en mémorisant le jeu effectivement chargé dans le processus CEF courant (`loaded_extension_ids`).
- Tant que CEF tourne :
  - `sync_webstore_extensions` est exécuté au démarrage du Navigateur, à la demande (`browser.extensions.sync`), et périodiquement / sur changement de mtime léger des dossiers `Extensions/` (sans bloquer l’UI).
  - Si l’ensemble `enabled` du catalogue diffère de `loaded_extension_ids` (ajout CWS, ajout local/`.crx`, activation/désactivation ou suppression), `snapshot.extensions.pendingRestart = true`.
  - La commande `browser.extensions.apply_restart` relance proprement uniquement le composant CEF (en préservant les sessions et onglets ouverts via le mécanisme existant de restauration d’onglets) afin que les nouvelles extensions soient actives dans **toutes** les sessions.

---

## 4. Étape 4 — Contrats RPC, Commandes & Tiroir UI v2 (`NavigatorExtensionsDrawer.svelte`)

### 4.1 Snapshot & commandes Rust (`ui_bridge/browser.rs`, `handlers/browser_dispatch.rs`, `sites/media_helpers.rs`)
- Enrichir `initial_snapshot()` et `browser_snapshot()` d’un bloc :
  ```json
  "extensions": {
    "items": [
      {
        "id": "...",
        "name": "...",
        "version": "...",
        "source": "webstore",
        "enabled": true,
        "loaded": true
      }
    ],
    "pendingRestart": false,
    "busy": false,
    "lastError": null
  }
  ```
- Ajouter les routes JSON-RPC et variantes `BrowserUiCommand` correspondantes :
  - `browser.extensions.sync` → rescanner les installations Chrome Web Store des sessions
  - `browser.extensions.pick_local` (`{ kind: "folder" | "crx" }`) → ouvre un sélecteur natif `rfd` (dossier ou fichier `.crx`), valide et installe dans `shared-extensions/local/`
  - `browser.extensions.install_local` (`{ path: string }`) → variante directe sans dialogue pour agents / tests automatisés
  - `browser.extensions.set_enabled` (`{ id: string, enabled: bool }`)
  - `browser.extensions.remove` (`{ id: string }`)
  - `browser.extensions.apply_restart` → redémarre proprement le composant CEF avec la liste d’extensions à jour en préservant les onglets ouverts
- Mettre à jour `resources/ui-v2/src/lib/types.ts` et `resources/ui-v2/src/lib/browser.svelte.ts` (`BrowserRailTab = 'tabs' | 'bookmarks' | 'sessions' | 'extensions'`).

### 4.2 Tiroir UI `NavigatorExtensionsDrawer.svelte` (< 14 Ko, 100 % `tokens.css`)
- **Point d’entrée :** bouton icône **Extensions** (`24×24 px` minimum, `title="Extensions partagées du profil"`, `aria-label="Afficher les extensions du profil"`, petit point accentué discret si `pendingRestart === true`) placé dans le pied de rail `.zen-footer-bar` à côté du bouton **Favoris**.
- **Strictement contenu dans les `224 px` du rail :** zéro menu flottant au-dessus de CEF, zéro flash gris.
- **Contenu (100 % français, 0 couleur en dur) :**
  1. En-tête `EXTENSIONS DU PROFIL` + boutons icônes `↻` (Synchroniser les installations Web Store) et `×` (Revenir aux onglets, `Échap`).
  2. Bandeau contextuel affiché uniquement si `pendingRestart === true` : texte court *« Redémarrer le navigateur pour appliquer partout »* + bouton primaire **`Appliquer`** (`disabled={tabsLocked}` pendant une capture média).
  3. Barre d’ajout compacte sur 1 ligne :
     - **`Web Store`** (ouvre `https://chromewebstore.google.com/` dans la session active),
     - **`+ Dossier`** (`pick_local`, `kind: 'folder'`),
     - **`+ .crx`** (`pick_local`, `kind: 'crx'`).
  4. Liste des extensions du profil : nom (tronqué avec `title`), version + badge source (`Web Store` / `Local`), interrupteur activer/désactiver, bouton supprimer avec confirmation 2 clics (`Suppr ?`).
  5. État vide clair expliquant que toute extension installée depuis le Chrome Web Store ou chargée localement est automatiquement partagée entre toutes les sessions du profil sans partager les cookies.

---

## 5. Étape 5 — Tests Obligatoires & Validation Locale Réelle

Consigner toutes les sorties exactes (avec marqueurs **[observé]** / **[lu]**) dans `native/track-content-desktop/docs/browser-profile-sessions/LOT-S1-REPORT.md` :

1. **Tests unitaires `browser_extensions.rs` (≥ 8 tests 100 % hors-ligne) :**
   - Création / lecture / persistance atomique de `catalog.json` + rejet fichier corrompu/surdimensionné.
   - Installation dossier local valide + rejet dossier sans `manifest.json` ou avec symlink sortant.
   - Dépaquetage CRX2 et CRX3 valides + rejet en-tête corrompu + blocage Zip-Slip (`../evil`).
   - Synchronisation miroir CWS depuis `Default/Extensions/<id>/<ver>` et `<uuid>/Extensions/<id>/<ver>` avec sélection de la version la plus récente et respect des `tombstones` après suppression.
   - Activation/désactivation + calcul exact de `enabled_extension_dirs()` et `pendingRestart`.
   - Vérification stricte qu’aucun fichier `Cookies` / `Local Storage` / `Secure Preferences` n’est copié dans `shared-extensions/`.
2. **Test d’intégration isolé CEF 154 (profil temporaire jetable nettoyé en fin de test) :**
   - Vérifier qu’après le correctif `SurfaceDownloads`, l’installation d’une extension depuis le Chrome Web Store (ou téléchargement `.crx` simulé / réel en fenêtre visible) n’est **plus** annulée par `Download error: Download canceled` et ne génère **plus** le bandeau rouge de reçu invalide.
   - Vérifier qu’une extension enregistrée dans `shared-extensions/` est active simultanément dans `Default` et dans une session UUID **avec cookies 100 % isolés** (`tc_iso=default` invisible dans UUID et inversement).
   - Vérifier que `Ctrl+Maj+S` est relayé en `"toggle_sessions"` depuis CEF sans casser AZERTY/AltGr.
3. **Portes complètes (séquentielles) :**
   - `cargo test` & `cargo clippy --all-targets -- -D warnings` dans `browser-runtime/`
   - Rebuild runtime CEF (`node native/track-content-desktop/browser-runtime/build.mjs`)
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (0 erreur) & `build`
   - `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **PASS (FAIL: 0, WARN: 0)**, 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko.
