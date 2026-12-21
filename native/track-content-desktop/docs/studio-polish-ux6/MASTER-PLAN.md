# MASTER-PLAN — Programme UX6 : Navigateur Zen CEF, SSOT Studio, Zéro Faux Vide & Finitions Visuelles

- **Date :** 2026-12-21
- **Base initiale :** HEAD `76accdcb` → **HEAD courant :** `c3c00438` + UX6-1..UX6-4 + 6 correctifs post-audit
- **Statut global :** **VALIDÉ À 100 % & CLÔTURÉ** (`Invoke-MaintenanceGate.ps1` du `2026-12-21 12:01:45` : **6/6 PASS**, `FAIL: 0`, `WARN: 0`, **2 114 passed / 0 failed / 5 ignored**, `dist/index.html` reconstruit à `12:01:44`, chunk d'entrée **77 KB** / limite 205 KB, binaire debug **78 982 KB**, 7 périmètres protégés intacts)
- **Origine :** Audit complet de la session vidéo réelle `EP01 — ASML` (7 min 22 s) + audit du code source vivant + benchmark marché (Zen Browser, Descript, CapCut Desktop, DaVinci Resolve / Fairlight)
- **Nombre de lots :** **4 lots** (`UX6-1` → `UX6-4`) + **1 passe de clôture & revalidation post-audit**

---

## 0. RÈGLE ABSOLUE D'EXÉCUTION — RESPECTÉE (100 % CODE-ONLY LOTS 1 → 4)

Les 4 lots (`UX6-1` à `UX6-4`) ont été écrits intégralement en mode Code-Only avant toute compilation, suivis de l'audit cloud ligne par ligne (6 correctifs chirurgicaux appliqués) puis de la revalidation complète `Invoke-MaintenanceGate.ps1` **6/6 PASS (`FAIL: 0`, `WARN: 0`)**.

---

## 1. Bilan Final des 4 Lots & Clôture

| Lot | Spécification | Périmètre livré & vérifié | Priorité | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot UX6-1** | `LOT-UX6-1-SPEC.md` | **Navigateur CEF façon Zen & Sessions fiables** — `NavigatorRail.svelte` (20 055 o, 0 mojibake, `<Icon name="trash" />`, mode compact 48 px, 4 Essentiels, onglets 1 ligne, onglet Favoris intégré, sessions 1-clic codées par couleur avec CRUD inline complet), `navigator-workspace.css` (100 % `tokens.css`, 0 `#`/0 `rgba`), suppression du masquage HWND sur menus rail, barre Studio-Web 2 états (`Capturer` → `Importer (N)` + `Détacher (2FA)` contextuel), 0 double sidebar, déduplication onglets Google, purge auto `session.json` protocole 10. | Critique | **Validé (Audit cloud OK)** |
| **Lot UX6-2** | `LOT-UX6-2-SPEC.md` | **SSOT `Montage ↔ Texte ↔ Audio ↔ Visuels` & Waveforms** — `passage_sync.rs` (dérivation déterministe `effective_passages` + `derive_visual_passages` + matérialisation automatique `materialize_derived_*` avant toute mutation sur `derived:*`), suivi/scroll live du script + purge mojibake `TextScriptTab`, mode « Miroir timeline » dans `Visuels`, suppression du faux badge rouge `92 erreur(s)`, repli initial unique `preparationInitializedKeys`, masquage des pistes vides fantômes (`studioTimelineStripLogic.ts`), et formes d'onde natives via `peak_profile` (`studio.audio.peaks` avec `durationUs`). | Critique | **Validé (Audit cloud OK)** |
| **Lot UX6-3** | `LOT-UX6-3-SPEC.md` | **Zéro faux état vide & Cohérence `Agents & Production`** — `AsyncView.svelte` synchrone via `$derived` (0 flash blanc, 0 warning `state_referenced_locally`) + préchargement silencieux Studio, squelettes `initialized` (`Veille & Radar`, `Visuels → Skills`, `Texte`), `build_studio_snapshot` dans `home.rs` + alerte Chaîne ↔ Projet 1-clic (`workspaceHub.activateChannel`) dans `HomeScreen.svelte`. | Haute | **Validé (Audit cloud OK)** |
| **Lot UX6-4** | `LOT-UX6-4-SPEC.md` | **Finitions visuelles Studio (`Audio`, `Texte`, `Visuels`)** — `PreviewHeaderBar` et `PreviewTransportBar` responsives sans troncature jusqu'à 260 px, contrôle segmenté 1 ligne `Edge TTS | Gemini TTS`, sortie de `Bibliothèque` en bouton icône barre haute, durées `MM:SS`, `preload="metadata"` sur `VoiceTakeBinPanel`, masquage `Rendus · 0`, et remplacement du panneau mort `Système créatif` par un vrai **Inspecteur de Passage** sans mentions HyperFrames/PixiJS. | Moyenne | **Validé (Audit cloud OK)** |
| **Clôture** | `FINAL-VERIFICATION-CHECKLIST.md` | **Revalidation Post-Audit (`2026-12-21 12:01:45`)** : 6/6 correctifs vérifiés + `Invoke-MaintenanceGate.ps1` **6/6 PASS (`FAIL: 0`, `WARN: 0`, 2 114 tests PASS, `dist/` reconstruit à `12:01:44`, `77 KB` entrée, binaire debug `78 982 KB`)**. | Obligatoire | **Clôturé (PASS 6/6)** |

---

## 2. Contrôle Final des Garde-fous & Plafonds PERF-3

- **7 périmètres protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `browser-runtime/**`, `scripts/bridge-watch.ps1`.
- **Modularité globale :** Rust > 200 Ko : `0` · UI v2 `src/` > 45 Ko : `0`.
- **Plafonds PERF-3 vérifiés sur disque :**
  - `StudioTimelineStrip.svelte` : **24 502 o** (< 24 576 o)
  - `AudioTimeline.svelte` : **13 402 o** (< 14 336 o)
  - `VisualsTimeline.svelte` : **12 943 o** (< 14 336 o)
  - `TimelineTracksArea.svelte` : **11 654 o** (< 12 288 o)
  - `TextAudioTimeline.svelte` : **11 958 o** (< 12 288 o)
  - `videoReviewStore.svelte.ts` : **26 738 o** (< 28 672 o)
- **Hygiène & Parité Agent-First :** `0` `#[allow(dead_code)]`, `0` `Command::new` brut, `0` mojibake, `0` `#hex`/`rgba(` dans `navigator-workspace.css` & `timeline-canvas-profiles.css`, mapping RPC complet dans `agent_registry` (`browser.session.delete`, `studio.audio.peaks`, `studio.visuals.sync_from_script`).
