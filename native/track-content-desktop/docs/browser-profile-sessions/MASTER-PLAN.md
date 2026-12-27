# Plan Directeur — Profil Navigateur Partagé, Extensions Multi-Sessions & UX Sessions Sidekick (Lots S1 → S2)

- **Date :** 2026-12-26 (mis à jour le 2026-12-27)
- **Socle vérifié :** `main` @ `cb02fda5` (post lots B0–B4 + C1, protocole CEF `12 → 13`)
- **Diagnostic local de référence :** `native/track-content-desktop/docs/browser-ux-evolution/PROFILE-SESSIONS-EXTENSIONS-LOCAL-CHECK.md`
- **Décisions utilisateur validées :**
  1. **Modèle « 1 Profil partagé → N Sessions isolées » :** toutes les sessions d’un même profil partagent les mêmes extensions et accès rapides, tout en conservant une isolation stricte des cookies et comptes Google / YouTube / Google Flow / TikTok par `CefRequestContext`.
  2. **Deux modes d’installation d’extensions :** installation normale depuis le **Chrome Web Store** (« comme d’habitude », avec réplication automatique vers toutes les sessions du profil) **ET** chargement local d’un **dossier décompressé (`manifest.json`) ou fichier `.crx`**.
  3. **Correctif immédiat du bug d’installation Chrome Web Store** (observé sur capture réelle : `Download error: Download canceled` + bandeau rouge `Le téléchargement CEF est terminé, mais son reçu est invalide; fichier conservé : .`).
  4. **Expérience Sessions inspirée de Sidekick** dans le rail gauche (carte `Sessions` split en moitié basse, en-tête session active + recherche d’onglets, actions directes `Basculer` + `↗ Détacher`, veille mémoire inter-sessions, raccourci `Ctrl+Maj+S` scopé au Navigateur) sans jamais déborder sur le HWND CEF.

---

## 1. Décisions d’Architecture Verrouillées (Preuves CEF 154.0.34)

1. **Cause racine et correctif du blocage Chrome Web Store (Lot S1) :**
   - `SurfaceDownloads` (`browser-runtime/src/host.rs`) laisse désormais passer nativement les téléchargements d’extensions Chrome (`application/x-chrome-extension`, `.crx`, origines CWS sur surface Navigateur non restreinte) via `return 0` dans `on_before_download`, et ne publie plus `Event::DownloadCompleted` pour un téléchargement non suivi (`managed_downloads: HashSet<u32>`).
2. **Partage d’extensions multi-sessions prouvé sur CEF 154 (Lot S1) :**
   - Catalogue unique `<cef_profile>/shared-extensions/catalog.json` + dossiers immuables `store/` et `local/` injectés dans `Default` et toutes les sessions UUID via `--load-extension`, avec 100 % d’isolation des cookies prouvée en micro-test CEF 154.0.34.
3. **Protocole CEF v13 unifié (`12 → 13`) :**
   - Regroupe `Config.shared_extension_dirs`, le correctif `SurfaceDownloads`, et `ShellShortcut::ToggleSessions` (`Ctrl+Maj+S` -> `"toggle_sessions"`) dans une unique compilation de `browser-runtime` (`runtime/cef/154.0.34/runtime.json`).
4. **Expérience Sessions Sidekick (Lot S2) :**
   - En-tête de session active + recherche d’onglets temps réel, carte `Sessions` split bas (`~45 %` du rail `224 px`, zéro superposition CEF, animation GPU + `prefers-reduced-motion`), action `↗` détachement direct (`browser.session.detach`), veille mémoire inter-sessions (`tab_suspender.rs`, `30 s` par défaut), raccourci `Ctrl+Maj+S` scopé au Navigateur.

---

## 2. Feuille de Route & Statut Final

| Lot | Nom | Spécification | Rapport | Risque | Statut |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Lot S1** | Correctif Chrome Web Store, Catalogue d’Extensions Partagées du Profil (CWS + Local/`.crx`), Protocole CEF v13 (`--load-extension` + `Ctrl+Maj+S`) & Tiroir Extensions | `LOT-S1-SPEC.md` | [`LOT-S1-REPORT.md`](LOT-S1-REPORT.md) | Élevé | **Implémenté & Vérifié (CEF v13 + tests verts ; clic CWS GUI à confirmer en fenêtre réelle)** |
| **Lot S2** | UX Sessions Sidekick (Split bas ~45 %, En-tête + Recherche Onglets, Actions Survol `Basculer` / `↗ Détacher`, Veille Inter-Sessions, `Ctrl+Maj+S`) | `LOT-S2-SPEC.md` | [`LOT-S2-REPORT.md`](LOT-S2-REPORT.md) | Moyen | **Implémenté (code + tests + build UI v2 verts ; revue visuelle live WebView2 à confirmer en fenêtre réelle)** |

---

## 3. Garde-fous Invariants (S1 & S2)

- **Fichiers strictement protégés (vérifiés intacts) :** `native/track-content-desktop/Cargo.toml`, `native/track-content-desktop/Cargo.lock`, `native/track-content-desktop/browser-runtime/Cargo.toml`, `native/track-content-desktop/resources/ui-v2/package.json`, `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`, `scripts/bridge-watch.ps1`.
- **Budgets de modularité stricts :** 0 fichier Rust > `204 800` octets (`200 Ko`), 0 fichier UI v2 > `46 080` octets (`45 Ko`).
- **Hygiène statique & UI :** 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` non encapsulé, 100 % variables `tokens.css` (clair & sombre, zéro couleur hexadécimale UI en dur), `resources/ui-v2/dist/` synchronisé via `pnpm build`.
