# LOT-4-SPEC — Animatique Voix-Synchronisée, Vue Avant / Après & Écart Montage ↔ Storyboard

- **Plan parent :** `backend/desktop/docs/storyboard-evolution/MASTER-PLAN.md`
- **Objectif :** Permettre à l'utilisateur de juger le rythme réel du film avant le montage lourd via une animatique non destructive, de ne relire que les plans modifiés depuis sa dernière visite, et de voir sans jamais écraser ses retouches les écarts entre la timeline et le storyboard validé.

## 1. Animatique Non Destructive (`storyboard/sheet.rs` + `VisualsStoryboardAnimatic.svelte` — livrés)
- **Backend (`build_animatic_plan`) :** assemble un manifeste chronologique léger depuis `ScriptVisualDocument` + `Composition` (piste voix principale `voice_reference` ou premier `AudioClip` Voiceover + liste ordonnée des plans avec leurs images composites statiques ou cartes d'intention générées, bornes `startUs`/`endUs`, extrait narration et statut) — **sans jamais muter la `Composition` SQLite**.
- **Frontend (`VisualsStoryboardAnimatic.svelte`) :**
  - Lit la piste voix réelle via un unique `<audio>` synchronisé à `requestAnimationFrame` sur l'image composite du plan actif (aucun lecteur vidéo lourd dans la boucle).
  - Raccourcis directs pendant la lecture : **`Espace`** met en pause, **`C`** ouvre immédiatement le champ remarque ciblé sur le plan en cours, **`V`** marque le plan bon, **`←`/`→`** saute au plan précédent/suivant.

## 2. Vue « Depuis Votre Dernière Visite » (Avant / Après)
- **`storyboard/store.rs` (`diff_since_last_visit` + `mark_visit`) :**
  - À chaque visite ou validation, enregistre un snapshot léger `(plan_id, fingerprint, preview_path, summary_json)` dans `storyboard_snapshots`.
  - Après les retouches d'un agent, `diff_since_visit` ne retourne **que** les plans dont l'empreinte a changé, avec leur état **Avant** (vignette + texte/consigne + remarque humaine associée) et **Après** (nouvelle vignette composite + explication agent).
  - Dans `VisualsStoryboardView.svelte` / `VisualsStoryboardPlanDetail.svelte` : bannière *« Depuis votre dernière visite : N plan(s) modifié(s) »* ouvrant le comparatif côte à côte avec boutons **`Accepter`** / **`Reprendre`**.

## 3. Détection Non Destructive d'Écart Montage ↔ Storyboard (`storyboard/check.rs::detect_montage_drift`)
- Compare la `Composition` active aux plans validés du storyboard (changement de média, décalage de bornes > 500 ms, plan supprimé ou ajouté manuellement au montage).
- Retourne une liste structurée `StoryboardDriftItem` affichée comme **avertissement informatif uniquement** (n'écrase jamais les retouches humaines faites dans `Montage vidéo`).
