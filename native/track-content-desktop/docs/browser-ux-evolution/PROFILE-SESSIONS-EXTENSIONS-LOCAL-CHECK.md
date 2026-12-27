# Diagnostic local — profils, sessions, extensions, raccourci et captures (CEF 154.0.34)

- **Date :** 26 décembre 2026
- **Branche / commit vérifié :** `main` @ `cb02fda5` (protocole CEF `12`, post-lot C1 `f254d2a7`)
- **Binaire testé (isolé, profil temporaire) :** `native/track-content-desktop/runtime/cef/154.0.34/track-content-browser.exe` (`cef 154.0.34`, `chromium 154.0.8037.98`)
- **Modification sur `main` :** aucune (uniquement ce fichier de diagnostic)

Chaque fait est marqué **[observé]** (sortie directe du micro-test CEF 154 ou inspection PNG) ou **[lu]** (code source, diff Git ou logs).

---

## 1. Chrome Web Store, `chrome://extensions` et partage d’extensions entre `Default` et session UUID

### 1.1 Accessibilité de `chrome://extensions` et du Chrome Web Store

- **Routage autorisé [lu] :** `browser-runtime/src/host.rs` (`valid_url`, lignes 387–396 et `navigation_allowed`, lignes 424–431) autorise explicitement `chrome://extensions` / `chrome://extensions/` et `chrome://bookmarks` / `chrome://bookmarks/` sans `navigation_origins`, et `browser-runtime/src/native_commands.rs` (ligne 55) résout `IDC_MANAGE_EXTENSIONS` vers `chrome://extensions/`. Les `RequestContext` sont séparés par dossier enfant direct (`Default` vs `<uuid>`, `session_contexts.rs`, lignes 48–92).
- **`chrome://extensions/` dans `Default` et UUID [observé] :** fonctionnel dans **les deux** sessions (`title: "Extensions"`, `<extensions-manager>` présent, `chrome.management.getAll()` et `chrome.developerPrivate.getExtensionsInfo()` disponibles et opérationnels).
- **Chrome Web Store (`https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh`) [observé] :**
  - Accessible sans événement `navigation_blocked` ni `error` dans **les deux** sessions (`Default` et UUID).
  - `navigator.userAgent` = `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/154.0.0.0 Safari/537.36`
  - `navigator.userAgentData.brands` = `[{"brand": "Not A(Brand", "version": "99"}, {"brand": "Chromium", "version": "154"}]` (absence de la marque `"Google Chrome"`).
  - En conséquence, la page affiche le bandeau **« Passez à Chrome pour installer des extensions et des thèmes »** avec un bouton **`Installer Chrome`** (`disabled: false`), **tout en exposant aussi** le bouton **`Ajouter à Google Chrome`** (`disabled: false`). Le clic d’installation interactive depuis le CWS n’a pas été exécuté dans ce micro-test sans UI visible.
- **Isolation des cookies [observé] :** sur `http://127.0.0.1:<port>/test`, un cookie `tc_iso=from_default` posé dans `Default` est invisible dans UUID (`""`) ; `tc_iso=from_uuid` posé dans UUID n’écrase pas `tc_iso=from_default` dans `Default`.

### 1.2 Chargement simultané d’une extension dans `Default` et UUID (sans partager les cookies)

Tests exécutés avec une extension MV3 locale minimale (`content_scripts` sur `http://127.0.0.1/*` posant `document.documentElement.dataset.tcProbeExt`) et des profils temporaires jetables :

| Méthode testée | Résultat dans `Default` | Résultat dans UUID | Cookies isolés ? | Persistance / limite |
|---|---|---|---|---|
| **`--load-extension=<dossier_mv3_local>`** | **Actif [observé]** (`dataset="loaded-via-switch"`, `chrome.management`: `enabled: true`, `location: "UNPACKED"`) | **Actif [observé]** (même ID `npgknhifichadnhcefmfbgjdhpbdoncn`, `enabled: true`, `location: "UNPACKED"`) | **Oui [observé]** (`Default`: `tc_iso=def2`, `UUID`: `""`) | **Éphémère** : au redémarrage sans le switch, l’extension disparaît même dans `Default` **[observé]**. Compatible avec une liste de dossiers passée à chaque lancement dans `BrowserApp::on_before_command_line_processing` (`host.rs:2348`). |
| **`--load-extension=<profile>/Default/Extensions/<id>/<ver>`** (dossier style CWS décompressé) | **Actif [observé]** (`dataset="from-default-extensions-dir"`) | **Actif [observé]** (`dataset="from-default-extensions-dir"`) | Oui (architecture `RequestContext` inchangée) | Même caractère éphémère : il faut passer le chemin du dossier versionné actif à chaque démarrage. |
| **Réplication `Extensions/` + `Preferences` (sans `Secure Preferences`) avant création du `RequestContext`** | Non testé (cible = UUID) | **Ignoré / refusé [observé]** (`dataset=null`, `extensions: []`, `devExtensions: []`) | Oui | Chromium 154 stocke `extensions.settings` dans **`Secure Preferences`**, pas dans `Preferences` (`default_prefs_ext_keys: []` **[observé]**). |
| **Copie `Preferences` + `Secure Preferences` depuis `Default` vers UUID (sans `Network/Cookies`)** | — | **Non concluant pour une extension CWS [observé]** : les clés et `protection.super_mac` sont conservées après passage sur UUID, **mais** le test utilisait une entrée issue de `--load-extension`, non rechargée sans le switch ni dans `Default` ni dans UUID | Oui (aucun cookie copié) | La réplication de `Secure Preferences` pour une extension CWS (`location: INTERNAL`) **n’est pas prouvée** par ce micro-test et reste exposée à la vérification MAC (`PrefHashFilter`) et aux mises à jour de version. |
| **`<profile>/<uuid>/External Extensions/<id>.json`** | — | **Ignoré [observé]** (`extensions: []`) | Oui | Non pris en charge sur Windows par Chromium 154. |
| **Registre Windows `ExternalRegistryLoader` (`HKCU\Software\Google\Chrome\Extensions\*`)** | **Scanné [observé dans `cef.log`]** | **Scanné [observé dans `cef.log`]** | Oui | Les logs montrent `external_registry_loader_win.cc:147` exécuté pour **chaque** profil (et deux erreurs de version `6.42.64` vs `6.43.18` issues d’entrées déjà présentes sur la machine). **À éviter** : pollue aussi le Chrome système de l’utilisateur. |

### Recommandation (point 1)

- **Approche immédiatement fonctionnelle, isolée et vérifiée [observé] :** passer `--load-extension=<dir1>,<dir2>,...` dans `BrowserApp::on_before_command_line_processing` (`host.rs:2348`) pour les extensions locales décompressées (et éventuellement pour les dossiers versionnés `Default/Extensions/<id>/<ver>` déjà présents sur disque). Cela charge l’extension simultanément dans `Default` et dans toutes les sessions UUID **sans toucher aux cookies ni au registre Windows**.
- **Point de vigilance :** ne pas utiliser `HKCU\Software\Google\Chrome\Extensions` (impacte le Chrome externe de l’utilisateur) ni copier `Preferences` seul (ignoré par CEF 154). Si l’installation interactive directe depuis le Chrome Web Store doit aussi fonctionner de façon fiable, vérifier en fenêtre réelle le comportement du bouton `Ajouter à Google Chrome` malgré le bandeau `Passez à Chrome` dû à `brands: Chromium`.

---

## 2. Raccourci `Alt+S` vs `Ctrl+Maj+S` (`keyboard_relay.rs`)

### Constat dans le code [lu]

- `browser-runtime/src/keyboard_relay.rs` (lignes 102–125) impose actuellement `if !ctrl || alt || altgr || meta { return None; }` et consomme uniquement `KeyEventType::RAWKEYDOWN` (ligne 144). Les raccourcis relayés sont :
  - `Ctrl+K` (hors champ éditable) → `command_palette`
  - `Ctrl+Maj+E` → `toggle_browser`
  - `Ctrl+Maj+B` → `toggle_rail`
- `resources/ui-v2/src/App.svelte` (lignes 362–379) suit la même convention `Ctrl+Maj+<lettre>` (`Ctrl+Maj+E`, `Ctrl+Maj+B`, `Ctrl+Maj+1..5`).
- Aucun binding `Alt+S` ou `Ctrl+Maj+S` n’existe actuellement dans `browser-runtime/src/` ni dans `App.svelte`.
- **Conflit découvert hors Navigateur [lu] :** `native/track-content-desktop/src/agent_cli/shortcuts.rs:311` déclare déjà **`Ctrl+Shift+S`** pour `montage_timeline` (« Extrait l’audio intégré du clip vidéo sélectionné »), **restreint au contexte `TIMELINE_SHORTCUT_GUARD`**. `WorkPanelDossier.svelte:111` intercepte uniquement `Ctrl+S` (sans `Shift`).

### Comparaison technique

| Critère | `Alt+S` (sans `Ctrl`) | `Ctrl+Maj+S` |
|---|---|---|
| **Préservation AZERTY / `AltGr`** | Oui (`AltGr` = `Ctrl+Alt` ou `FLAG_ALTGR_DOWN`) | Oui (`!alt && !altgr`) |
| **Conflits Win32 / CEF Chrome Runtime** | **Élevé** : `Alt+S` génère `WM_SYSKEYDOWN` + `WM_SYSCHAR` + `WM_SYSKEYUP`. Consommer uniquement `RAWKEYDOWN` dans `on_pre_key_event` laisse passer `WM_SYSCHAR` (bip système / mnémonique Windows) et le relâchement `Alt` (focus du menu native `⋮` de Chrome Runtime). | **Aucun** (`WM_KEYDOWN` standard, aucun mnémonique ni activation de barre de menu). |
| **Conflits pages web** | **Modéré** : utilisé par `accesskey="s"` sur plusieurs sites (Wikipedia, GitHub, Reddit, etc.). | **Faible** : Chromium réserve `Ctrl+S` (Enregistrer la page), mais laisse `Ctrl+Maj+S` libre par défaut (contrairement à Edge). |
| **Conflits internes Track Content** | Aucun trouvé **[lu]**. | Scopé : `Ctrl+Shift+S` existe déjà dans `montage_timeline` (`shortcuts.rs:311`, garde `TIMELINE_SHORTCUT_GUARD`). **Inactif** dans l’écran **Navigateur** et dans les pages CEF. |
| **Cohérence `keyboard_relay.rs` / `App.svelte`** | Nécessite de relâcher le garde-fou `!ctrl || alt` et de gérer `WM_SYSCHAR`/`WM_SYSKEYUP`. | S’insère directement avec `(VK_S, true)` sans changer les gardes AZERTY/AltGr. |

### Recommandation (point 2)

- **Déconseiller `Alt+S`** à cause des effets secondaires Win32/Chrome Runtime (`WM_SYSCHAR`, focus du menu `⋮` au relâchement d’`Alt`).
- **Préférer `Ctrl+Maj+S` uniquement dans le contexte Navigateur** (si l’on évite tout déclenchement global sur `montage_timeline`), et trancher explicitement selon l’action voulue si `focus_on_editable_field` doit être ignoré (comme `Ctrl+Maj+K` dans un champ texte) ou autorisé (comme `Ctrl+Maj+E`/`Ctrl+Maj+B`). Si un raccourci **strictement global y compris sur la timeline** est requis, choisir une autre touche libre que `S`.

---

## 3. Validité des captures de référence du rail (`design/native-desktop-mockups/browser-ux-2026-12-26/after/`)

**Conclusion : non**, les **24 captures PNG** de `design/native-desktop-mockups/browser-ux-2026-12-26/after/` (datées du `26/12/2026` à `03:21–03:24`, protocole CEF **v11**, lots B0–B4 @ `961d33a9`) **ne reflètent plus exactement le build actuel** (`HEAD` `cb02fda5`, protocole CEF **v12**, après le commit `f254d2a7` / lot C1).

### Écarts vérifiés depuis `after/` (`git show f254d2a7` **[lu]** + inspection PNG **[observé]**)

1. **Barre Chromium en mode sombre [observé vs lu] :** `after/01-navigation-dark-1360x860.png` et `after/02-sessions-dark-1360x860.png` montrent encore une barre d’adresse Chromium **blanche/claire** (mentionnée comme point ouvert dans `ALL-B-LOTS-LOCAL-REPORT.md` §7). Le lot C1 (`f254d2a7`) a ajouté `BrowserAppearance` (`keyboard_relay.rs`), `set_chrome_color_scheme(ColorVariant::DARK, 0)` (`session_contexts.rs:124–129`), `background_color` initial (`host.rs:341`) et `.browser-viewport-slot { background: var(--bg-app); }` (`navigator-workspace.css:989`).
2. **4e bouton d’accès rapide du rail (`NavigatorRail.svelte`) [lu] :** l’icône statique **YouTube** (`https://www.youtube.com/`) visible dans `after/` est remplacée par un raccourci dynamique **Creator Studio** (`YouTube Studio` `https://studio.youtube.com/` ou `TikTok Studio` `https://www.tiktok.com/tiktokstudio` avec icône SVG TikTok selon la plateforme de la chaîne active), ouvrant la page dans la session liée `cefSessionId` via `browser.page.open_in_session` avec info-bulle enrichie.
3. **Info-bulles de la barre de titre (`Titlebar.svelte`) [lu] :** en mode Navigateur, le bouton de barre latérale retire `(Ctrl+Maj+B)` ; le bouton Navigateur ajoute `(Ctrl+Maj+E)`.
4. **Redimensionnement (`NavigatorWorkspace.svelte`) [lu] :** le rectangle transmis à Chromium est figé pendant `workspaceLayout.panelResizing` pour ne renvoyer qu’une seule géométrie au relâchement.

### Éléments encore fidèles

- Géométrie générale du rail déplié et du rail compact 48 px.
- Tiroir Sessions, vue Favoris, barre de titre `Médias` / `Capturer des médias`, et rendu global en thème clair (`after/01-navigation-light-1360x860.png`).

---

## 4. Limites et hygiène du diagnostic

- Les scripts de micro-test isolés ont été exécutés depuis le dossier scratch de la session et tous les répertoires temporaires de profil ont été supprimés en fin de test.
- Aucun fichier source suivi sur `main`, aucun profil utilisateur (`%USERPROFILE%\.track-content`) et aucun binaire dans `runtime/cef/154.0.34/` n’a été modifié.
- Limites non couvertes : clic réel sur `Ajouter à Google Chrome` dans une fenêtre interactive, et test de réplication `Extensions/` + `Secure Preferences` d’une vraie extension installée depuis le CWS (`location: INTERNAL`).
