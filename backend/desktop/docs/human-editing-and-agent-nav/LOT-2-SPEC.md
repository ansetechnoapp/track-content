# LOT-2-SPEC — Navigation Agent « Just-in-Time » & Slice-First (6 Routeurs `.agents/skills/`, `timeline show` fenêtré, `agent resolve` & Nettoyage `motion capabilities`)

- **Plan parent :** `docs/human-editing-and-agent-nav/MASTER-PLAN.md`
- **Dépendance :** indépendant de l'UI (pur Rust/CLI + `.agents/skills/` + `AGENTS.md`).
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; enchaîner directement sur `LOT-3-SPEC.md`).

---

## 1. Condensation `.agents/skills/` en 6 Routeurs `tc-domain-*` + `references/<id>.md` (−84 % de Charge Permanente)

### 1.1 Refonte de `src/editing_studio/skills_export.rs`
Remplacer l'export plat de 39 dossiers `tc-<skill_id>/SKILL.md` par **6 dossiers routeurs conformes `agentskills.io`** contenant chacun un `SKILL.md` compact (~1,6 Ko, frontmatter `< 240 o`, marqué `source: track-content-desktop`) et un sous-dossier **`references/<skill_id>.md`** contenant la fiche complète (`Intention`, `Quand utiliser`, `Quand ne pas utiliser`, `Commande CLI`, `Consigne agent`, `Procédure détaillée`) :

1. **`tc-domain-pipeline-and-audit`**
   - `script_to_video_pipeline`, `duo_dialogue_script`, `ypp_retention_anti_slop_audit`, `skill_postmortem_evolution`
2. **`tc-domain-live-scene-and-motion`**
   - `visual_production_director`, `webgl2_transitions_luts_grade`, `frame_design_parallax_studio`, `stage_director_25d_worlds`, `split_screen_title`, `framed_card`, `kinetic_word_2d`, `sequenced_list` (tous les skills motion/scène)
3. **`tc-domain-timeline-editing`**
   - `jump_cut_silence`, `punch_in_zoom`, `broll_insert`, `match_cut_transition`, `speed_ramp_freeze`, `split_screen_ab`, `subject_mask_behind_reframe`, `studio_catalog_subprojects_intellisearch`, `organic_affiliate_sponsor_slot`
4. **`tc-domain-voice-and-audio`**
   - `human_voice_direction`, `gemini_tts_voice`, `audio_expressive_tags`, `audio_ducking_auto`, `audio_normalization_lufs`, `audio_sfx_placement`, `audio_silence_cleaner`, `auto_captions_transcript_edit`
5. **`tc-domain-media-research`**
   - `web_media_research_router`, `search_stock_video_public`, `search_wikimedia_archives`, `search_internet_archive`, `search_open_museums_science`, `search_svg_vectors_icons`, `search_youtube_transcripts_clips`, `search_web_factcheck_press`
6. **`tc-domain-packaging-and-niche`**
   - `thumbnail_studio_subject_cutout`, `niche_bootstrap_factory`

**Invariants impératifs dans `skills_export.rs` :**
- Tout skill du catalogue dont l'ID n'est pas listé explicitement ci-dessus doit être routé déterministement selon sa `SkillSection` vers l'un des 6 routeurs (0 skill perdu, `references_exported == total_skills_actifs`).
- La table Markdown de chaque `SKILL.md` routeur reste compacte : `| Skill ID | Quand utiliser | Commande CLI | Fiche |` avec chemin relatif `references/<id>.md`.
- Enrichir `SkillsSyncReport` avec `router_count: usize` et `reference_files: usize` (tout en conservant `total_exported`, `written`, `unchanged`, `removed_stale`, `skill_dirs` rétrocompatibles).
- Préserver strictement la logique `removed_stale` qui purge les anciens dossiers `tc-*` marqués `source: track-content-desktop` **sans jamais supprimer** un dossier externe/utilisateur ni les skills dépôt.
- Adapter les 4 tests unitaires de `skills_export.rs:286-388` au contrat `6 routeurs + N fiches references/<id>.md`, tout en conservant le test `sync_prunes_stale_tc_dirs_but_preserves_foreign_user_skills`.

### 1.2 Nettoyage des doublons & orphelins dans `.agents/skills/` et `AGENTS.md`
1. Supprimer le dossier vide orphelin `.agents/skills/voicebooking-voiceover/`.
2. Supprimer les **10 dossiers doublons historiques sans préfixe `tc-`** :
   - `audio-expressive-tags`, `script-to-video-pipeline`, `search-internet-archive`, `search-open-museums-science`, `search-stock-video-public`, `search-svg-vectors-icons`, `search-web-factcheck-press`, `search-wikimedia-archives`, `search-youtube-transcripts-clips`, `web-media-research-router`.
3. Mettre à jour dans `AGENTS.md` la référence `.agents/skills/audio-expressive-tags/SKILL.md` vers `.agents/skills/tc-domain-voice-and-audio/references/audio_expressive_tags.md` (et ajouter une courte note sur la convention `tc-domain-*` vs skills locaux dépôt `source: track-content-repo`).
4. Conserver intacts les **9 vrais skills dépôt** (`google-flow-images`, `gimp-image-treatment`, `opentoonz-character-animation`, `quiz-video-generator`, `studio-montage-depannage`, `google-gemini-tts`, `motion-design`, `native-ui-ux-motion`, `hyperframes`) en ajoutant `source: track-content-repo` dans leurs métadonnées YAML s'il n'y est pas encore.
*(La régénération disque des 6 dossiers `tc-domain-*` sera exécutée par `editing-studio skills sync-agent-standard` en Phase B.)*

---

## 2. Lectures *Slice-First* sur `timeline show` et `agent schema show`

### 2.1 `editing-studio timeline show` fenêtré (`src/agent_cli/editing_studio/timeline.rs:285` & `src/agent_cli/editing_studio.rs`)
Étendre la commande existante (100 % rétrocompatible sans drapeau) :
```text
editing-studio timeline show <project-id> <composition-id> [--summary] [--window-sec <start:end>] [--track <track-id>] [--clip <clip-id>] [--include-recipes]
```
- **`--summary` :** renvoie uniquement `composition_id`, `name`, `revision`, `width`, `height`, `fps_num`, `fps_den`, `duration_sec`, `tracks` (`track_id`, `name`, `kind`, `visible`, `locked`, `clip_count`), et une liste plate `clips` (`clip_id`, `track_id`, `kind`, `start_sec`, `end_sec`, `label`, `live_component?`, `mp4_dirty?`) — **~3,5 Ko au lieu de 393 Ko (−99 %)**.
- **`--window-sec <start:end>` :** filtre tous les tableaux de clips (`video_clips`, `image_clips`, `audio_clips`, `text_clips`, `graphic_clips`, `quiz_clips`) à ceux qui intersectent `[start_us, end_us)` + uniquement les `assets`, `keyframes` et (si `--include-recipes`) `motion_craft_recipes` référencés par ces clips.
- **`--track <track-id>`** et **`--clip <clip-id>` :** filtres ciblés cumulables, avec `total_clips_in_composition` et `filtered: true` dans le JSON.
- Utiliser `StudioStore::get_composition` (du Lot 1) pour éviter de charger les autres chronologies.

### 2.2 `agent schema show` tranché (`src/agent_cli/schemas.rs`)
Étendre `agent schema show <id>` (rétrocompatible sans drapeau) :
```text
agent schema show <id> [--action <variant_name>] [--pointer </$defs/...>]
```
- **`--action <name>` :** résout dans `desktop-command.v1` (ou tout schéma à `oneOf` / `anyOf` sur `action` / `command`) uniquement la variante correspondant à `<name>` + les seules `$defs` référencées récursivement (~1,2 Ko au lieu de 42,8 Ko).
- **`--pointer <json_pointer>` :** extrait le sous-nœud RFC 6901 demandé + ses `$defs` référencées.
- Erreur actionnable explicite si l'action ou le pointer est introuvable (avec la liste des noms d'actions disponibles).

---

## 3. Fin de la Contradiction `motion capabilities`, 9 Cartes `LiveScene` dans `agent_registry` & Point d'Entrée `agent resolve --task`

### 3.1 Correction de `src/agent_cli/editing_studio/motion_studio.rs:115-195`
- Dans `capabilities()` :
  - Mettre à jour le Niveau 3 pour présenter **`LiveScene` / `Motion Craft` (9 composants natifs ré-éditables incluant `custom_html`)** comme unique moteur recommandé (et marquer `GraphicClip.box_style.code_motion` comme `[GELÉ / LEGACY — ne plus utiliser pour de nouvelles scènes]`).
  - Remplacer l'exemple `examples.gsap_svg_clip` basé sur `code_motion` par un exemple complet **`live_scene_custom_html`** conforme au contrat `data-tc-id` + `data-tc-start` + `gsap.from` de `LS4-A`.

### 3.2 Indexation compacte des 9 cartes `LiveScene` dans `src/agent_registry/` (SANS réindexer `template_macro`)
- Ajouter dans `src/agent_registry/` un sous-module léger `catalog_live_scenes.rs` (< 12 Ko) exposant les **9 cartes compactes (< 350 o chacune)** de `LiveScene` :
  - `mc.kinetic_stat_hero`, `mc.proportional_bar_duel`, `mc.workflow_pipeline_flow`, `mc.ui_zoom_spotlight`, `mc.clean_typo_punch`, `mc.stacked_ui_cards`, `mc.split_verdict_matrix`, `mc.chapter_card_clean`, `mc.custom_html` ;
  - Chaque carte déclare : `id`, `when`, `required_params`, `optional_params`, `entry_command: "editing-studio motion craft-render <request.json>"`.
- Dans les catalogues existants, marquer explicitement les entrées `code_motion` et `template.apply` avec le préfixe `[LEGACY/GELÉ — préférer LiveScene]`.
- **Ne PAS indexer `resources/motion-template-catalog.v1.json` (261 Ko).**

### 3.3 Nouvelle commande `agent resolve --task "<intention>" [--project-id <id>]` (<= 4 Ko JSON)
1. Créer `src/agent_registry/resolve.rs` (< 15 Ko) : synthèse pure Rust déterministe (`0` appel LLM, `< 25 ms`, tronquée proprement `<= 4 096 octets` avec un champ `truncated: bool`) combinant :
   - `runtime_context` : `project_id`, `active_composition_id`, `expected_revision`, baux actifs sur le projet ;
   - `active_plan_step` (si un plan actif existe) : `step_key`, `title`, `objective`, `allowed_commands`, `auto_checks` ;
   - `commands` : Top 3 commandes `executable_now` issues de `agent_registry::search::execute_search(&task)` (en privilégiant les formes *Slice-First* comme `timeline show --summary`, `desktop inspect --depth summary --domains ...`, `agent schema show --action`) ;
   - `live_scene_cards` : Top 1–2 cartes `LiveScene` pertinentes si la tâche touche le motion/visuel ;
   - `skill_references` : Top 1–2 chemins exacts `.agents/skills/tc-domain-*/references/<id>.md`.
2. Câbler `agent resolve --task <text> [--project-id <id>]` dans `src/agent_cli/mod.rs`, son RPC 1:1 `agent.registry.resolve` dans `src/ui_bridge/handlers.rs` (en tant que lecture pure sans broadcast), son entrée SSOT dans `src/agent_registry/catalog_cli.rs`, et mettre à jour `parity_contract_tests.rs`.
3. Ajouter des tests unitaires vérifiant : taille JSON `<= 4 096 o`, présence des 9 cartes LiveScene, `--summary` / `--window-sec` sur `timeline show`, et `--action` sur `agent schema show`.
