# LOT-0-SPEC — Réparation Critique de la Boucle de Revue Frame & Design

- **Plan parent :** `backend/desktop/docs/storyboard-evolution/MASTER-PLAN.md`
- **Objectif :** Lever le cul-de-sac bloquant constaté dans `src/editing_studio/design.rs` (où `accept_correction` et `request_rework` sont restés derrière `#[cfg(test)]`), éliminer les boutons muets dans `frameReviewStore.svelte.ts`, rendre les repères ancrés visibles et exacts par rapport à l'image zoomée, et corriger le recadrage forcé 16:9 des vignettes.

## 1. Backend Rust (`backend/desktop/src/editing_studio/design.rs` + `ui_bridge/studio_frame_review.rs` + `studio_dispatch.rs`)

1. **`src/editing_studio/design.rs` :**
   - Retirer `#[cfg(test)]` devant `pub fn accept_correction(&mut self, project_id: &str, comment_id: &str)` et `pub fn request_rework(&mut self, project_id: &str, comment_id: &str, body: &str)`.
   - Ajouter `pub fn reopen_comment(&mut self, project_id: &str, comment_id: &str) -> Result<DesignComment, String>` :
     - Pour un commentaire `status == 'resolved'`, le repasse en `'open'` (si `kind == 'note'`) ou `'pending'` (si `kind IN ('correct','redo')`), met à jour `updated_at_ms`, incrémente `board_revision` si correction, et journalise l'événement `design.comment.reopened`.
   - Ajouter `pub fn dismiss_comment(&mut self, project_id: &str, comment_id: &str) -> Result<DesignComment, String>` :
     - Permet à l'utilisateur de retirer une remarque/correction ouverte (`status` passe à `'dismissed'`), débloque ainsi `approve_board` si la remarque n'a plus lieu d'être, et journalise `design.comment.dismissed`.
   - Ajouter un test d'intégration dans `design.rs` vérifiant le cycle complet hors `#[cfg(test)]` : `publish_comment(correct)` → `submit_correction` → `request_rework` → `submit_correction` → `accept_correction` → `approve_board` = `Ok`, ainsi que `publish_comment(redo)` → `dismiss_comment` → `approve_board` = `Ok`.
2. **`src/ui_bridge/studio_frame_review.rs` & `src/ui_bridge/handlers/studio_dispatch.rs` :**
   - Exposer les 4 nouvelles méthodes RPC :
     - `studio.design.accept_correction`
     - `studio.design.request_rework`
     - `studio.design.reopen_comment`
     - `studio.design.dismiss_comment`
   - Mettre à jour `handle_design_resolve_comment` : si `params["resolved"] == Some(false)`, appeler `store.reopen_comment(project_id, &comment_id)` ; sinon appeler `store.resolve_comment(project_id, &comment_id)`.
   - Mettre à jour `backend/desktop/schemas/ui-rpc-methods.v1.json` pour référencer ces 4 RPC.

## 2. Frontend UI v2 (`frameReviewTypes.ts`, `frameReviewStore.svelte.ts`, `FrameReviewAnchorOverlay.svelte`, `FrameReviewCommentsSection.svelte`, `StudioFrameReviewView.svelte`)

1. **`frameReviewStore.svelte.ts` (livré dans le bundle) :**
   - Encapsuler `saveDraft`, `publishComment`, `resolveComment`, `acceptCorrection`, `requestRework`, `reopenComment`, `dismissComment`, `approveBoard` dans `try/catch` avec affichage explicite dans `this.error` ET `app.notify('error', msg)` (zéro bouton muet).
2. **`FrameReviewAnchorOverlay.svelte` (livré dans le bundle) :**
   - Calcule le rectangle réel rendu par l'image (`object-fit: contain`) à l'intérieur du conteneur en tenant compte de `naturalWidth / naturalHeight` et de `zoom`, afin que les clics `point` et `region` soient normalisés sur l'image réelle (0..1) et dessinés visiblement (pastilles numérotées ①② et cadres rectangulaires) par-dessus l'image.
3. **`FrameReviewCommentsSection.svelte` (livré dans le bundle) :**
   - Affiche le statut réel (`À corriger`, `En cours`, `À vérifier`, `Résolue`, `Retirée`), les boutons contextuels **`Accepter`** et **`Reprendre`** (avec champ de précision) quand `status === 'to_verify'`, **`Résoudre` / `Rouvrir`**, et **`Retirer`**.
   - Affiche explicitement `board.block_reason` en info-bulle / bandeau près de « Valider la planche » quand `!board.can_approve`.
4. **`StudioFrameReviewView.svelte` (câblage chirurgical par l'agent local, garder `< 44 000 o`) :**
   - Remplacer les fonctions locales `setPoint`/`startRegion`/`finishRegion` et le bloc `.comments-layout` inline par `<FrameReviewAnchorOverlay />` et `<FrameReviewCommentsSection />`.
   - Passer `object-fit: contain; background: var(--bg-canvas);` sur les vignettes `.board-grid img, .fullscreen-board img, .timeline-card img` pour ne plus tronquer les images verticales 9:16.
