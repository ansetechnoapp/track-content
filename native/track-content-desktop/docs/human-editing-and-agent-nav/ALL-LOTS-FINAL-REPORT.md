# Rapport final — Édition humaine & navigation agent (Lots 0 → 3)

Date : 24/12/2026. Plan : `MASTER-PLAN.md`. Les chemins sans préfixe partent de `native/track-content-desktop/`.

## 1. Résultat

Les quatre lots et les 6 scénarios E2E sont écrits et vérifiés. **Une réserve bloque encore l'usage courant : l'export MP4 final du moteur par défaut n'aboutit pas dans le dépôt**, pour une raison antérieure à ce chantier (§3.2). Une décision est attendue.

| Contrôle (ordre de la checklist §2) | Résultat |
| :--- | :--- |
| 1. Fichiers protégés modifiés | 0 |
| 1. `#[allow(dead_code)]` / `std::process::Command::new` ajoutés | 0 / 0 (`no_unprotected_commands` : 7/7) |
| 1. Couleurs brutes dans les composants neufs | 0 |
| 1. Rust > 204 800 o / UI v2 > 46 080 o | 0 / 0 |
| 1. `motionCraftLive.svelte.ts` (< 42 000 o) | 38 022 o |
| 1. Dumps QA désindexés, dossier temporaire purgé | 3 (fichiers gardés sur disque), oui (il était vide) |
| 2. `pnpm check` / `pnpm build` | 0 erreur, 3 avertissements dans des fichiers non touchés / OK |
| 3. Clippy strict | 0 avertissement |
| 3. Tests Rust | `tc-core` 122, `tc-studio` 1 088, `tc-agent-cli` 280, binaire 355 : 0 échec |
| 3. Porte de maintenance (une passe) | 6/6 PASS, FAIL 0, WARN 0 |
| 4. Builds debug et release | OK / OK |
| 5. Essais CLI | voir §4 |
| 5. Export MP4 final réel | chaîne CEF prouvée, moteur par défaut incomplet : voir §3 |
| 5. Planche contact sur scène retouchée | `live_rasterized_clip_ids` non vide, retouche visible à l'image |
| 6. Fidélité LiveScene | 8/8 |
| 6. `pnpm run desktop:e2e` | 37/37 PASS (un premier passage à 36/37 : `ERR_NO_BUFFER_SPACE` de Windows sur un fichier JS, sans lien avec le scénario, vert ensuite 4 fois sur 4) |

La porte de maintenance a tourné avant les corrections du §2. Après celles-ci, clippy et les suites Rust touchées ont été relancés ; la porte ne l'a pas été, le plan imposant une passe unique.

## 2. Défauts trouvés pendant la phase B, tous corrigés

1. **Ctrl+Z et Ctrl+Y ne marchaient plus nulle part dans le Studio.** `studioClipboardHistory.ts` appelait `$state.snapshot`, que Svelte ne compile pas dans un fichier `.ts` ordinaire : exception à chaque appel. Défaut présent avant ce chantier, invisible à `check` et à `build`.
2. **`select_shot`, `select_scene`, `seek` et `refresh` répondaient « appliqué » sans rien faire.** Seul `select` partait vers l'interface (`agent_live.rs`). Toutes ces actions y vont maintenant.
3. **`timeline show --summary` rendait 64,7 Ko sur le projet réel** à cause de 196 sous-titres. Le résumé liste 16 clips au plus, pistes les moins chargées d'abord, avec `clips_listed` par piste et l'option pour voir le reste.
4. **`agent resolve` proposait des audits** pour « retoucher un titre animé ». Il propose `craft-update`, `timeline edit` et `craft-recipe`.
5. **`agent schema show --action` dépassait 4 Ko** (4 961 o). Les lectures tranchées sortent sans indentation : 2 274 o.
6. **Trois composants de timeline dépassaient leur budget de parité** à cause de mes ajouts. Code extrait vers `montageScrollHost.ts`, budgets inchangés.

## 3. Crash CEF OSR (code 2) et export final

### 3.1 Cause et correctif

- **Cause :** depuis le commit `6280e730`, `agent_live_osr.rs` ouvrait le moteur sur `about:blank#track-content-offscreen-renderer-v1`. Or `browser-runtime/src/host.rs` n'accepte au démarrage que `about:blank` exact : il répondait « Destination refusée par le routeur CEF » et sortait avec le code 2.
- **Autres défauts de la même chaîne :** mauvais dossier de profil, `canvas_renderer_target_id` jamais publié, accusés du moteur ignorés.
- **Correctif :** adresse et profil conformes au contrat, accusés suivis avec délai (`ENGINE_ACK_TIMEOUT`), tests ajoutés.
- **Preuve :** export final réel dans l'application, profil jetable, vidéo + texte de 4 s. Le moteur CEF rend 120/120 images, le MP4 H.264/AAC de 997 074 o est vérifié puis publié en `version-0001.mp4`.

### 3.2 Réserve bloquante : le moteur par défaut est incomplet

La preuve ci-dessus a demandé de remettre **temporairement** deux fichiers depuis l'historique Git, retirés ensuite. Le commit `c3c00438` (21/12) a supprimé `pixi-studio.bundle.js` et `composition-renderer.js` (lot PERF-4), mais `tools/studio-composition-render.mjs` les lit toujours. Sans eux, l'export échoue après environ 5 s avec `ENOENT … pixi-studio.bundle.js`.

- 15 des 16 compositions locales utilisent ce moteur (`pixi_webcodecs`).
- HyperFrames échoue aussi depuis le dépôt : dossier `runtime` absent à la racine. Non testé sur une installation empaquetée.
- Le moteur `NativeUnified` prévu par PERF-4 n'est qu'une étiquette : l'export final n'y est pas branché.

**Choix à faire :** restaurer les deux fichiers (rapide, prouvé ici, mais revient sur PERF-4) ou terminer l'assemblage FFmpeg de `NativeUnified` (lot à part). Rien n'a été restauré.

## 4. Mesures avant / après

| Mesure | Avant | Après |
| :--- | ---: | ---: |
| Frontmatter de `.agents/skills/` (tous) | 22 839 o, 55 dossiers | 4 504 o, 15 dossiers (−80 %) |
| dont `tc-*` | 17 058 o, 36 dossiers | 1 068 o, 6 dossiers (−94 %) |
| `timeline show` complet → `--summary` (projet 00000020) | 519 068 o | 4 898 o (−99 %) |
| `timeline show --window-sec 0:30` | 519 068 o | 64 255 o (−88 %) |
| `agent schema show … --action studio_timeline` | schéma entier : 43 537 o | 2 274 o |
| `agent resolve` | — | 2 700 o (limite 4 096) |

La synchronisation écrit 6 routeurs et **36 fiches, pas 39** : `framed_card`, `kinetic_word_2d` et `sequenced_list` sont masquées dans le profil de ce poste. Une seconde passe ne réécrit rien.

`motion capabilities` : `code_motion` n'apparaît plus que comme `[GELÉ / LEGACY]`.

## 5. Réserves et écarts

- **Skills « doublons » :** les 10 dossiers à supprimer contenaient du texte unique. Il a été déplacé dans les guides sources avant suppression.
- **Superposition :** l'ordre des calques suit directement le rang des pistes, au lieu de `20 + z`.
- **Retouches ciblées :** stockées dans une table séparée (`studio_targeted_edits`), car `storage/mod.rs` est protégé.
- **`save_draft` par l'agent :** l'interface confirme la révision, elle n'a pas de brouillon distinct.
- **`mp4_dirty` :** vaut `false` pour les scènes déjà périmées avant l'arrivée de ce drapeau.
- **Écriture agent :** refusée environ 5 s après un geste humain sur la timeline, puis acceptée. C'est voulu, et testé.
- **`tests/canvas-osr-render-smoke.mjs` :** périmé. Il attend l'écran « Accueil » au lancement ; l'application ouvre le Studio. Non corrigé.
- **`tools/studio-composition-render.test.mjs` :** lit aussi `composition-renderer.js`, supprimé. Non lancé ici.

## 6. Fichiers par lot

Un fichier touché par plusieurs lots n'est listé qu'une fois. `resources/ui-v2/dist/` (régénéré) et `.agents/skills/` (synchronisé) ne sont pas détaillés.

### Lot 0 — Annulation unifiée, pilotage live, CEF

| État | Fichier | Octets |
| :--- | :--- | ---: |
| modifié | `.gitignore` | 7613 |
| modifié | `docs/agent-first/live-control.md` | 56462 |
| modifié | `resources/motion-runtimes/live-scene-runtime.js` | 43269 |
| modifié | `resources/motion-runtimes/motion-craft-stage.html` | 50613 |
| modifié | `resources/ui-v2/src/components/WorkPanelDossier.svelte` | 10287 |
| modifié | `resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte` | 11784 |
| modifié | `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` | 24569 |
| modifié | `resources/ui-v2/src/components/studio/timeline/TimelineCanvasSurface.svelte` | 10210 |
| modifié | `resources/ui-v2/src/components/studio/timeline/studioTimelineStripLogic.ts` | 17405 |
| modifié | `resources/ui-v2/src/components/studio/timeline/timelineDrag.ts` | 23636 |
| modifié | `resources/ui-v2/src/components/studio/timeline/timelineShortcuts.ts` | 10564 |
| modifié | `resources/ui-v2/src/lib/agentControlHandler.ts` | 14096 |
| créé | `resources/ui-v2/src/lib/agentScriptVisuals.ts` | 3639 |
| modifié | `resources/ui-v2/src/lib/state.svelte.ts` | 32518 |
| modifié | `resources/ui-v2/src/lib/studio.svelte.ts` | 34098 |
| modifié | `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` | 38022 |
| créé | `resources/ui-v2/src/lib/studio/motionCraftModel.ts` | 11347 |
| modifié | `resources/ui-v2/src/lib/studio/studioClipboardHistory.ts` | 14777 |
| modifié | `resources/ui-v2/src/lib/studioLiveSync.svelte.ts` | 7269 |
| modifié | `schemas/desktop-command.v1.schema.json` | 43537 |
| modifié | `src/agent_runtime/contract.rs` | 114931 |
| modifié | `src/agent_runtime/tests.rs` | 59019 |
| modifié | `src/browser_cdp.rs` | 4779 |
| modifié | `src/offscreen_renderer_contract.rs` | 8809 |
| modifié | `src/sites/flow_browser/local_surface.rs` | 22957 |
| modifié | `src/ui_bridge/mod.rs` | 53441 |
| modifié | `src/ui_v2/agent_live.rs` | 33138 |
| modifié | `src/ui_v2/agent_live_osr.rs` | 16211 |
| modifié | `src/ui_v2/agent_live_studio.rs` | 29164 |
| modifié | `src/ui_v2/agent_live_tests.rs` | 7444 |
| modifié | `src/webview_host.rs` | 6657 |

### Lot 1 — Retouche LiveScene, garde d'écriture, révisions

| État | Fichier | Octets |
| :--- | :--- | ---: |
| modifié | `crates/tc-core/src/events/cli_notify.rs` | 5420 |
| modifié | `resources/motion-runtimes/studio-motion-craft-render.mjs` | 28936 |
| modifié | `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | 39636 |
| modifié | `resources/ui-v2/src/components/studio/inspector/InspectorMotionCraftTab.svelte` | 24373 |
| modifié | `resources/ui-v2/src/components/studio/inspector/LiveSceneElementInspector.svelte` | 16239 |
| modifié | `resources/ui-v2/src/components/studio/motion-workspace/LiveSceneTimelinePanel.svelte` | 20443 |
| modifié | `resources/ui-v2/src/components/studio/motion-workspace/MotionCanvasRibbon.svelte` | 12678 |
| modifié | `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` | 14166 |
| modifié | `resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte` | 11613 |
| modifié | `resources/ui-v2/src/components/studio/preview/PreviewMotionCraftLiveLayer.svelte` | 7778 |
| modifié | `resources/ui-v2/src/components/studio/timeline/liveSceneDoubleClick.ts` | 2072 |
| modifié | `schemas/studio-motion-craft-update-request.v1.schema.json` | 2043 |
| modifié | `src/agent_cli/editing_studio/audio_captions.rs` | 7739 |
| modifié | `src/agent_cli/editing_studio/audio_ops.rs` | 7759 |
| modifié | `src/agent_cli/editing_studio/quiz.rs` | 23573 |
| modifié | `src/agent_cli/editing_studio/recap.rs` | 19360 |
| modifié | `src/agent_cli/editing_studio/stage_director.rs` | 20691 |
| modifié | `src/agent_cli/editing_studio/subject_reframe.rs` | 5371 |
| modifié | `src/agent_cli/editing_studio/supervision.rs` | 6488 |
| modifié | `src/agent_cli/editing_studio/template.rs` | 28466 |
| modifié | `src/agent_cli/editing_studio/timeline_assets.rs` | 52177 |
| modifié | `src/agent_cli/editing_studio/visual_fx.rs` | 8265 |
| modifié | `src/editing_studio/composition_store.rs` | 42562 |
| modifié | `src/editing_studio/frame_studio/materialize.rs` | 15113 |
| modifié | `src/editing_studio/mod.rs` | 15507 |
| modifié | `src/editing_studio/motion_craft.rs` | 122756 |
| créé | `src/editing_studio/motion_craft_overrides.rs` | 15017 |
| modifié | `src/editing_studio/motion_craft_recipes.rs` | 22108 |
| modifié | `src/editing_studio/motion_craft_unpack.rs` | 57331 |
| modifié | `src/editing_studio/preview_capture.rs` | 45719 |
| créé | `src/editing_studio/write_guard.rs` | 7779 |
| modifié | `src/ui_bridge/studio_motion_craft.rs` | 8915 |
| modifié | `src/ui_bridge/studio_x5_ops.rs` | 9970 |
| modifié | `src/ui_bridge/studio_x6_ops.rs` | 5368 |
| modifié | `src/ui_bridge/studio_x7_ops.rs` | 5404 |

### Lot 2 — Navigation agent

| État | Fichier | Octets |
| :--- | :--- | ---: |
| modifié | `AGENTS.md` | 5917 |
| modifié | `resources/editing-studio/skills/audio_expressive_tags.md` | 7097 |
| modifié | `resources/editing-studio/visual-skills/script_to_video_pipeline.json` | 1852 |
| modifié | `resources/editing-studio/visual-skills/script_to_video_pipeline.md` | 3644 |
| modifié | `resources/editing-studio/visual-skills/search_internet_archive.json` | 1330 |
| modifié | `resources/editing-studio/visual-skills/search_internet_archive.md` | 4889 |
| modifié | `resources/editing-studio/visual-skills/search_open_museums_science.json` | 1279 |
| modifié | `resources/editing-studio/visual-skills/search_open_museums_science.md` | 5404 |
| modifié | `resources/editing-studio/visual-skills/search_stock_video_public.json` | 1520 |
| modifié | `resources/editing-studio/visual-skills/search_stock_video_public.md` | 6536 |
| modifié | `resources/editing-studio/visual-skills/search_svg_vectors_icons.json` | 1356 |
| modifié | `resources/editing-studio/visual-skills/search_svg_vectors_icons.md` | 4262 |
| modifié | `resources/editing-studio/visual-skills/search_web_factcheck_press.json` | 1306 |
| modifié | `resources/editing-studio/visual-skills/search_web_factcheck_press.md` | 4205 |
| modifié | `resources/editing-studio/visual-skills/search_wikimedia_archives.json` | 1342 |
| modifié | `resources/editing-studio/visual-skills/search_wikimedia_archives.md` | 5481 |
| modifié | `resources/editing-studio/visual-skills/search_youtube_transcripts_clips.json` | 1401 |
| modifié | `resources/editing-studio/visual-skills/search_youtube_transcripts_clips.md` | 4831 |
| modifié | `resources/editing-studio/visual-skills/web_media_research_router.json` | 1695 |
| modifié | `resources/editing-studio/visual-skills/web_media_research_router.md` | 10972 |
| modifié | `resources/ui-v2/src/lib/skillsHub.svelte.ts` | 11919 |
| modifié | `src/active_planner/store.rs` | 30974 |
| modifié | `src/agent_cli/editing_studio/motion_studio.rs` | 44539 |
| modifié | `src/agent_cli/editing_studio/timeline.rs` | 62851 |
| créé | `src/agent_cli/editing_studio/timeline_view.rs` | 17554 |
| modifié | `src/agent_cli/mod.rs` | 74945 |
| modifié | `src/agent_cli/schemas.rs` | 49167 |
| modifié | `src/agent_registry/catalog_cli.rs` | 34960 |
| modifié | `src/agent_registry/catalog_cli_studio.rs` | 27773 |
| modifié | `src/agent_registry/catalog_cli_studio_ext.rs` | 52931 |
| créé | `src/agent_registry/catalog_live_scenes.rs` | 5758 |
| modifié | `src/agent_registry/mod.rs` | 16573 |
| créé | `src/agent_registry/resolve.rs` | 15191 |
| modifié | `src/editing_studio/skills_export.rs` | 21233 |
| modifié | `tools/video-production/README.md` | 102787 |

### Lot 3 — Lien aperçu ↔ timeline, retouches ciblées

| État | Fichier | Octets |
| :--- | :--- | ---: |
| modifié | `resources/ui-v2/src/components/WorkPanel.svelte` | 18475 |
| créé | `resources/ui-v2/src/components/studio/AgentActivityList.svelte` | 2655 |
| modifié | `resources/ui-v2/src/components/studio/CopilotFloatingPill.svelte` | 3239 |
| modifié | `resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte` | 13781 |
| créé | `resources/ui-v2/src/components/studio/preview/PreviewActivityMenu.svelte` | 1104 |
| créé | `resources/ui-v2/src/components/studio/preview/PreviewFloatingContextBar.svelte` | 12252 |
| modifié | `resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` | 17064 |
| créé | `resources/ui-v2/src/components/studio/preview/PreviewPickingHud.svelte` | 8967 |
| créé | `resources/ui-v2/src/components/studio/preview/PreviewRetouchAsk.svelte` | 1701 |
| modifié | `resources/ui-v2/src/components/studio/preview/PreviewTransformOverlay.svelte` | 19328 |
| créé | `resources/ui-v2/src/components/studio/preview/previewContextBarLayout.ts` | 1194 |
| créé | `resources/ui-v2/src/components/studio/preview/previewDesktopSnapshot.ts` | 908 |
| créé | `resources/ui-v2/src/components/studio/preview/previewLayerPicking.ts` | 2700 |
| modifié | `resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` | 12264 |
| modifié | `resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` | 12279 |
| créé | `resources/ui-v2/src/components/studio/timeline/montageScrollHost.ts` | 1960 |
| modifié | `resources/ui-v2/src/components/studio/timeline/timelineCanvasRenderer.ts` | 12073 |
| modifié | `resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` | 13301 |
| créé | `resources/ui-v2/src/lib/studio/studioSelectionSync.svelte.ts` | 4294 |
| créé | `resources/ui-v2/src/lib/studio/targetedEdits.svelte.ts` | 2919 |
| modifié | `resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts` | 4095 |
| modifié | `schemas/editing-studio-correction-submit.v1.schema.json` | 2471 |
| créé | `schemas/editing-studio-targeted-edit.v1.schema.json` | 1841 |
| modifié | `src/agent_cli/editing_studio.rs` | 66636 |
| créé | `src/editing_studio/targeted_edits.rs` | 26194 |
| modifié | `src/ui_bridge/handlers.rs` | 27359 |
| modifié | `src/ui_bridge/handlers/studio_dispatch.rs` | 24779 |
| modifié | `src/ui_bridge/studio_video_review.rs` | 39849 |

### Tests

| État | Fichier | Octets |
| :--- | :--- | ---: |
| modifié | `resources/ui-v2/src/lib/captureHook.ts` | 13373 |
| modifié | `src/ui_bridge/parity_contract_tests.rs` | 32985 |
| modifié | `tests/ui-v2-studio.e2e.mjs` | 32717 |

