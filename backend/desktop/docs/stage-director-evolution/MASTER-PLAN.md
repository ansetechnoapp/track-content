# Plan Directeur — Stage Director & Mode Plateau (Mise en Scène Cinématique 2.5D Agent-First)

Date : 2026-12-10  
Statut global : **CLÔTURÉ — 4/4 LOTS 100 % VALIDÉS (D1–D4) · Porte Qualité Finale 6/6 PASS (`FAIL: 0, WARN: 0`) · 1 354 tests binaires + 7 tests `no_unprotected_commands` PASS · 0 warning Clippy · 0 erreur UI v2 (`dist/index.html` = 1 708,8 Ko)**  
Socle de départ : Plan Directeur Agent Control Evolution clôturé (`docs/agent-control-evolution/MASTER-PLAN.md`, 4/4 lots C1–C4 validés, Porte Qualité 6/6 PASS `FAIL: 0, WARN: 0`)  
Objectif produit : **Doter Track Content Desktop d'une couche de mise en scène sémantique ultra-rapide (« Mode Plateau ») au-dessus de son moteur Rust + HyperFrames WebGL 2 + Agent-First**, réunissant :
1. **La vitesse de mise en scène d'un plateau 3D** (typage sémantique `Personnage / Objet / Décor / Titre`, profondeur Z *Loin ↔ Près*, autofocus optique `Focus On`, texte `Derrière les personnages`, actions déclaratives en barres redimensionnables, mode `● REC` caméra avec **1 courbe globale unifiée**, ambiances *Worlds*, lumières dynamiques, Micro-Rig personnage Puppet 2D et Studio Miniature YouTube 1280×720).
2. **La précision chirurgicale After Effects × Illustrator** (bascule instantanée **Plateau ↔ Pro** sur la même `Composition` SSOT sans jamais dupliquer de vue dans la Sidebar, et passerelle 1-clic depuis `Montage vidéo`).
3. **Le pilotage Agent-First déterministe** (toute capacité exposée en Rust, CLI `editing-studio stage *` & `editing-studio frame-review thumbnail-export`, JSON-RPC `studio.stage.*` & `studio.frame_review.thumbnail_export`, commande atomique `compose-shot`, schémas JSON v1 et registre SSOT `agent_registry`).

---

## 1. Décisions d'Architecture & UX/UI Non Négociables (Toutes Respectées)

1. **Zéro 11e vue dans la Sidebar :** la navigation principale du Studio conserve exactement ses **10 vues regroupées en 4 phases** (*Préparer · Monter & Animer · Contrôler · Nettoyer*). Le **Mode Plateau** vit à l'intérieur de **`Motion & Vector`** (`StudioMotionWorkspace.svelte`) via **`[ Plateau | Pro ]`** (`MotionCanvasRibbon.svelte`), et le **Studio Miniature 1280×720** vit en sous-mode intégré de **`Frame sélectionnée`** (`StudioFrameReviewView.svelte`).
2. **Épure cognitive en Mode Plateau :**
   - En mode **Plateau**, le rail vertical Illustrator (`MotionToolRail`), la Dope Sheet technique et les poignées mathématiques X/Y séparées sont masqués.
   - L'écran s'organise selon le flux mental naturel d'un réalisateur :
     - **Gauche (248 px) — Distribution (`MotionStageCastPanel`) :** sélecteur d'Ambiance (*World*) + éléments groupés par rôle (`Personnages`, `Objets`, `Décors`, `Textes`, `Lumières`), changement de rôle en 1 clic, détection de flottement au-dessus du sol (`⚠ Poser`).
     - **Centre — Canevas Interactif (`StudioPreviewStage` + `MotionStageAtmosphereOverlay` + `MotionStageRigOverlay`) :** badge actif `Focus`, indicateur rouge discret quand `● REC Caméra` est armé, rendu temps réel de la profondeur Z, du flou optique DoF, du texte derrière les personnages, de l'ambiance *World*, des poignées lumineuses draggables à 60 fps et des 3 repères Puppet (*Tête / Épaules / Bassin*).
     - **Droite (304 px) — Inspecteur Contextuel (`MotionStageInspector`) :** Caméra & Focus optique + courbe globale unique, Ambiance (*World*), Lumière sélectionnée ou Élément sélectionné (Profondeur Z *Loin ↔ Près*, `Derrière les personnages`, carte **Puppet** pour les personnages, Actions rapides).
     - **Bas — Timeline d'Actions en barres (`MotionActionBarsTimeline`) :** barre dédiée **Caméra** + pistes **Lumières** + barres horizontales glissables/étirables (*Montée*, *Glissement*, *Zoom subtil*, *Inclinaison tête*, *Respiration*, *Hochement*, *Avancée*).
3. **Bascule 1-clic vers le mode `Pro` et depuis `Montage vidéo` :** `Pro` redonne immédiatement accès à la Plume Bézier, VTracer, Masques, Dope Sheet, Graph Editor et Audio-Réactivité sur la **même `Composition`** ; `Mettre en scène (Plateau)` depuis `Montage vidéo` ouvre la sélection directement en Mode Plateau.
4. **Thèmes Clair & Sombre :** 100 % des styles CSS utilisent exclusivement les variables de `resources/ui-v2/src/styles/tokens.css` (zéro couleur codée en dur).

---

## 2. Bilan Final des 4 Lots Clôturés (4/4 Validés)

| Lot | Nom | Périmètre & Livrables clés | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot D1** | **Socle Sémantique Rust, Actions en Barres, Caméra/Focus Unifiés & Mode Plateau** | `stage_director.rs`, `studio_stage_ops.rs`, CLI `editing-studio stage *`, schéma `stage-director-patch.v1`, `catalog_cli_stage.rs` (avec `ui_rpc_equivalents`), basculeur **`Plateau \| Pro`**, `MotionStageCastPanel`, `MotionStageInspector`, `MotionActionBarsTimeline`, `motionStageHelpers.ts`, aperçu live Z/DoF/Actions dans `StudioPreviewStage.svelte`. | `LOT-D1-REPORT.md` | **100 % Validé (Audit + 4/4 micro-finitions OK)** |
| **Lot D2** | **Catalogue d'Ambiances (« Worlds ») & Lumières Dynamiques** | `src/editing_studio/stage_worlds.rs` (8 *Worlds* procéduraux hors-ligne + `StageLight`), 4 RPC/CLI `world_*`/`light_*` unifiés (`apply_light_upsert_value`), 10 commandes `agent_registry`, 3e onglet `Ambiances (Worlds) · 8` (`MotionWorldsView.svelte`), `MotionStageAtmosphereOverlay.svelte` (`backdrop` / `lights` / `handles`), pistes Lumières et parité 3-moteurs. | `LOT-D2-REPORT.md` | **100 % Validé (Audit cloud OK · 6/6 correctifs vérifiés · 1 343 tests PASS)** |
| **Lot D3** | **Micro-Rig Personnage (Puppet 2D), `compose-shot` & Passerelle Montage** | `stage_puppet.rs` (`CharacterBodyRig`, `rig_auto_fit`, 4 actions Puppet `head_tilt`/`breathing`/`subtle_nod`/`lean_in`), `studio_stage_compose.rs` (transaction atomique `editing-studio stage compose-shot [--dry-run]` avec upsert caméra par frame + `stage-compose-shot.v1.schema.json`), 13 commandes `agent_registry`, `MotionStageRigOverlay.svelte` (coordonnées locales + capture propre, **0 octet ajouté à `StudioPreviewStage.svelte`**), carte Puppet et passerelle 1-clic `Montage vidéo → Plateau`. | `LOT-D3-REPORT.md` | **100 % Validé (Audit cloud + 3/3 correctifs vérifiés · 1 350 tests PASS · `StudioPreviewStage.svelte` intact à 44 599 o)** |
| **Lot D4** | **Studio Miniature 1280×720 (`Frame sélectionnée`) & Clôture Qualité 6/6** | `src/editing_studio/thumbnail_composer.rs` (export déterministe 1280×720 PNG/JPG sans nouvelle dépendance Cargo + `--dry-run` + 4 tests), RPC `studio.frame_review.thumbnail_export`, CLI `editing-studio frame-review thumbnail-export`, schéma `frame-review-thumbnail-export.v1`, entrée `cli.editing_studio.frame_review.thumbnail_export` (`agent_registry`), `FrameReviewThumbnailComposer.svelte` + `thumbnailComposerHelpers.ts` intégrés dans `StudioFrameReviewView.svelte`, et porte finale `Invoke-MaintenanceGate.ps1` **6/6 PASS (`FAIL: 0, WARN: 0`)**. | `LOT-D4-REPORT.md` | **100 % Validé & Clôturé (1 354 tests + 7 `no_unprotected_commands` PASS · Porte 6/6 PASS)** |

---

## 3. Vérification Finale des Garde-fous Techniques (Clôture 2026-12-10)

1. **Fichiers strictement protégés restés intacts :** `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `src/editing_studio/composition.rs`, et `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` (44 599 o).
2. **Plafonds de modularité vérifiés par `Invoke-MaintenanceGate.ps1` :**
   - **0 fichier UI v2 > 45 Ko** (`46 080` octets) ; `StudioFrameReviewView.svelte` = `35 166` o (< 38 000 o) ; `FrameReviewThumbnailComposer.svelte` = `17 129` o (< 18 432 o).
   - **0 fichier Rust > 200 Ko** (`204 800` octets) ; `src/agent_cli.rs` = `65 926` o (< 69 632 o).
3. **Zéro code mort & zéro mojibake :** 0 `#[allow(dead_code)]` ajouté, 0 warning `cargo clippy -- -D warnings`, 0 erreur `pnpm check`, `dist/index.html` = `1 708,8 Ko`.
4. **Porte Qualité Unifiée (`docs/maintenance-gate-report.md` du `2026-12-10 17:44:10`) :** **6/6 PASS (`FAIL: 0, WARN: 0`)**.
