# Plan Directeur — Track Content Desktop : Expérience Studio CapCut-Grade & Supervision Agent (Lots X1 → X7)

Date : 2026-12-17  
Statut global : **PROGRAMME TERMINÉ & VALIDÉ À 100 % — 7/7 LOTS CLÔTURÉS (29/29 TÂCHES `T01 → T29`) · Porte Qualité Unifiée `Invoke-MaintenanceGate.ps1` COMPLÈTE 6/6 `PASS` (`2026-12-17 14:38:23`, `FAIL: 0`, `WARN: 0`, `5. Cargo Test` : `1 633 + 1 633 + 7 passed; 0 failed`, `0` warning Clippy, `0` erreur/warning `svelte-check`, `97` assets UI v2, `0` Rust `> 200 Ko`, `0` UI v2 `> 45 Ko`, 11 fichiers protégés intacts, verrous QG1 intacts, contrat CI `zero_isolated_tools_contract` actif)**  
Base de référence : `HEAD c253ec1b` + Lots X5, X6 & X7 validés prêts à commiter.

---

## 1. Vision & 8 Décisions d'Architecture Fermes (Toutes Vérifiées en Clôture)

L'analyse croisée du marché 2026 (CapCut Desktop + EditPilot, DaVinci Resolve 20/21, Descript Underlord, Dinoctor), de 19 captures de référence CapCut et de l'état réel du dépôt a abouti à un environnement unifié : **la fluidité tactile et la lisibilité immédiate de CapCut pour l'opérateur humain, couplées à une architecture Rust déterministe, auto-découvrable et vérifiée qui pilote aussi bien le montage vidéo que la gestion complète d'une ou plusieurs chaînes.**

### Décisions verrouillées et vérifiées (X1 → X7)
1. **Un seul moteur de catalogue créatif (`StudioCatalog` Rust + `StudioCatalogBrowser.svelte`) :** une seule grammaire visuelle CapCut (recherche, arbre catégories `Pour cette niche` / `Favoris ☆` / `Les tiens`, grille visuelle 3 colonnes, aperçu au survol, drag-and-drop) alimentant l'humain et le petit agent (`editing-studio catalog search|favorite|apply`).
2. **Dock haut-gauche de `Montage vidéo` structuré sur la grammaire CapCut pro :** `Médias`, `Son`, `Texte`, `Légendes`, `Transitions`, `Effets`, `Filtres`, `Ajustement`, `Modèles & Worlds` (+ accès rapide à `Séquences` et `Skills`), avec liens discrets vers les ateliers profonds (`Audio`, `Texte`, `Visuels`, `Motion & Vector`).
3. **Zéro bruit TikTok / zéro piège monétisation :** pack créatif de base 100 % local, libre de droits (CC0/procédural), tracé et auditable (`copyright_audit.rs` + `retention_audit.rs`).
4. **Mode « 4 quadrants plein cadre » par défaut dans `Montage vidéo` + Pilule flottante `Copilote / Décisions (N)` :** surface utile maximale sans écraser la timeline ni l'aperçu.
5. **CEF 100 % paresseux + veille automatique (`CefIdleReaper`) :** zéro processus CEF lancé au démarrage si `Navigateur` / `HyperFrames` ne sont pas ouverts, et extinction automatique après inactivité.
6. **Convergence WYSIWYG WebGL 2 :** IR déclarative unique (`visual_fx_ir.v1`) partagée entre l'aperçu temps réel et l'export MP4 pour transitions, filtres/LUTs et styles texte.
7. **Une seule brique locale de segmentation sujet (`subject_mask` ONNX) :** mutualisée entre `Effets corporels` (`Dessin à la main`, `Scintillement du bord`, `Polaroid pop-out`), `Behind People`, détourage `Thumbnail Studio` et `Auto Reframe 16:9 → 9:16`.
8. **Zéro outil ou dépendance isolé invisible des agents (Règle « Tout dans le Registre SSOT ») :** chaque capacité métier est encapsulée derrière une commande Rust déterministe enregistrée dans `agent_registry` SSOT (`agent search`, `agent suggest` avec `typical_next`, `agent capabilities`, schémas JSON v1 stricts, `workspace_leases/guard.rs`), inventoriée dans `docs/agent-first/ZERO-ISOLATED-TOOLS-AUDIT.md` (`194` scripts `tools/` + `14` `agent-control/`, `orphans_remaining: 0`) et verrouillée en CI par `zero_isolated_tools_contract` (`tool_governance.rs`).

---

## 2. Feuille de Route Clôturée (7/7 Lots · 29/29 Tâches `T01` → `T29`)

| Lot | Nom du chantier | Tâches incluses | Statut |
| :--- | :--- | :--- | :--- |
| **Lot X1** | **Socle Perf, CEF Paresseux, Proxies & Modularité** | **T01** Délestage `studio.svelte.ts` (`44 995 o → 31 660 o`) · **T02** CEF 100 % paresseux + `CefIdleReaper` · **T03** Cache TS incrémental + `Capture-PerfBaseline.ps1` (ASCII pur) · **T04** Proxies FFmpeg 540p+AAC CLI/RPC/SSOT/UI | **Validé — 100 % clôturé (`LOT-X1-REPORT.md` §4)** |
| **Lot X2** | **Workspace 4 Quadrants & Timeline Tactile** | **T05** Pilule flottante `CopilotFloatingPill.svelte` + resizer `WorkPanel` PointerEvent · **T06** En-têtes pistes compacts `104 px` (`headW` dérivé) + virtualisation clips timeline · **T07** Hover-Scrub vidéo 60 fps (`MediaHoverScrubThumb.svelte`) + badge `Ajouté` & filtre `Non utilisés` · **T08** Bascule toolbar & accessibilité chronologies | **Validé — 100 % clôturé (`LOT-X2-REPORT.md` §4)** |
| **Lot X3** | **Dock Créatif Unifié (`StudioCatalog`) & Sous-Projets** | **T09** Moteur Rust `StudioCatalog` (favoris SQLite, score `ChannelDna` `Pour cette niche`, parité CLI/RPC/SSOT/Schéma v1) · **T10** `StudioCatalogBrowser.svelte` · **T11** Dock créatif pro `StudioMontageView.svelte` · **T12** Sous-projets composés réutilisables (`subprojects.rs`) · **T13** `Sous-projets` & `Générer IA` | **Validé — 100 % clôturé (`LOT-X3-REPORT.md` §4)** |
| **Lot X4** | **Son/SFX Local CC0, Légendes 2-Clics, Audit Droit d'Auteur & Édition Transcription** | **T14** Pack Local SFX Documentaire CC0 WAV 48 kHz (`sfx_pack.rs`, 14 SFX, pré-écoute par carte) · **T15** Légendes automatiques 2-clics (`auto_captions.rs` sur `whisper-cli.exe` local) · **T16** Audit Droit d'auteur YouTube (`copyright_audit.rs`) · **T17** Édition par transcription bidirectionnelle & Ripple complet (`transcript_edit.rs`) | **Validé — 100 % clôturé (`LOT-X4-REPORT.md` §4)** |
| **Lot X5** | **Convergence WebGL 2, Transitions, Filtres/LUTs & Styles Texte (`ART`)** | **T18** IR `visual_fx_ir.v1` (`visual_fx_ir.rs` `25 930 o`) + WebGL 2 (`visualFxWebgl2.ts` `12 494 o`) + parité export `composition-renderer.js` · **T19** 8 Transitions sur jonctions + DnD `x-tc-transition` · **T20** 8 LUTs + Calques d'ajustement (`StudioAdjustmentPanel.svelte` `7 383 o`) + DnD `x-tc-grade` · **T21** 10 Styles texte `ART` & 6 Modèles éditoriaux (`text_art_presets.rs` `14 586 o`) | **Validé — 100 % clôturé (`LOT-X5-REPORT.md` §5)** |
| **Lot X6** | **Segmentation Sujet ONNX Intégrée, Effets Sujet & Auto Reframe Shorts (`9:16`)** | **T22** Moteur unifié `subject_mask.rs` (`15 396 o`) + worker interne `tools/subject-mask-onnx.py` (`5 648 o`) sur le runtime Python/ONNX 1.31.1 déjà packagé (0 nouvelle dépendance) + cache projet `media/subject_masks` · **T23** 3 Effets sujet dans `StudioCatalog`, `Behind People` 1-clic & détourage réel `Thumbnail Studio` (`thumbnail_composer.rs` `5/5`) · **T24** `Auto Reframe` 16:9 → 9:16 non destructif (`auto_reframe.rs` `10 583 o`, parité CLI=RPC, `agent_registry` `26/26`) | **Validé — 100 % clôturé (`LOT-X6-REPORT.md` §5)** |
| **Lot X7** | **Supervision Agent, Audit Global « Zéro Outil Isolé » & Clôture Finale** | **Étape 0** 2 micro-durcissements X6 (`subject_fx.rs` + `thumbnailComposerHelpers.ts` / `FrameReviewThumbnailComposer.svelte`) · **T25** Diff Visuel Agent sur Timeline (`timeline_diff.rs` + `snapshots.rs` + `StudioAgentDiffBar.svelte`) · **T26** `IntelliSearch` multi-projets (`intelli_search.rs` + `CommandPaletteModal.svelte`) · **T27** `BulkActionBar.svelte` + checkboxes & Undo 8 s (`ProjectsScreen` `11 970 o` + `TabMedia` `30 178 o`) · **T28** Tableau de bord rétention (`retention_audit.rs` + `StudioRetentionDashboardCard.svelte` + benchmark petit agent) · **T29** **Audit exhaustif « Zéro Outil Isolé »** (`ZERO-ISOLATED-TOOLS-AUDIT.md` + `tool_governance.rs` + contrat CI `zero_isolated_tools_contract` `28/28`) + Porte Qualité 6/6 complète (`1 633 + 1 633 + 7 passed; 0 failed`) | **Validé — 100 % clôturé (`LOT-X7-REPORT.md` §5 · 2026-12-17)** |

---

## 3. Garde-fous Invariants Vérifiés en Clôture Finale (`2026-12-17 14:38:23`)

- **Porte Qualité Unifiée (`Invoke-MaintenanceGate.ps1` sans `-SkipTests`, 8 cœurs logiques) :** **6/6 `PASS`** (`FAIL: 0`, `WARN: 0`, durée `919,7 s`).
- **Tests Rust complets :** `1 633 passed; 0 failed` (lib) · `1 633 passed; 0 failed` (bin) · `7 passed; 0 failed` (`no_unprotected_commands`).
- **Budget de modularité strict :** `0` fichier Rust `> 200 Ko` (`15` entre 100 et 200 Ko), `0` fichier UI v2 `> 45 Ko`, `0 #[allow(dead_code)]`, `0` warning Clippy (`-D warnings`), `0` erreur/warning `svelte-check`, `97` assets UI v2 (`2 204,5 Ko`).
- **11 fichiers protégés strictement intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Verrous QG1 intacts :** `src/niche_forge/compiler.rs` et `src/active_planner/verifier.rs` non modifiés.
