# MASTER-PLAN — Programme UX6 : Navigateur Zen CEF, SSOT Studio, Zéro Faux Vide & Finitions Visuelles

- **Date :** 2026-12-21
- **Base vérifiée :** HEAD `76accdcb` (post-PERF-3, 2 098 tests PASS, chunk d'entrée UI v2 = 76,3 Ko)
- **Origine :** Audit complet de la session vidéo réelle `EP01 — ASML` (7 min 22 s) + audit du code source vivant + benchmark marché (Zen Browser, Descript, CapCut Desktop, DaVinci Resolve / Fairlight)
- **Nombre de lots :** **4 lots** (`UX6-1` → `UX6-4`) + **1 passe unique de vérification finale**

---

## 0. RÈGLE ABSOLUE D'EXÉCUTION — 100 % CODE-ONLY DU LOT 1 AU LOT 4

> **INTERDICTION FORMELLE** de lancer `cargo check`, `cargo clippy`, `cargo test`, `cargo build`, `pnpm check`, `pnpm build` ou `Invoke-MaintenanceGate.ps1` pendant ou entre les Lots `UX6-1`, `UX6-2`, `UX6-3` et `UX6-4`.

Le cycle d'exécution est strictement séquentiel en **2 phases** :
1. **Phase A — Écriture complète du code (Lots 1 → 4 d'affilée, 0 commande build/test) :**
   - Implémenter `LOT-UX6-1-SPEC.md` (code + tests unitaires) → passer directement au Lot 2.
   - Implémenter `LOT-UX6-2-SPEC.md` (code + tests unitaires) → passer directement au Lot 3.
   - Implémenter `LOT-UX6-3-SPEC.md` (code + tests unitaires) → passer directement au Lot 4.
   - Implémenter `LOT-UX6-4-SPEC.md` (code + tests unitaires) → passer à la Phase B.
2. **Phase B — Passe Unique de Vérification Globale (`FINAL-VERIFICATION-CHECKLIST.md`) :**
   - Une seule boucle diagnostic (`pnpm check` + `cargo check --workspace --bins --tests`) et corrections groupées.
   - Une seule exécution complète de `Invoke-MaintenanceGate.ps1` (**6/6 PASS, FAIL: 0, WARN: 0**).
   - Un seul build binaire final + rédaction du rapport consolidé `docs/studio-polish-ux6/UX6-FINAL-REPORT.md`.

---

## 1. Feuille de route des 4 Lots

| Lot | Spécification | Périmètre principal | Priorité | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot UX6-1** | `LOT-UX6-1-SPEC.md` | **Navigateur CEF façon Zen & Sessions fiables** — rail compactable 48 px, 4 Essentiels, onglets 1 ligne, sessions 1-clic codées par couleur en pied de rail (CRUD complet : créer+activer auto, renommer, supprimer, clic droit bloqué), suppression du masquage HWND sur menus rail, onglet `Favoris` intégré, barre Studio-Web minimaliste 2 états (`Capturer` → `Importer (N)` + `Détacher` rangé dans `…`/login 2FA), 0 double sidebar, 0 duplication 5 onglets Google, alignement `session.json` protocole 10. | Critique | Prêt (Code-Only) |
| **Lot UX6-2** | `LOT-UX6-2-SPEC.md` | **SSOT `Montage ↔ Texte ↔ Audio ↔ Visuels` & Waveforms** — dérivation automatique `effective_passages` depuis la piste `Script` (fin de `0 repère(s)` / `0 passage(s)`), timecode unifié + suivi/scroll live du script + purge mojibake `TextScriptTab`, mode « Miroir timeline (57) » dans `Visuels`, suppression du faux badge rouge `92 erreur(s)`, repli auto pistes préparation vides, masquage/tri des pistes vides fantômes dans `Montage`, et vraies formes d'onde via `peak_profile` Rust (`studio.audio.peaks`). | Critique | Prêt (Code-Only) |
| **Lot UX6-3** | `LOT-UX6-3-SPEC.md` | **Zéro faux état vide & Cohérence `Agents & Production`** — initialisation synchrone du cache dans `AsyncView.svelte` + préchargement des vues Studio (0 flash blanc `Chargement…`), drapeau `initialized` + squelettes calmes (`Veille & Radar`, `Visuels → Skills`, `Texte`), alerte d'alignement Chaîne ↔ Projet 1-clic et synthèse réelle de la composition active dans `Accueil agents`. | Haute | Prêt (Code-Only) |
| **Lot UX6-4** | `LOT-UX6-4-SPEC.md` | **Finitions visuelles Studio (`Audio`, `Texte`, `Visuels`)** — `PreviewHeaderBar` et `PreviewTransportBar` responsives sans troncature jusqu'à 260 px, sélecteur segmenté 1 ligne dans `Audio → Voix`, sortie de `Bibliothèque` en bouton d'action barre haute, nettoyage libellés/durées (`MM:SS`, suppression `-5 gratuit / mois`, vraie durée prises vocales, masquage `Rendus · 0`), remplacement du panneau mort `Système créatif` par un vrai **Inspecteur de Passage** sans mentions legacy HyperFrames/PixiJS. | Moyenne | Prêt (Code-Only) |
| **Clôture** | `FINAL-VERIFICATION-CHECKLIST.md` | Diagnostic groupé, `Invoke-MaintenanceGate.ps1` 6/6 PASS, build binaire final & `UX6-FINAL-REPORT.md`. | Obligatoire | En attente Lots 1–4 |

---

## 2. Garde-fous Invariants (Applicables aux 4 Lots)

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage/mod.rs`
- `native/track-content-desktop/browser-runtime/**` (zéro recompilation CEF)
- `scripts/bridge-watch.ps1`

### Plafonds de modularité stricts (vérifiés par Gate 2 & `parity_contract_tests.rs`)
- **0 fichier Rust > 200 Ko** (`204 800` octets). Attention : `src/editing_studio/text_audio.rs` pèse déjà 169,8 Ko → isoler la dérivation de passages dans un nouveau module `src/editing_studio/passage_sync.rs`.
- **0 fichier UI v2 > 45 Ko** (`46 080` octets).
- **Plafonds PERF-3 bloquants (`parity_contract_tests.rs::perf3_canvas_timelines_and_video_review_budgets`) :**
  - `StudioTimelineStrip.svelte` **< 24 576 o** (actuellement 24 502 o → **NE PAS alourdir** ; placer la logique dans `studioTimelineStripLogic.ts`)
  - `TimelineTracksArea.svelte` **< 12 288 o**
  - `AudioTimeline.svelte` **< 14 336 o** (actuellement 13 402 o → placer le fetch `peak_profile` dans `audioWaveformFast.ts`)
  - `VisualsTimeline.svelte` **< 14 336 o** (actuellement 12 928 o → placer les helpers dans `visualsTimelineHelpers.ts`)
  - `TextAudioTimeline.svelte` **< 12 288 o**
  - `videoReviewStore.svelte.ts` **< 28 672 o**
- **`timeline-canvas-profiles.css`** : ne doit contenir **aucun `#` ni `rgba(`** (100 % variables `tokens.css`).

### Hygiène & Parité Agent-First
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new` brut** (`no_unprotected_commands` PASS).
- **100 % variables `tokens.css`** sur toutes les règles CSS ajoutées/modifiées (compatibilité native thèmes Clair et Sombre).
- **0 mojibake UTF-8** dans les sources Rust, Svelte et TS.
- **Contrat `agent_full_coverage_contract` :** toute nouvelle méthode RPC ajoutée dans `src/ui_bridge/` (`browser.session.delete`, `studio.audio.peaks`, `studio.visuals.sync_from_script`) doit être couverte proprement dans `src/agent_registry/` (ou dans la catégorie UI-only existante si purement éphémère) afin que `agent_full_coverage_contract` reste 100 % PASS.
