# ALL-LOTS-FINAL-REPORT — `NativeUnified`, Lots EXP-1 à EXP-4

**Dates :** code et validation du 24 au 25 décembre 2026
**Socle :** `main @ 4639846c`
**Machine de mesure :** Intel i5-8365U, UHD 620, FFmpeg embarqué n8.1.2 (LGPL, sans `libx264`)

## 1. Résultat

`NativeUnified` est désormais le seul moteur d'export final. L'aperçu et l'export partagent la même page de scène, générée depuis les sources TypeScript de l'interface. PixiJS et l'export HyperFrames ont disparu.

| Mesure | Résultat | Cible |
| :--- | :--- | :--- |
| Ressemblance aperçu / MP4 (SSIM, 10 instants) | minimum **0,99527**, moyenne 0,99607 | ≥ 0,995 |
| Ressemblance avec caméra et lumière (2 instants) | minimum 0,99694, moyenne 0,99720 | ≥ 0,995 |
| Écart moyen de couleur par zone | 4 niveaux sur 255 au plus | ≤ 4 (contrôle ajouté) |
| Sonie de la vidéo réelle | **−14,0 LUFS**, crête −3,7 dBTP | −14,0 ± 0,5 |
| Export réel à froid (8 min 24 s, 1080p30) | **298,2 s**, soit 50,7 images/s | — |
| Réexport après retouche d'un texte | **30,3 s**, 62 segments repris sur 64 | < 35 s |
| Encodeur retenu | Intel Quick Sync (`h264_qsv`) | matériel |

Les 35 s ne sont pas garanties. Trois autres réexports du même code ont pris 35,8 s (juste après une longue compilation), 27,6 s et 30,0 s. Les quatre exports à froid du 25 décembre ont pris de 285,8 à 315,0 s. Le code a changé entre certaines de ces mesures, mais seulement dans l'importation finale.

## 2. Les 3 micro-correctifs `4639846c`

| Correctif | Preuve |
| :--- | :--- |
| Boucle 60 Hz de l'aperçu | `PreviewMotionCraftLiveLayer.svelte:68` lit le temps dans `untrack(...)` |
| Cinq sections de skills | `agentControlHandler.ts:28` liste les cinq sections |
| Clips `LiveScene` périmés | `motion_craft.rs:2373`, `live_scene_mp4_is_stale` : drapeau, recette jamais cuite, MP4 absent ou vide ; test `a_live_scene_is_stale_until_its_mp4_really_exists` |

### Contrôles de conformité demandés

| Point | Constat |
| :--- | :--- |
| `studio-motion-craft-render.mjs` | `detectH264Encoder` essaie `h264_qsv`, `h264_mf`, `libx264`, puis `libopenh264` |
| `fast_preview.rs` | `probe_best_h264_encoder`, la même chaîne que l'export |
| `motion_craft.rs` | anciens clips périmés détectés (tableau ci-dessus) |
| `packaging/*.ps1` | 16 fichiers, 0 octet non-ASCII ; `tc-scene-engine.js`, `tc-osr-stage.html`, `tc-osr-overlay-worker.mjs` et `tc-browser-session.mjs` au manifeste, aux deux emplacements |

## 3. Portes de validation

| Porte | Résultat |
| :--- | :--- |
| Contrôles statiques | 0 fichier protégé modifié, 0 `allow(dead_code)` et 0 `Command::new` brut ajoutés, 0 octet non-ASCII dans les `.ps1`, plafonds respectés |
| `pnpm check` / `pnpm build` | 0 erreur, 3 avertissements d'accessibilité antérieurs ; 130 fichiers |
| Clippy `-D warnings` | 0 avertissement |
| Suites Rust complètes, sur le contenu exact du commit | 281, 124, 1133, 354, 353 et 7 réussis ; 1 échec intermittent, réussi dans l'autre binaire de la même exécution (section 6) |
| `Invoke-MaintenanceGate.ps1` | **6 / 6 PASS** (FAIL 0, WARN 0) en 859 s ; ses tests : 281, 124, 1149, 354, 354 et 7 réussis, 0 échec (arbre de travail, LOT-FREE1 compris) |
| `native-export-contracts` | 7 / 7 |
| `live-scene-engine-fidelity` | 8 / 8 |
| `desktop:e2e` | 37 / 37 |
| `native-export-parity-e2e` (binaire release) | 7 / 7 ; classes A 2, B 5, C 2 ; 37,9 s à froid, 9,3 s après retouche |
| `canvas-osr-render-smoke` (binaire debug) | 19 contrôles sur 19, fenêtre réduite et pixel vert compris |

### Qualification réelle

Composition `1d522a55` (*EP01 ASML*), sur une copie jetable de la base. Sa piste de texte est masquée dans l'original ; elle a été rendue visible **sur la copie seulement**, pour que la retouche change vraiment des images.

- 15 127 images, H.264 High, `yuv420p`, bt709, AAC 48 kHz stéréo, 138,0 Mo ; décodage intégral sans erreur.
- 64 segments, tous en classe C, peints par CEF ; aucun repli vers Edge.
- La vraie base a le même SHA-256, la même date et la même taille avant et après.

## 4. Défauts trouvés par la validation, puis corrigés

1. **FFmpeg figé.** Un `apad` sans borne suivi de `atrim` bloquait 13 mixages sur 80 en charge ; 0 sur 80 avec `whole_dur`. Les autres sources infinies sont bornées aussi.
2. **Chemin du moteur de scène codé en dur.** `ExportRuntime::locate` passe maintenant par `resolve_motion_runtimes_dir`, qui essaie `resources/motion-runtimes` puis l'arbre de développement (test `motion_runtimes_prefer_the_package_then_the_development_tree`). Le paquet contenait les deux copies, donc l'ancien chemin y existait aussi. Le manifeste d'intégrité et le test du paquet contrôlent désormais la copie utilisée.
3. **Export terminé puis perdu.** L'importation dans la bibliothèque attendait le verrou des travaux lourds et échouait après 120 s. L'index par paquets ne l'attend plus.
4. **Importation trop lente.** L'index décodait toute la vidéo : 81 s, contre 1,2 s par paquets, pour un résultat identique sur 37 fichiers comparés. Les fichiers à images B gardent l'ancienne méthode. Deux calculs d'empreinte sur cinq faisaient double emploi ; la copie reste comparée à la source. Assemblage et importation passent de 22 à 15 s environ.
5. **Vidéos transparentes assombries.** Les PNG extraits étaient étiquetés bt709 ; ils le sont en sRGB.
6. **Couleurs décalées de 1 à 3 niveaux.** La conversion utilise maintenant l'arrondi exact.
7. **Progression bloquée à 97 %.** Elle suit le travail réel.
8. **Agents incapables de lancer un export.** `agent-control/core.mjs` refusait `studio_render_control`, pourtant accepté par le logiciel. L'aide aux agents annonçait encore PixiJS.
9. **Smoke CEF périmé.** Noms d'écran, version de schéma, champs disparus et liaison du projet ont été remis en accord avec le logiciel.

## 5. Écarts avec les spécifications

- **Qualité QSV 16 au lieu de 20.** À 20, une image parfaite réencodée tombe à 0,9960, sans marge pour tenir 0,995. À 16, elle donne 0,9971. Les fichiers sont plus lourds.
- **Deux montages dans le test de parité.** Une caméra ou une lumière fait passer tout un montage en classe C ; un seul montage n'aurait pas couvert A, B et C.
- **Plus de fichiers supprimés que les 10 prévus.** Voir la section 7 : les autres n'avaient plus d'appelant.
- **Ordre de la phase B.** La porte de maintenance a été lancée après les correctifs, en une seule passe finale.

## 6. Limites connues

- **Paquet d'installation non reconstruit :** ses scripts sont contrôlés (syntaxe, ASCII, 9 tests), mais aucune archive n'a été assemblée ni installée.
- **Installation neuve :** les templates Motion, le Texte dynamique, les séquences Motion et la vectorisation dépendent encore du moteur HyperFrames local. Ils fonctionnent sur ce poste de développement, pas sur une installation neuve.
- **Caméra animée, lumière active ou grain :** tout le montage passe par la page de scène, la voie la plus lente. Les deux pilotes sont dans ce cas.
- **CEF reconstruit :** le runtime n'est pas versionné. Un autre poste doit le reconstruire pour profiter de la capture hors écran ; sinon l'export se replie sur Edge.
- **Assemblage :** environ 7 s pour 64 segments, le temps que FFmpeg les ouvre un par un. Aucun réglage essayé ne l'a réduit.
- `code_motion` figées : présentes à l'export, absentes de l'aperçu.
- `VideoReviewLiveStage` garde son rendu simplifié.
- Les profils ICC des photos sont ignorés par FFmpeg en classes A et B.
- Quick Sync peut refuser un format de moins de 64 px ; le repli logiciel prend alors le relais, sans avoir été essayé à cette taille.
- **Un test intermittent.** `api_media_returns_no_cache_etag_and_304_on_if_none_match` a échoué deux fois pendant des suites complètes : connexion locale coupée (erreur 10054). Relancé seul, 0 échec sur 45. Ce lot ne modifie pas ce code ; la cause n'est pas corrigée.
- **Fins de ligne.** Le contrôle d'intégrité de GSAP échoue si Git convertit ses fichiers en CRLF (`core.autocrlf=true` sur un clone neuf). C'est antérieur à ce lot ; un `.gitattributes` le réglerait.
- `tests/agent-script-manager-contract.test.mjs` garde un échec antérieur : il lit `src/app/script_ui.rs`, déjà absent de `4639846c`.
- `cargo fmt --check` signale de nombreux fichiers dans tout le dépôt ; ce n'est pas une porte du plan.

## 7. Fichiers

Contenu du commit hors `resources/ui-v2/dist` : 53 créés, 114 modifiés, 24 supprimés.

### Créés (octets)

| Fichier | Taille |
| :--- | ---: |
| `browser-runtime/src/offscreen_capture.rs` | 15 997 |
| `docs/architecture-review/EXPORT-ENGINE-LONG-TERM-LOCAL-OPINION.md` | 62 002 |
| `docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-CLOUD-BRIEF.md` | 17 828 |
| `docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-LOCAL-OPINION.md` | 69 330 |
| `docs/native-export-unified/FINAL-VERIFICATION-CHECKLIST.md` | 5 131 |
| `docs/native-export-unified/LOT-EXP-1-SPEC.md` | 11 617 |
| `docs/native-export-unified/LOT-EXP-2-SPEC.md` | 6 546 |
| `docs/native-export-unified/LOT-EXP-3-SPEC.md` | 4 084 |
| `docs/native-export-unified/LOT-EXP-4-SPEC.md` | 6 301 |
| `docs/native-export-unified/MASTER-PLAN.md` | 8 891 |
| `resources/motion-runtimes/tc-browser-session.mjs` | 10 333 |
| `resources/motion-runtimes/tc-osr-overlay-worker.mjs` | 5 289 |
| `resources/motion-runtimes/tc-osr-stage.html` | 2 872 |
| `resources/motion-runtimes/tc-scene-engine.js` | 96 510 |
| `resources/ui-v2/src/lib/scene-engine/codeMotionFrame.ts` | 10 552 |
| `resources/ui-v2/src/lib/scene-engine/domOverlayMarkup.ts` | 15 903 |
| `resources/ui-v2/src/lib/scene-engine/gpuFrame.ts` | 10 167 |
| `resources/ui-v2/src/lib/scene-engine/imageSequencer.ts` | 3 960 |
| `resources/ui-v2/src/lib/scene-engine/layerStyles.ts` | 15 920 |
| `resources/ui-v2/src/lib/scene-engine/motionElements.ts` | 5 366 |
| `resources/ui-v2/src/lib/scene-engine/motionPatterns.ts` | 14 829 |
| `resources/ui-v2/src/lib/scene-engine/quizAndPatterns.ts` | 17 531 |
| `resources/ui-v2/src/lib/scene-engine/stageDom.ts` | 4 662 |
| `resources/ui-v2/src/lib/scene-engine/stageEval.ts` | 15 994 |
| `resources/ui-v2/src/lib/scene-engine/stageFrame.ts` | 4 647 |
| `resources/ui-v2/src/lib/scene-engine/stageRuntime.ts` | 11 752 |
| `resources/ui-v2/src/lib/scene-engine/stageTheme.ts` | 1 749 |
| `resources/ui-v2/src/lib/scene-engine/stageWorld.ts` | 7 243 |
| `resources/ui-v2/src/lib/scene-engine/vectorRig.ts` | 11 736 |
| `src/editing_studio/native_export/audio_master.rs` | 19 847 |
| `src/editing_studio/native_export/audio_master_tests.rs` | 7 597 |
| `src/editing_studio/native_export/base_filters.rs` | 14 923 |
| `src/editing_studio/native_export/color_lut.rs` | 9 524 |
| `src/editing_studio/native_export/delivery.rs` | 8 471 |
| `src/editing_studio/native_export/encoder_probe.rs` | 6 282 |
| `src/editing_studio/native_export/engine_tests.rs` | 1 886 |
| `src/editing_studio/native_export/ffmpeg_assembler.rs` | 15 783 |
| `src/editing_studio/native_export/media_facts.rs` | 7 346 |
| `src/editing_studio/native_export/mod.rs` | 24 534 |
| `src/editing_studio/native_export/osr_composite.rs` | 13 299 |
| `src/editing_studio/native_export/osr_pipe.rs` | 13 369 |
| `src/editing_studio/native_export/process.rs` | 8 820 |
| `src/editing_studio/native_export/span_cache.rs` | 8 366 |
| `src/editing_studio/native_export/span_compiler.rs` | 22 038 |
| `src/editing_studio/native_export/span_compiler_tests.rs` | 10 536 |
| `src/editing_studio/native_export/span_job.rs` | 14 780 |
| `src/editing_studio/native_export/span_job_tests.rs` | 4 109 |
| `tests/helpers/native-export.mjs` | 5 079 |
| `tests/native-export-contracts.test.mjs` | 12 972 |
| `tests/native-export-parity-e2e.mjs` | 23 578 |
| `../../tests/desktop-runtime-paths.test.mjs` | 5 886 |
| `../../tools/desktop-runtime-paths.mjs` | 5 437 |

### Modifiés sous plafond (octets)

| Fichier | Taille | Plafond |
| :--- | ---: | ---: |
| `src/editing_studio/composition.rs` | 151 292 | 155 000 |
| `resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte` | 10 430 | 24 000 |
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | 34 735 | 42 000 |
| `resources/ui-v2/src/lib/studio/webgl2Compositor.ts` | 18 925 | 22 000 |
| `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` (inchangé) | 38 022 | 42 000 |

`native_export/mod.rs` est à 24 474 octets sur 24 576 : tout ajout devra aller dans un autre module.

### Supprimés

- `packaging/test-hyperframes-render.test.mjs`
- `src/editing_studio/creative-motion-renderer.js`
- `tests/composition-renderer-text-spacing.test.mjs`
- `../../tests/hyperframes-native-runner.test.mjs`
- `../../tests/hyperframes-package-patch.test.mjs`
- `../../tests/hyperframes-process-lifecycle.test.mjs`
- `../../tests/hyperframes-project.test.mjs`
- `../../tests/quiz-composition-contract.test.mjs`
- `../../tools/hyperframes-native-runner.mjs`
- `../../tools/hyperframes-project.mjs`
- `../../tools/hyperframes-render-resources.mjs`
- `../../tools/studio-code-motion.mjs`
- `../../tools/studio-composition-render-browser.mjs`
- `../../tools/studio-composition-render-client.js`
- `../../tools/studio-composition-render-page.html`
- `../../tools/studio-composition-render.mjs`
- `../../tools/studio-composition-render.test.mjs`
- `../../tools/studio-hyperframes-audio.mjs`
- `../../tools/studio-hyperframes-composition-render.mjs`
- `../../tools/studio-hyperframes-composition-render.test.mjs`
- `../../tools/studio-hyperframes-image-sequencer.mjs`
- `../../tools/studio-hyperframes-scene.mjs`
- `../../tools/studio-video-variations.mjs`
- `../../tools/studio-video-variations.test.mjs`

## 8. Chantier parallèle exclu

LOT-FREE1 (sous-titres par services cloud) a été écrit dans le même dossier pendant cette validation. **Il n'est pas dans ce commit** et reste non commité, intact dans l'arbre de travail.

Le commit a été extrait dans un dossier séparé : l'interface y a été reconstruite et toute la suite Rust y a tourné. Les binaires testés en section 3, eux, contenaient aussi LOT-FREE1. L'export n'utilise pas ce code.
