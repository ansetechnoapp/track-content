# LOT-UX6-2-SPEC — Source de Vérité Unique (Montage ↔ Texte ↔ Audio ↔ Visuels) & Formes d'Onde Natives

- **Plan parent :** `native/track-content-desktop/docs/studio-polish-ux6/MASTER-PLAN.md`
- **Mode d'exécution :** **100 % CODE-ONLY — NE LANCE NI `cargo`, NI `pnpm`, NI `Invoke-MaintenanceGate.ps1` à la fin de ce lot.** Enchaîne directement sur `LOT-UX6-3-SPEC.md`.

---

## 0. Problèmes constatés sur la vidéo & causes racines vérifiées

1. **Paradoxe `Synchro active` + `0 repère(s)` / `Passages (0)` :** `composition.script_timeline_projection()` lit les clips de la piste `Script`, mais `composition.text_audio.passages` reste vide (`[]`) sur les projets assemblés directement sur la timeline (`EP01 — ASML`). Par ricochet, `Texte`, `Audio → Repères` et `Visuels → Script & Passages` affichent tous `0 passage`.
2. **`Visuels` aveugle aux 57 médias déjà montés + faux badge rouge `Contrôle qualité : 92 erreur(s)` :** `studio_visuals.rs` n'expose que le `ScriptVisualDocument` isolé ; quand `candidates` et `passages` sont vides, la galerie affiche `0 visuels`, les 3 pistes de préparation vides poussent `Visuels - ASML` hors champ, et le contrôle qualité affiche 92 erreurs en rouge.
3. **4 pistes vides empilées au-dessus du montage dans `Montage vidéo` :** `Voix off` (doublon vide de `Voix Off - ASML`) et `Piste 1..3` cachent les vraies pistes en bas.
4. **Timecode & suivi script :** le curseur ne surligne/défile pas la phrase active dans `Texte` au scrub, et `TextScriptTab.svelte` contient 3 icônes mojibake (`ð`, `ð¼`, `ð`).
5. **Barres audio vertes unies sans forme d'onde :** le décodage WebAudio navigateur échoue/tronque sur les `.wav` longs (> 32 Mo) alors que Rust dispose déjà de `src/editing_studio/peak_profile.rs`.

---

## 1. Inventaire exact des fichiers

### Nouveau fichier Rust à créer (≤ 12 Ko — préserve `text_audio.rs` sous 200 Ko)
1. `native/track-content-desktop/src/editing_studio/passage_sync.rs` *(fonction pure `effective_passages(composition: &Composition) -> Vec<ScriptPassage>` + conversion vers `ScriptVisualPassage` + tests unitaires)*

### Fichiers Rust existants à modifier
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(déclarer et ré-exporter `passage_sync`)*
2. `native/track-content-desktop/src/ui_bridge/studio_text_audio.rs` *(injecter `effective_passages(composition)` dans `text_audio_state_json` lorsque `text_audio.passages` est vide)*
3. `native/track-content-desktop/src/ui_bridge/studio_audio.rs` *(utiliser `effective_passages(composition)` pour `passages` + ajouter handler RPC `handle_audio_peaks` appelant `peak_profile.rs`)*
4. `native/track-content-desktop/src/ui_bridge/studio_visuals.rs` *(exposer `timelineVisualClips` + `timelineVisualCount` depuis `active_composition`, hydrater les passages dérivés depuis `effective_passages` lorsque `document.passages.is_empty()`, et ajouter l'action `handle_visuals_sync_from_script`)*
5. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router `"studio.audio.peaks"` et `"studio.visuals.sync_from_script"`)*
6. `native/track-content-desktop/src/agent_registry/` *(enregistrer/couvrir les 2 nouveaux RPC si requis par `agent_full_coverage_contract`)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `src/editing_studio/passage_sync.rs` à `expected_paths`)*

### Fichiers UI v2 existants à modifier (respect strict des plafonds PERF-3 !)
1. `native/track-content-desktop/resources/ui-v2/src/lib/visualsTypes.ts` & `src/lib/visualsStore.svelte.ts` *(ajouter `TimelineVisualClip`, filtre `'timeline'`, `syncFromScript()`, et auto-repli `preparationExpanded = false` quand `passages === 0 && placements === 0`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` *(onglet/filtre `Sur la timeline (N)` activé automatiquement si `candidates.length === 0 && timelineVisualClips.length > 0`, aperçu/inspecteur droit fonctionnel pour un clip timeline, remplacement du faux badge rouge `92 erreur(s)` par un bandeau neutre actionnable quand `passages.length === 0` ou mode montage direct)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextScriptTab.svelte` *(surlignage + auto-scroll du passage actif au scrub `studio.playheadUs`, barre indicatrice de phrase active sous l'en-tête du script, remplacement des 3 icônes mojibake par des icônes propres)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/studioTimelineStripLogic.ts` *(NE PAS alourdir `StudioTimelineStrip.svelte` < 24 576 o ! Ajouter dans `computeHiddenTrackIds` le masquage automatique des pistes par défaut vides non verrouillées lorsqu'au moins une piste peuplée existe, avec indicateur/option de réaffichage)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/audioWaveformFast.ts` & `src/components/studio/timeline/timelineMediaVisuals.ts` *(NE PAS alourdir `AudioTimeline.svelte` < 14 336 o ! Appeler `bridge.call('studio.audio.peaks', { path, buckets })` comme source primaire de formes d'onde avec cache mémoire par chemin et fallback WebAudio)*

---

## 2. Spécification Détaillée

### 2.1 Dérivation SSOT `passage_sync.rs`
- Créer `pub fn effective_passages(composition: &Composition) -> Vec<ScriptPassage>` :
  1. Si `!composition.text_audio.passages.is_empty()`, retourner `composition.text_audio.passages.clone()`.
  2. Sinon, construire depuis `composition.script_timeline_projection().segments` (triés par `start_us` croissant) un `Vec<ScriptPassage>` déterministe :
     - `passage_id`: `format!("derived:{}", seg.clip_id)`
     - `text`: `seg.text.trim().to_owned()` (ignorer les segments vides)
     - `start_us`: `seg.start_us`
     - `end_us`: `seg.end_us.max(seg.start_us + 100_000)`
     - `review_state`: `PassageReviewState::ToPrepare`
     - `linked_clip_ids`: `vec![seg.clip_id.clone()]`
     - `tokens`: découpage simple par mots répartis linéairement sur `[start_us, end_us]` pour compatibilité complète avec les repères Audio/Texte.
- Créer `pub fn derive_visual_passages(composition: &Composition) -> Vec<ScriptVisualPassage>` convertissant `effective_passages(composition)` en passages compatibles avec `ScriptVisualDocument`.
- **Tests unitaires (3 minimum) dans `passage_sync.rs` :**
  1. Composition avec `text_audio.passages` déjà remplis → renvoie les passages existants sans modification.
  2. Composition avec `text_audio.passages` vide + `text_clips` sur la piste `Script` → renvoie les passages dérivés ordonnés avec `start_us < end_us` et `linked_clip_ids` renseigné.
  3. Composition entièrement vide → renvoie `Vec::new()`.

### 2.2 Exposition unifiée dans `Texte`, `Audio` et `Visuels`
- **`studio_text_audio.rs` :** dans `text_audio_state_json`, sérialiser `textAudio` avec `passages = effective_passages(composition)` (sans muter SQLite sur une lecture !), plus un booléen `passagesDerived: composition.text_audio.passages.is_empty() && !derived.is_empty()`.
- **`studio_audio.rs` :** dans `audio_state_json`, remplacer `composition.text_audio.passages.iter()` par `effective_passages(composition).iter()`.
- **`studio_visuals.rs` :**
  - Dans `handle_visuals_state` :
    - Si `document.passages.is_empty()` et `active_composition` est `Some(comp)`, hydrater dans `document_value["passages"]` les passages dérivés par `derive_visual_passages(comp)` (en lecture seule, sans modifier la révision SQLite tant que l'utilisateur n'applique pas d'édition).
    - Construire et inclure dans la réponse JSON :
      - `timelineVisualClips`: tous les `image_clips` et `video_clips` de `active_composition` (résolus avec `asset.path`, `asset.name`, `track.name`, `start_us`, `duration_us`, `kind: "image" | "video"`), triés par `start_us`.
      - `timelineVisualCount`: `timelineVisualClips.length`.
  - Ajouter `handle_visuals_sync_from_script(project_id, params)` (`studio.visuals.sync_from_script`) qui matérialise explicitement les passages dérivés dans `ScriptVisualDocument` et sauvegarde proprement.

### 2.3 Mode « Miroir timeline » & Fin du faux rouge dans `StudioVisualsView.svelte`
- Dans `visualsTypes.ts`, étendre `GalleryFilter` avec `'timeline'` et ajouter `timelineVisualClips?: TimelineVisualClip[]`, `timelineVisualCount?: number`.
- Dans `visualsStore.svelte.ts` :
  - Lors de `hydrateResponse(response)` :
    - Si `response.document.candidates.length === 0 && (response.timelineVisualClips?.length ?? 0) > 0`, basculer automatiquement `galleryFilter = 'timeline'` (si l'utilisateur était sur `'all'`) et sélectionner le premier `timelineVisualClip` dans `selectedTimelineClipId`.
    - Si `response.document.passages.length === 0 && response.document.placements.length === 0`, positionner `preparationExpanded = false` afin que la piste `Visuels - ASML` soit visible immédiatement dans la timeline.
- Dans `StudioVisualsView.svelte` :
  - Ajouter la puce filtre `Sur la timeline ({timelineVisualCount})` dans la galerie.
  - En mode `timeline`, afficher la grille des vignettes réelles (`bridge.mediaUrl(clip.localPath)`), le clic sélectionne le clip (`studio.selectClip(clip.clipId)` + `studio.seek(clip.startUs)`) et remplit le panneau droit `Détails du visuel` (nom, piste, timecode `MM:SS`, durée `MM:SS`, chemin, bouton `Voir dans Montage`).
  - **Badge Contrôle qualité honnête :**
    - Si `document.placements.length === 0 && timelineVisualCount > 0`, ne PAS afficher `class:bad` ni `92 erreur(s)` : afficher une pilule neutre informative `Montage direct · {timelineVisualCount} visuels` (avec bouton discret `Synchroniser` si `document.passages.length === 0`).
    - Réserver la couleur rouge (`class:bad`) uniquement aux vraies erreurs sur un document Visuels activement utilisé (`placements.length > 0` ou `candidates.length > 0`).

### 2.4 Pistes vides fantômes dans `Montage vidéo` (`studioTimelineStripLogic.ts`)
- Dans `computeHiddenTrackIds` (sans augmenter la taille de `StudioTimelineStrip.svelte` !), détecter si la composition contient au moins une piste non vide ; si oui, masquer les pistes vides portant un nom par défaut générique (`Voix off` lorsqu'une autre piste audio voix non vide existe, ou `Piste 1`, `Piste 2`, `Piste 3`, `Piste 4` lorsqu'elles ont 0 clip et ne sont ni ciblées par un drag en cours ni verrouillées).
- S'assurer qu'un nouveau clip ou un glisser-déposer externe vers « Nouvelle piste » reste 100 % fonctionnel.

### 2.5 Suivi live du script & Purge mojibake (`TextScriptTab.svelte`)
- Remplacer les 3 chaînes mojibake (`ð Supprimer`, `ð¼ Illustrer`, `ð Caler un son`) par des libellés propres avec `<Icon>` (ou texte UTF-8 valide sans octet cassé).
- Ajouter un `$effect` léger suivant `activeLivePassageId = passages.find((p) => playheadInside(p))?.passage_id ?? null` :
  - Met en évidence la carte de passage active (`class:live`) et appelle `scrollIntoView({ block: 'nearest', behavior: 'smooth' })` sur l'élément `[data-passage-id="..."]` lorsque la tête de lecture avance ou scrubbe.
  - Affiche juste au-dessus du `<textarea>` un bandeau compact 1 ligne `Lecture en cours · {formatClock(livePassage.start_us)} — "{livePassage.text}"` cliquable pour sélectionner le passage.
- Vérifier qu'aucun `onMount` / `$effect` dans `StudioAudioView`, `StudioTextAudioView`, `StudioVisualsView` ou `StudioMontageView` ne réinitialise `studio.playheadUs` lors d'un changement d'atelier.

### 2.6 Formes d'onde audio natives via `peak_profile.rs`
- Dans `src/ui_bridge/studio_audio.rs`, ajouter `pub fn handle_audio_peaks(params: &Value) -> Result<Value, (&'static str, String)>` :
  - Paramètres : `path` (chemin local validé), `buckets` (optionnel, défaut `180`, clampé `32..=512`).
  - Appelle le calcul de pics natif existant dans `crate::editing_studio::peak_profile` (avec réutilisation du cache disque/mémoire s'il existe déjà dans `peak_profile.rs`) et retourne `{ "peaks": [f32, ...], "durationUs": i64 }` (normalisé `0.0..=1.0`).
- Dans `audioWaveformFast.ts` et `timelineMediaVisuals.ts` :
  - Interroger `bridge.call<{ peaks: number[] }>('studio.audio.peaks', { path, buckets: 180 })` en priorité (avec déduplication `inFlight` et cache mémoire par `path`), et ne retomber sur WebAudio `fetch` + `decodeAudioData` que si le RPC échoue.
  - Résultat : formes d'onde nettes et immédiates sur les `.wav` de 8+ minutes dans `AudioTimeline`, `StudioTimelineStrip` et `VisualsTimeline`, **sans ajouter 1 seul octet à `AudioTimeline.svelte` ni `StudioTimelineStrip.svelte`**.

---

## 3. Clôture Code-Only du Lot 2
Ne lance aucune commande `cargo` ou `pnpm`. Vérifie que `StudioTimelineStrip.svelte` reste < 24 576 o et `AudioTimeline.svelte` < 14 336 o, puis passe immédiatement à `LOT-UX6-3-SPEC.md`.
