# LOT-1-SPEC — Vue Storyboard 3 Distances (Film · Acte · Plan), Renommage Motion Templates & Interrupteur Auto/Pause

- **Plan parent :** `backend/desktop/docs/storyboard-evolution/MASTER-PLAN.md`
- **Objectif :** Offrir immédiatement une vue d'ensemble visuelle du découpage dans **Visuels** sur le SSOT `ScriptVisualDocument`, lever l'ambiguïté de nommage dans *Motion Templates*, et exposer l'interrupteur permanent `[ ⚡ Auto continu | ✋ Pause après storyboard ]`.

## 1. Renommage dans Motion Templates
- `frontend/desktop-ui/src/components/motion/MotionTemplateStoryboardCard.svelte` *(livré)* : titre `Storyboard · {n} emplacement(s)` renommé en **`Images du modèle · {n} emplacement(s)`**.

## 2. Interrupteur `pauseAfterStoryboard` dans `ReviewPolicy` (défaut `false`)
- **`backend/desktop/src/niche_forge/store_skills.rs` :**
  - Ajouter `#[serde(default)] pub pause_after_storyboard: bool` sur `ReviewPolicy` (défaut `false` : l'agent continue jusqu'au rendu final sauf si l'utilisateur active la pause).
- **`backend/desktop/schemas/active-planner-review-policy-request.v1.schema.json` *(livré)* :**
  - Ajouter `"pauseAfterStoryboard": { "type": "boolean" }` à la racine et dans `policy`.
- **`backend/desktop/src/active_planner/review_policy.rs` :**
  - Dans `apply_review_policy_to_steps`, traiter `"visual_shot_list"` : `set_human_gate_check(step, policy.pause_after_storyboard)` et définir `step.decision_kind = Some("review_segment".to_owned())` lorsque `policy.pause_after_storyboard` est vrai.
- **`backend/desktop/src/niche_forge/compiler.rs` :**
  - L'étape `09 · visual_shot_list` accepte une porte conditionnelle pilotée par `pause_after_storyboard` (toujours `false` par défaut, jamais bloquante en Auto continu).

## 3. Vue Storyboard 3 Distances dans `Visuels`
- **`frontend/desktop-ui/src/lib/visualsTypes.ts` *(livré)* :** étendre `VisualsSection` avec `'storyboard'`.
- **`frontend/desktop-ui/src/components/studio/visuals/StudioVisualsView.svelte` :**
  - Remplacer l'onglet `Script & Passages` par **`Storyboard`** (`visuals.section === 'storyboard'`, conserver la compatibilité interne si `script_passages` est demandé par un raccourci).
  - Monter `<VisualsStoryboardView />` dans la zone principale quand `visuals.section === 'storyboard'`.
- **Composants livrés dans le bundle :**
  - `frontend/desktop-ui/src/lib/storyboardTypes.ts`
  - `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts`
  - `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte`
  - `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardPlanDetail.svelte`
  - `frontend/desktop-ui/src/styles/studio-storyboard.css` *(100 % `tokens.css`)*
- **Expérience 3 distances sur 1 seule page :**
  - **Distance 1 (Le film) :** bandeau *« À regarder d'abord »* (plans marqués « j'hésite », licences manquantes, répétitions, cartes de travail), ruban de rythme coloré par matière (vidéo / motion / image / texte) avec marqueurs remarques & alertes, et murs de vignettes groupés par acte (ou bloc unique si ≤ 90 s).
  - **Distance 2 (Un acte) :** grandes cartes au ratio réel (`aspectRatio` du projet), minutage, début de la narration, matière, statut (icône + texte, jamais couleur seule), `Maj+clic` pour multi-sélection, et bouton franc `Valider l'acte X (N plans, dont M jamais ouverts)`.
  - **Distance 3 (Un plan) :** grand aperçu à gauche (avec pose de repère point/zone), fiche complète à droite (`voix` avec mots sélectionnables, `intention`, `foyer`, `matière`, `mouvement`, `raccord`, `son`, `variantes`, `bande 1..N vignettes`, `source & licence`).
  - **Clavier :** `Espace` lecture, `←`/`→` plan précédent/suivant, `Entrée` approcher, `Échap` reculer, `V` valider le plan, `C` commenter.
