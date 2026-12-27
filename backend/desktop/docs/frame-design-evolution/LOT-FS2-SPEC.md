# LOT-FS2-SPEC — UI « Frame & Design » : Conservation 100 % des 4 Modes Existants + 5ᵉ Mode « Atelier Instant `t` » (API Gemini Gratuite + Google Flow CEF + Pur Rust) (Vague Code-Only 2)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-19 (Révision v3 — **0 € · Zéro IA Locale · API Gemini Free Vision + Google Flow CEF**)  
**Plan parent :** `native/track-content-desktop/docs/frame-design-evolution/MASTER-PLAN.md`  
**Règle d'exécution (Vague Code-Only) :** Ne lancer **aucune** commande `cargo` ni `pnpm` à la fin de FS2. Enchaîner directement sur `LOT-FS3-SPEC.md`.

---

## 0. Inventaire Exact des Fichiers (Vague 2 — FS2)

### Nouveaux fichiers UI v2 à créer (7 — tous < 22 Ko, 100 % `tokens.css`)
1. `native/track-content-desktop/resources/ui-v2/src/lib/frameDesignStore.svelte.ts` *(< 16 Ko — store Svelte 5 dédié aux documents `Frame & Design`, 0 ajout dans `studio.svelte.ts` ou `state.svelte.ts`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-design/frameDesignHelpers.ts` *(< 12 Ko — projections parallaxe 2.5D alignées Rust, guides magnétiques, poignées boîte englobante, outils pinceau masque base64, presets caméra)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-design/FrameDesignStudioWorkspace.svelte` *(< 16 Ko — coque 3 colonnes + barre d'outils supérieure de l'Atelier Instant `t`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-design/FrameDesignLayersPanel.svelte` *(< 14 Ko — arbre de calques réordonnable, Z-depth `-1..+1`, rôle sémantique, opacité, mode de fusion, masque d'écrêtage, verrou/œil, + boutons rapide Importer calques Flow/PNG / Texte / Forme / Flèche)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-design/FrameDesignCanvasStage.svelte` *(< 21 Ko — canevas interactif plein cadre : sélection/déplacement/échelle/rotation avec guides magnétiques, création directe Texte / Formes / Flèches / Plume Bézier, **Baguette Magique Chroma (Pur Rust)**, **Gomme Magique (pinceau-masque → effacement pur Rust)**, et **Mode Aperçu Parallaxe 3D à la souris** avec cadre de sécurité overscan)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-design/FrameDesignInspectorPanel.svelte` *(< 18 Ko — sélecteur de stratégie **0 € · Zéro IA Locale** (`API Gemini Free Vision + Flow CEF`, `Google Flow CEF (Nano Banana 3 gratuit)`, `Pur Rust Rapide`, et option verrouillée `API Gemini Image (Tier payant)`), boutons 1-clic **`Analyser (Gemini Free)`**, **`Ouvrir Google Flow (CEF)`** & **`Importer calques PNG`**, réglages par calque, ancrages sémantiques `Derrière le sujet`, contrôle Grille 3 vues, et boutons **`Matérialiser 2.5D`** & **`Envoyer au Studio Miniature`**)*
7. `native/track-content-desktop/resources/ui-v2/src/styles/frame-design.css` *(< 14 Ko — 100 % variables `tokens.css`, 0 hex/rgba en dur, thèmes Sombre & Clair)*

### Fichiers existants à modifier (5 — modifications chirurgicales)
1. `native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` *(ligne 20 uniquement : renommer `label: 'Frame sélectionnée'` → `label: 'Frame & Design'` et `detail: 'Atelier t · retouche · miniatures'`, garder `id: 'frame_review'` inchangé)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/frameReviewStore.svelte.ts` *(ajouter `designMode = $state(false)` et helper `openDesignMode()` sans altérer aucun champ/méthode existant)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte` *(**correctif bug latent** : accepter la prop optionnelle `sourceLocalPath?: string | null` et l'utiliser à la place du cast cassé `frameReview.selectedFrame?.path` pour préserver à 100 % le bouton de détourage existant du Studio Miniature)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte` *(garder strictement **< 38 500 o** :
   - Préserver à 100 % les 3 onglets de droite (`Images de la timeline`, `Planche de conception`, `Captures vidéo du projet`), la visionneuse zoomable, les commentaires/ancrages, l'approbation plein écran, les marqueurs, la timeline du bas et le mode `Miniature 1280×720`.
   - Passer `sourceLocalPath={activeThumbnailSource.localPath}` à `<FrameReviewThumbnailComposer />`.
   - Ajouter dans `.preview-toolbar` un bouton compact **`Atelier Instant t`** (`class:primary={frameReview.designMode}`) qui ouvre `<FrameDesignStudioWorkspace />`.
   - Ajouter sur les 3 onglets existants une action discrète **`Retoucher dans l'Atelier`** ouvrant directement la frame sélectionnée dans l'Atelier Instant `t`.)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` *(ajouter 1 bouton compact **`Instant t → Design`** qui met la lecture en pause si active, appelle `frameDesign.openAtTimecode(projectId, compId, studio.playheadUs / 1_000_000)`, bascule `frameReview.designMode = true` et ouvre `app.openStudioView('frame_review')` — 0 octet ajouté dans `StudioPreviewStage.svelte` protégé !)*

---

## 1. Expérience Utilisateur de l'Atelier Instant `t` (0 € · Zéro IA Locale)

- **Barre d'outils supérieure :** pill `t = MM:SS.d`, sélecteur des documents du projet, **`Capturer instant t courant`**, outils directs (`V` Sélection, `W` Baguette Chroma, `E` Gomme Magique, `T` Texte, `R/O/A/P` Formes/Flèche/Plume), bascule **`Aperçu Parallaxe 3D (Souris)`**, badge moteur **`0 € · Gemini Free + Flow CEF`** (ou `0 € · Pur Rust + Flow CEF`), **`Grille 3 vues`**, **`Miniature 1280×720`**, **`Matérialiser 2.5D`**, **`Retour révision`**.
- **Flux parallèle Google Flow CEF intégré :** bouton **`Ouvrir Google Flow (CEF)`** qui copie les prompts générés dans le presse-papiers et bascule sur `app.openScreen('browser')` vers le navigateur CEF intégré, puis bouton **`Importer calques PNG`** (`studio.frame_studio.import_layers`) pour charger en 1 clic le *clean plate* + les calques RGBA téléchargés.
- **Règles Svelte 5 :** 0 `{@html}` non contrôlé, 0 warning `a11y`, 100 % `tokens.css` (Sombre & Clair), synchro WebSocket `studio.frame_studio.updated` en temps réel.
