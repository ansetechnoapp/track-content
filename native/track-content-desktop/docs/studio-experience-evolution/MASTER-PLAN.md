# Plan Directeur — Track Content Desktop : Expérience Studio CapCut-Grade & Supervision Agent (Lots X1 → X7)

Date : 2026-12-17  
Statut global : **Lots X1, X2, X3 & X4 VALIDÉS À 100 % & CLÔTURÉS (5/5 correctifs post-audit X4 vérifiés ligne par ligne · `sfx_pack.rs` `11 721 o` · `auto_captions.rs` `17 938 o` avec `end_us`, `y_percent = 84.0`, `MinimalBottom` explicite, priorité `Voiceover`, RAII `TempDirCleanup` et `chars().count()` · `copyright_audit.rs` `10 673 o` `4/4` PASS · `transcript_edit.rs` `14 323 o` avec Ripple complet `image_clips`/`text_clips`/`end_us` · `StudioCatalogBrowser.svelte` `12 788 o` · `StudioAudioCatalogPanel.svelte` `2 625 o` · `StudioCaptionsPanel.svelte` `10 367 o` · `pnpm check` 0 error / 0 warning · `cargo clippy -D warnings` 0 warning · 10 suites ciblées PASS dont `no_unprotected_commands` `7/7` · `Invoke-MaintenanceGate.ps1` PASS `FAIL: 0, WARN: 0` à `06:29:38` · 11 fichiers protégés intacts) · Lot X5 prêt pour cadrage (`LOT-X5-SPEC.md`)**  
Base de référence : `HEAD ac62cdaf` + Lots X1, X2, X3 & X4 validés.

---

## 1. Vision & 7 Décisions d'Architecture Fermes

L'analyse croisée du marché 2026 (CapCut Desktop + EditPilot, DaVinci Resolve 20/21, Descript Underlord, Dinoctor), de 19 captures de référence CapCut et de l'état réel du dépôt (1 168+ fichiers) fixe une ambition simple : **offrir à l'opérateur humain la fluidité tactile et la lisibilité immédiate de CapCut, tout en conservant le fossé concurrentiel Agent-First déterministe que CapCut ne possède pas.**

### Décisions verrouillées (non négociables sur X1 → X7)
1. **Un seul moteur de catalogue créatif (`StudioCatalog` Rust + `StudioCatalogBrowser.svelte`) :** arrêt définitif de la multiplication des `Tab*.svelte` dupliqués. Une seule grammaire visuelle CapCut (recherche, arbre catégories `Pour cette niche` / `Favoris ☆` / `Les tiens`, grille visuelle 3 colonnes, aperçu au survol, drag-and-drop) alimente à la fois l'humain et le petit agent (`editing-studio catalog search|favorite|apply`).
2. **Dock haut-gauche de `Montage vidéo` structuré sur la grammaire CapCut pro :** `Médias`, `Son`, `Texte`, `Légendes`, `Transitions`, `Effets`, `Filtres`, `Ajustement`, `Modèles & Worlds` (+ accès rapide conservé à `Séquences` et `Skills`), avec liens discrets vers les ateliers profonds (`Audio`, `Texte`, `Visuels`, `Motion & Vector`).
3. **Zéro bruit TikTok / zéro piège monétisation :** pas d'onglet `Avatar IA`, pas de catégories gadgets (`Selfie`, `B.Duck`, `Butterbear`), pas de ressources verrouillées sur un cloud tiers. Le pack créatif de base est 100 % local, libre de droits (CC0/procédural) et tracé.
4. **Mode « 4 quadrants plein cadre » par défaut dans `Montage vidéo` + Pilule flottante `Copilote / Décisions (N)` :** préserver un maximum de surface utile sur `1360×860` sans écraser la timeline ni l'aperçu.
5. **CEF 100 % paresseux + veille automatique (`CefIdleReaper`) :** zéro processus CEF lancé au démarrage si `Navigateur` / `HyperFrames` ne sont pas ouverts, et extinction automatique propre après inactivité.
6. **Convergence WYSIWYG WebGL 2 :** IR déclarative unique (`visual_fx_ir.v1`) partagée entre l'aperçu temps réel et l'export MP4 pour transitions, filtres/LUTs et styles texte.
7. **Une seule brique locale de segmentation sujet (`subject_mask` ONNX) :** mutualisée entre `Effets corporels` (`Dessin à la main`, `Scintillement du bord`, `Polaroid pop-out`), `Behind People`, détourage `Thumbnail Studio` et `Auto Reframe 16:9 → 9:16`.

---

## 2. Feuille de Route Ordonnée (7 Lots · 28 Tâches `T01` → `T28`)

| Lot | Nom du chantier | Tâches incluses | Statut |
| :--- | :--- | :--- | :--- |
| **Lot X1** | **Socle Perf, CEF Paresseux, Proxies & Modularité** | **T01** Délestage `studio.svelte.ts` (`44 995 o → 31 660 o`) · **T02** CEF 100 % paresseux + `CefIdleReaper` · **T03** Cache TS incrémental + `Capture-PerfBaseline.ps1` (ASCII pur) · **T04** Proxies FFmpeg 540p+AAC CLI/RPC/SSOT/UI | **Validé — 100 % clôturé (`LOT-X1-REPORT.md` §4)** |
| **Lot X2** | **Workspace 4 Quadrants & Timeline Tactile** | **T05** Pilule flottante `CopilotFloatingPill.svelte` + resizer `WorkPanel` PointerEvent · **T06** En-têtes pistes compacts `104 px` (`headW` dérivé) + virtualisation clips timeline · **T07** Hover-Scrub vidéo 60 fps (`MediaHoverScrubThumb.svelte`) + badge `Ajouté` & filtre `Non utilisés` · **T08** Bascule toolbar & accessibilité chronologies | **Validé — 100 % clôturé (`LOT-X2-REPORT.md` §4)** |
| **Lot X3** | **Dock Créatif Unifié (`StudioCatalog`) & Sous-Projets** | **T09** Moteur Rust `StudioCatalog` (`catalog.rs` `21 761 o` + `catalog_sources.rs` `14 745 o`, favoris SQLite, score `ChannelDna` `Pour cette niche`, parité CLI/RPC/SSOT/Schéma v1) · **T10** `StudioCatalogBrowser.svelte` (`12 788 o`, DnD natif, `initialCategory`, `onPreviewItem`) · **T11** Dock créatif pro `StudioMontageView.svelte` · **T12** Sous-projets composés réutilisables (`subprojects.rs`) · **T13** `Sous-projets` & `Générer IA` | **Validé — 100 % clôturé (`LOT-X3-REPORT.md` §4)** |
| **Lot X4** | **Son/SFX Local CC0, Légendes 2-Clics, Audit Droit d'Auteur & Édition Transcription** | **T14** Pack Local SFX Documentaire CC0 procédural WAV 48 kHz (`sfx_pack.rs` `11 721 o`, 14 SFX, domaine `audio_sfx` dans `StudioCatalog`, pré-écoute par carte `StudioAudioCatalogPanel.svelte` `2 625 o`) · **T15** Flux `Légendes automatiques` 2-clics (`auto_captions.rs` `17 938 o` sur `whisper-cli.exe` local via `system_command::background_command`, 4 styles bas d'écran `y_percent = 84.0`) · **T16** Audit `Droit d'auteur & Monétisation YouTube` (`copyright_audit.rs` `10 673 o`, `4/4` PASS) · **T17** Édition par transcription bidirectionnelle & coupe Ripple complète (`transcript_edit.rs` `14 323 o` + `StudioCaptionsPanel.svelte` `10 367 o`, 100 % CLI/RPC/SSOT/Schéma v1/garde-bail) | **Validé — 100 % clôturé (`LOT-X4-REPORT.md` §4 · 2026-12-17)** |
| **Lot X5** | **Convergence WebGL 2, Transitions, Filtres & Styles Texte** | **T18** IR `visual_fx_ir.v1` + pipeline WebGL 2 partagé aperçu/export · **T19** Onglet `Transitions` + glisser-déposer sur jonctions · **T20** Onglets `Filtres / LUTs` & `Ajustement` 1-clic · **T21** `Effets de texte` (`ART`) & `Modèles de texte` éditoriaux visuels | **Suivant — Prêt pour cadrage (`LOT-X5-SPEC.md`)** |
| **Lot X6** | **Segmentation Sujet ONNX & Auto Reframe Shorts** | **T22** Runtime ONNX `subject_mask` local + cache par clip · **T23** Effets conscients du sujet (`Dessin à la main`, `Polaroid`, `Behind People`, détourage `Thumbnail Studio`) · **T24** `Auto Reframe` intelligent 16:9 → 9:16 | Planifié |
| **Lot X7** | **Supervision Agent (Diff Timeline, IntelliSearch & Bulk UX)** | **T25** Diff Visuel Agent sur Timeline (`Garder / Annuler ce bloc`) · **T26** Recherche sémantique locale multi-projets (`IntelliSearch`) · **T27** `BulkActionBar` transversale + Undo 8 s · **T28** Tableau de bord rétention + Gate 6/6 finale & benchmark petit agent | Planifié |

---

## 3. Garde-fous Invariants (Applicables à Tous les Lots X1 → X7)

- **Budget de modularité strict :** `0` fichier Rust `> 204 800 o` (200 Ko), `0` fichier UI v2 `> 46 080 o` (45 Ko), `0 #[allow(dead_code)]`, `0 std::process::Command::new` non protégé (`tests/no_unprotected_commands.rs` 100 % PASS).
- **Design System & Accessibilité :** `100 %` variables `tokens.css` (clair + sombre, `0` nouvelle couleur hex UI), `0` erreur et `0` warning `svelte-check` (`pnpm check`).
- **Parité 100 % Agent-First :** toute nouvelle capacité métier expose CLI + JSON-RPC + Schéma JSON v1 + entrée `agent_registry` SSOT + tests hors-ligne.
- **Exécution locale pleine puissance :** utiliser les 8 cœurs logiques par défaut sur les builds/checks Cargo (en gardant `-- --test-threads=1` sur les tests partageant une base locale).
- **Porte Qualité Unifiée :** `Invoke-MaintenanceGate.ps1` à **PASS (`FAIL: 0, WARN: 0`)** à la clôture de chaque lot.
