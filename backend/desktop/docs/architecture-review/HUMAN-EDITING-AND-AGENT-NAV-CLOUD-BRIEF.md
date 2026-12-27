# Brief d'Architecture Cloud -> Agent Local (Round 2) — Édition Humaine Sans Friction, Synchro Aperçu <-> Timeline & Navigation Agent « Just-in-Time »

- **Date :** 2026-12-24
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `d72540a0` (`dirtyCount: 0`, 1 474 fichiers suivis) — juste après `7928eeac` (`LS4-A/A.1/B`), `7fbabda3` (`LS4-C`), `56ec482a` (correctifs boucles Studio, push CLI effacé, migration et suite `desktop:e2e` 31/31) et `d72540a0` (nouvelles recettes `motion_craft`).
- **Continuité Round 1 :** prolonge `THREE-PILLARS-CLOUD-BRIEF.md` et `THREE-PILLARS-LOCAL-OPINION.md` (clôturés ce matin sur `adc04b19`), dont les priorités moteur/stockage/cuisson ont depuis été livrées dans `LS4-A` -> `LS4-C`.
- **Mode demandé à l'agent local :** **LECTURE SEULE + RÉFLEXION CRITIQUE** (aucune modification de code source, aucun build Cargo/pnpm, aucun commit Git — seul fichier à créer : `native/track-content-desktop/docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-LOCAL-OPINION.md`).

---

## 0. Objectif de cette consultation (Round 2)

L'utilisateur veut valider avec **ton regard indépendant, critique et ancré dans le code réel** la meilleure marche à suivre avant de lancer le prochain chantier produit.

Son besoin métier exact est triple :
1. **Éditer facilement à la souris le travail produit par un agent IA** (notamment scènes HTML/GSAP `LiveScene` et calques natifs) depuis l'aperçu, **sans friction, ni latence, ni blocage** — jusqu'à un ressenti de plus haut niveau (type Canva x Figma x DaVinci).
2. **Synchroniser de façon immédiate et bidirectionnelle l'aperçu, la timeline et les actions du projet** : cliquer un élément dans l'aperçu le retrouve instantanément dans la timeline (et inversement), tout en suivant les actions projet/agent sans perdre sa sélection ni se faire écraser l'écran.
3. **Désengorger les agents IA** (ne pas les surcharger en permanence par *Agent + Scripts à variables + Plan + Skills*), afin qu'ils puissent naviguer chirurgicalement et ne charger **que ce qui est strictement nécessaire à la micro-tâche en cours**.

**Règle de franchise absolue :** tu as le droit — et le devoir — de **contredire le Cloud**, de signaler toute proposition qui ferait doublon avec un mécanisme déjà en place depuis `LS4-A/B/C` ou `56ec482a`, de pointer tout risque d'over-engineering, ou de défendre un ordre de priorité différent (notamment vis-à-vis du `LS4-FIELD-TEST-PROTOCOL.md` et de la poursuite d'EP01 `00000020`). Utilise tes marqueurs de preuve habituels (`[E]`, `[B]`, `[C]`, `[R]`, `[K]`).

---

## 1. Ce que le Cloud acte déjà comme résolu depuis le Round 1

Pour éviter de re-débattre ce qui vient d'être corrigé entre `adc04b19` et `d72540a0` :
- **LS4-A / LS4-A.1 (`7928eeac`) :** fidélité GSAP/opacité/`transform` CSS/erreurs `custom_html`, isolation Edge `--guest`, suite navigateur `tests/live-scene-engine-fidelity.test.mjs`.
- **LS4-B (`7928eeac`) :** recettes embarquées SSOT dans `Composition.motion_craft_recipes` (annulation `Ctrl+Z`, checkpoints, duplication, `Split` avec `source_in_sec` + `scene_duration_sec`, cache UI v2 sensible à la révision), Voie 1 non destructive (`keep_source_clip: true` + application `sceneOverrides`). Note : `motionCraftLive.svelte.ts` atteint désormais **44 970 o** (seuil d'avertissement 45 000 o).
- **LS4-C (`7fbabda3`) :** cuisson asynchrone et annulable dans `render_controller.rs` (`LiveBakeStage` + `ScopedZoneLease`), vrai décodage FFmpeg dans `preview_capture.rs` (`decoded_video_frame_count`, `placeholder_video_frame_count`, `unbaked_live_scene_clip_ids`), recalibrage `retention_audit.rs` (plafond 100) + garde `SLIDESHOW_HOOK_NO_MOTION`, mise à jour `12-echelle-creative-agents.md` + gel `code_motion.rs`.
- **Stabilité Studio & Bridge (`b146742b`, `2bb5d596`, `56ec482a`) :** handshake WebSocket permanent + repli HTTP non bloquant, garde « Suivre l'agent » avant bascule de chronologie, correction des boucles `InspectorProjectDetails` / `*.state`, garde anti-écrasement du push CLI par une relecture tardive, `add_column` idempotent, et suite `pnpm run desktop:e2e` (31/31 PASS).
- **Points d'hygiène déjà notés dans `memory/2026-12-24/studio-montage-bugs-e2e.md` :** l'exécutable `target/release` date du 21/12 (antérieur à LS4 et `56ec482a`), `56ec482a`/`d72540a0` ne sont pas encore poussés sur GitHub (CI non exécutée), et le profil temporaire `%TEMP%\tc-ui-v2-capture-f4HEB2` du 22/12 reste à purger.

---

## 2. Synthèse de la position Cloud (Points morts identifiés + Plan en 4 lots proposé)

### Volet A — Manipulation humaine de « plus haut niveau » sur le rendu des agents (Aperçu <-> LiveScene <-> Natif)
Le Cloud maintient le rejet du bidirectionnel « réécriture de code GSAP depuis la souris » (consensus Round 1 : `sceneOverrides` embarqués dans `Composition` restent la référence), mais considère que pour atteindre le niveau Canva x Figma x DaVinci, **6 points morts UX/techniques restent à traiter** :

1. **Micro-latence au franchissement de cut `LiveScene` :** pré-chauffage léger (pool de 2 iframes : scène courante + prochaine scène dans la fenêtre suivante) + garantie d'un drag 100 % optimiste en mémoire (`postMessage` DOM, commit RPC uniquement au `pointerup`), après extraction préalable d'un sous-module helper hors de `motionCraftLive.svelte.ts` (44 970 o).
2. **Édition polymorphe transparente + mini-barre flottante contextuelle sur l'aperçu :**
   - Même gestuelle partout dans l'aperçu (1 clic = sélectionner + poignées + guides ; double-clic texte = édition sur place ; double-clic image/B-roll = recadrage/remplacement ; double-clic `LiveScene` = entrée dans `◈ Scène` avec fil d'Ariane).
   - Mini-barre flottante ancrée au-dessus du cadre sélectionné avec les 5 actions fréquentes (remplacer média, style rapide, timing, éclater/dégrouper, réinitialiser cet élément, supprimer).
3. **Pont « Pointer & Demander à l'agent » (*Point-and-Prompt*) :** bouton `✦ Retoucher avec l'agent` sur la barre flottante transmettant une requête structurée ciblée (`clipId`, `data-tc-id`, timecode, `humanOverrides` existants, capture locale) pour déléguer les retouches complexes sans décrire la scène à l'aveugle dans un chat externe.
4. **Survie des `humanOverrides` lors d'une régénération agent + verrou « Zéro boîte noire » :**
   - Si un agent régénère une scène en renommant un `data-tc-id`, l'override humain devient silencieusement orphelin : besoin d'un réconciliateur/avertissement d'overrides orphelins + exposition compacte des `humanOverrides` actifs à l'agent avant régénération.
   - Audit automatique d'éditabilité (présence de `data-tc-id` stables sur les blocs clés) pour empêcher un agent de livrer un bloc non manipulable.
5. **Vérité aperçu humain vs `preview_capture.rs` sur clip `LiveScene` *dirty* :** vérifier comment `preview capture --contact-sheet` traite un clip `LiveScene` dont les `sceneOverrides` viennent d'être modifiés à la souris sans cuisson préalable (`unbaked_live_scene_clip_ids` : cuisson ciblée auto ou capture directe ?).
6. **Filet de sécurité humain unifié :** `Ctrl+Z` fluide entre `◈ Scène` et montage global, reset d'un seul élément vers la proposition agent, et revue rapide Avant/Après pas-à-pas dans `StudioAgentDiffBar`.

### Volet B — Synchronisation bidirectionnelle Aperçu <-> Timeline <-> Actions du Projet
Constat vérifié sur le code (`agentControlHandler.ts`, `src/ui_bridge/mod.rs`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `PreviewTransformOverlay.svelte`) :
- `rg "scrollIntoView"` dans `components/studio/timeline/` = **0 résultat** et `rg "hover"` dans `PreviewTransformOverlay.svelte` = **0 résultat**.
- **5 points morts ciblés par le Cloud :**
  1. **Pointeur de sélection & survol canoniques unifiés :** `SelectionTarget = { compositionId, trackId, clipId, subElementId?, origin }` + `hoveredTarget` éphémère partagé à 60 fps pour le **survol bidirectionnel Aperçu <-> Timeline**.
  2. **Vrai « Reveal-in-Timeline » (`revealClipInTimeline`) :** au clic dans l'aperçu (ou depuis une action projet), auto-scroll vertical (piste) + horizontal (temps) uniquement si hors champ + halo visuel temporaire (~900 ms) ; en sens inverse (Timeline -> Aperçu), repère visuel / double-clic ou saut rapide si le clip sélectionné est hors tête de lecture.
  3. **Picking multi-calques empilés (Z-order) :** `Alt+Clic` (ou clic cyclique / menu clic droit *« Calques sous le curseur »*) pour attraper un calque sous un autre dans l'aperçu.
  4. **3 défauts directs relevés dans `resources/ui-v2/src/lib/agentControlHandler.ts` :**
     - multi-sélection `selected_clip_ids` tronquée à `ids[0]` (`studio.selectClip(ids[0])`) ;
     - `step_frames` codé en dur à 30 fps (`(frames * 1_000_000) / 30`) au lieu du FPS de la composition ;
     - `studio_script_visuals_control` qui acquitte `{ status: 'applied' }` sans rien exécuter.
  5. **Transport WebSocket & co-édition :** `/api/internal/notify` (`src/ui_bridge/mod.rs`) diffuse encore la `composition` JSON complète à chaque mutation CLI ; ajout d'une garde stricte par `revision` (en complément du retry de `56ec482a`), extension des baux `workspace_leases` aux 10 commandes CLI identifiées en Round 1, et fil d'actions projet cliquable relié à `revealClipInTimeline` + `seek`.

### Volet C — Navigation Agent « Just-in-Time » (Désengorger « Agent + Scripts à variables + Plan + Skills »)
Constat chiffré sur le dépôt (`codebase-index.md`, `skills_export.rs`, `agent_registry/mod.rs`) :
- 1 474 fichiers, 21 modules `agent_registry` (195+ CLI / 305+ entrées), 100+ schémas (dont `desktop-command.v1.schema.json` = 42,8 Ko), 39+ skills exportés `.agents/skills/tc-*` (+ doublons historiques sans `tc-` + skills locaux comme `studio-montage-depannage`), `motion-template-catalog.v1.json` (261 Ko), nouvelles recettes `motion_craft` (`d72540a0`).
- **5 mesures proposées par le Cloud (inspirées de la divulgation progressive `agentskills.io` / MCP Deferred Tools 2026) :**
  1. **Condenser l'export `.agents/skills/`** en **6 à 8 skills « Routeurs de domaine »** (au lieu de 39+ dossiers permanents dans le prompt système) renvoyant vers les guides complets à la demande (`editing-studio skills show <id>`), tout en clarifiant la cohabitation avec les skills locaux (`skills_export.rs` vérifie déjà `source: track-content-desktop`, mais la convention `tc-*` reste ambiguë comme montré dans `studio-montage-depannage`).
  2. **Indexer les recettes à variables** (`motion_craft` + `template-manifests`) directement dans `agent_registry` sous forme de cartes compactes (`< 400 o` : `id`, usage, `required_vars`, `optional_vars`, 1 exemple) pour éviter toute lecture de catalogues de 260 Ko.
  3. **Point d'entrée unique `agent resolve --task "<intention>"`** retournant en 1 JSON `<= 4 Ko` : étape active du Plan + 1–2 Skills pertinents (`use_when`/`not_when`) + Recette/Script à variables recommandé + 2–3 commandes exactes.
  4. **Principe « Slice-First » généralisé :** `agent schema <command_id>` renvoie uniquement la sous-définition ciblée (jamais un schéma monolithique de 42 Ko), et `timeline show` / `desktop inspect` favorisent les lectures fenêtrées (`--window-sec`, `--track`, `--clip-id`, `--summary`).
  5. **Façade MCP légère à 5 méta-outils** (`tc_context_brief`, `tc_discover`, `tc_inspect_target`, `tc_execute`, `tc_read_skill`) par-dessus `agent_registry` — point explicitement soumis à ton arbitrage vu le verdict « Plus tard » du Round 1.

### Plan en 4 lots proposé côté Cloud (soumis à ton arbitrage)
- **Lot 1 :** Hygiène (`release` + profil temp) + Synchro bidirectionnelle Aperçu <-> Timeline (`SelectionTarget`, `hoveredTarget`, `revealClipInTimeline`, Z-order, correctifs `agentControlHandler.ts`, garde `revision`, fil d'actions projet).
- **Lot 2 :** Zéro friction `LiveScene` & Édition sur place (extraction `motionCraftLive.svelte.ts`, pré-chauffage iframes, drag 100 % optimiste, mini-barre flottante contextuelle sur l'aperçu, auto-cohérence `preview_capture` sur clip dirty).
- **Lot 3 :** Pont « Pointer & Demander à l'agent » + réconciliateur `humanOverrides` + verrou d'éditabilité « Zéro boîte noire » + revue Avant/Après.
- **Lot 4 :** Navigation Agent « Just-in-Time » (routeurs `.agents/skills/`, index recettes à variables, `agent resolve`, Slice-First, puis éventuellement façade MCP 5 méta-outils).

---

## 3. Les 7 Questions Précises pour ton Avis Local

Inspecte le code source réel (sans rien modifier ni lancer de build), puis rédige ton avis franc et structuré dans `native/track-content-desktop/docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-LOCAL-OPINION.md` en répondant précisément à ces 7 points :

1. **Verdict global & contradictions factuelles :**
   - Qu'est-ce que tu confirmes, qu'est-ce que tu contredis, et qu'est-ce qui a **déjà** été résolu (ou partiellement résolu) par `LS4-A/B/C`, `56ec482a` ou `d72540a0` sans que le brief Cloud l'ait vu ?
   - Vérifie notamment le coût réel de `motionCraftLive.svelte.ts` (44 970 o), l'état exact de `preview_capture.rs` face aux clips `LiveScene` *dirty*, et l'état réel de `Ctrl+Z` / `sceneOverrides` dans `◈ Scène`.

2. **Volet A — Manipulation humaine dans l'aperçu (réalité du code & faisabilité) :**
   - Un pool de 2 iframes pré-chauffées dans WebView2 apporte-t-il un vrai gain mesurable ou un risque RAM/synchronisation d'horloge ? Quel est aujourd'hui le vrai goulot d'étranglement à la souris dans `StudioPreviewStage.svelte` + `PreviewMotionCraftLiveLayer.svelte` + `PreviewTransformOverlay.svelte` ?
   - La **mini-barre flottante contextuelle** et le pont **« Pointer & Demander à l'agent »** (*Point-and-Prompt*) s'intègrent-ils proprement dans l'architecture actuelle (`agent_runtime`, `WorkPanel`, `CopilotFloatingPill`, `StudioAgentDiffBar`), ou faut-il une variante beaucoup plus simple pour éviter de créer un nouveau canal agent parallèle ?
   - Comment gérer proprement la **survie des `humanOverrides`** quand un agent régénère une scène (`motion_craft.rs`), et quel est le coût/risque d'un verrou d'éditabilité `data-tc-*` ?

3. **Volet B — Synchro bidirectionnelle Aperçu <-> Timeline <-> Actions Projet :**
   - Vérifie dans `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `TimelineCanvasSurface.svelte`, `timelineViewport.svelte.ts` et `studio.svelte.ts` ce qui existe déjà et ce qui manque vraiment pour :
     - `SelectionTarget` + `hoveredTarget` bidirectionnel à 60 fps ;
     - `revealClipInTimeline` (auto-scroll X/Y + halo) et sens inverse Timeline -> Aperçu ;
     - picking multi-calques Z-order (`Alt+Clic` / menu) ;
     - les 3 bugs relevés dans `agentControlHandler.ts` (et y en a-t-il d'autres dans le même fichier ou `studioLiveSync.svelte.ts` ?).
   - Diffuser des patchs incrémentaux sur `/api/internal/notify` (`src/ui_bridge/mod.rs`) est-il vraiment nécessaire aujourd'hui, ou une garde `revision` + coalescing client + extension des baux `workspace_leases` (aux 10 commandes CLI restantes) suffit-elle largement ?
   - Où raccorder le **fil d'actions projet cliquable** sans encombrer l'interface du Studio ?

4. **Volet C — Désengorgement de l'agent (`Agent + Scripts à variables + Plan + Skills`) :**
   - Évalue concrètement le poids réel des dossiers `.agents/skills/` actuels (combien de dossiers exacts, doublons `tc-*` vs non-`tc-*`, impact sur `AGENTS.md` et `skills_export.rs`). Condenser en **6–8 routeurs de domaine** est-il la bonne solution, ou vaut-il mieux un autre mécanisme compatible `agentskills.io` ?
   - Regarde les nouvelles recettes `motion_craft` ajoutées dans `d72540a0` + `agent_registry/` + `schemas/` + `active_planner/mission.rs` :
     - Quelle est la vraie cause de surcharge vécue par un agent local aujourd'hui sur ce dépôt ?
     - Faut-il un `agent resolve --task` unifié (`<= 4 Ko`), un index de recettes à variables dans `agent_registry`, et du *Slice-First* sur `agent schema` / `timeline show` ?
     - **Arbitrage MCP actualisé post-LS4-C :** maintiens-tu le verdict « Plus tard » du Round 1 pour la façade MCP à 5 méta-outils, ou son coût/bénéfice a-t-il changé ?

5. **Ordre réel des priorités (confrontation avec le terrain `00000020` / EP01) :**
   - Faut-il exécuter le **Test Terrain LS4** (`LS4-FIELD-TEST-PROTOCOL.md`) et avancer sur EP01 **avant** les Lots 1–4, ou un micro-lot chirurgical (ex. synchro Aperçu <-> Timeline + correctifs rapides + build `release`) doit-il passer en premier pour que le test terrain soit agréable ?
   - Re-découpe ou réordonne librement les 4 lots proposés par le Cloud en donnant ton **plan recommandé (taille S/M/L, dépendances, risques)** et tes **Anti-priorités (ce qu'il ne faut surtout PAS coder maintenant)**.

6. **Risques de régression & garde-fous E2E :**
   - Quels fichiers ou invariants sont les plus sensibles si l'on touche `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `motionCraftLive.svelte.ts` (44 970 o), `studio.svelte.ts` ou `skills_export.rs` ?
   - Quels scénarios ajouter à `pnpm run desktop:e2e` (déjà à 31/31) pour verrouiller définitivement la synchro Aperçu <-> Timeline et l'édition `LiveScene` ?

7. **Résumé exécutif en 1 tableau décisionnel (« Feu vert / À ajuster / À reporter / À rejeter »)**
   - Pour chaque brique proposée dans ce brief, donne un verdict tranché en 1 ligne afin que l'utilisateur et le Cloud puissent verrouiller immédiatement la spec du prochain lot sans ambiguïté.
