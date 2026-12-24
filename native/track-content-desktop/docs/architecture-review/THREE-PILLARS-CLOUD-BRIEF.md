# Brief d'Architecture Cloud -> Agent Local — Bilan des 3 Piliers & Confrontation Marché 2026

- **Date :** 2026-12-24
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `cc354fbb` · 1 471 fichiers suivis · Porte de maintenance `6/6 PASS` (`2026-12-24 02:36:39`, 2 158 tests Rust verts, 0 warning Clippy, 0 erreur svelte-check)
- **Mode demandé à l'agent local :** **LECTURE SEULE + RÉFLEXION CRITIQUE** (aucune modification de code source, aucun build Cargo/pnpm, aucun commit Git — seul fichier à créer : `native/track-content-desktop/docs/architecture-review/THREE-PILLARS-LOCAL-OPINION.md`).

---

## 0. Objectif de cette consultation

L'utilisateur souhaite **ton avis indépendant, franc et fondé sur le code réel** (et sur le retour terrain concret de l'épisode pilote `00000020` / BenchLab EP01 et des commits récents `MC2 -> MC4.1 -> LS1-LS3.1 -> UI Overhaul`) avant de décider de la suite.

Tu as le droit — et même le devoir — de **contredire l'analyse Cloud** si un constat ne reflète pas la réalité du code, si une piste marché est sur-vendue, ou si un vrai angle mort technique t'apparaît plus urgent.

---

## 1. Synthèse des 3 Piliers d'architecture (état constaté côté Cloud)

### Pilier 1 — Modification humaine fluide & Agent HTML (`LiveScene v1` + modèle DaVinci `Edit <-> Fusion`)
- **Problème racine :** tension entre le meilleur format de génération pour un agent IA (HTML/CSS/SVG + GSAP 3.14.2 avec contrôle DOM mathématique) et la manipulation directe à la souris par un humain (un `.mp4` cuit est une boîte noire ; tout éclater en `TextClip`/`GraphicClip` natifs détruit la richesse graphique et empile 6–8 pistes).
- **Architecture constatée dans le code :**
  - `LiveSceneClip` vivant à 60 fps dans WebView2 (`resources/motion-runtimes/live-scene-runtime.js`, `motion-craft-stage.html`, `native-scene-bridge.js`, `studio-motion-craft-render.mjs`, `src/editing_studio/motion_craft.rs`, `motion_craft_recipes.rs`, `motion_craft_unpack.rs`, `crates/tc-studio/src/editing_studio/native_motion_scene.rs`, `composition_bake.rs`, `fast_preview.rs`).
  - Contrat DOM `data-tc-id` / `data-tc-label` / `data-tc-kind` / `data-tc-start` / `data-tc-duration` + surcharges non destructives `sceneOverrides` par `postMessage` sans recharger l'`iframe`.
  - Flux DaVinci `Edit <-> Fusion` : 1 bloc propre dans Montage vidéo, double-clic (`liveSceneDoubleClick.ts`) -> atelier Scène (`LiveSceneLayersPanel.svelte`, `LiveSceneElementInspector.svelte`, `LiveSceneTimelinePanel.svelte`, `PreviewMotionCraftLiveLayer.svelte`, `motionCraftLive.svelte.ts`), avec échappatoire Voie 1 (`motion_craft_unpack.rs`).
- **Signaux de vigilance relevés côté Cloud :**
  1. `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` pèse **42 767 o** (très proche du plafond strict de 45 Ko = 46 080 o).
  2. Coexistence de **plusieurs moteurs créatifs parallèles** : `motion_craft`/`LiveScene`, `frame_studio` (Instant t), `template_macro.rs` (112,5 Ko), `creative_system.rs` (54,1 Ko), `hyperframes-lab/` et `stage_director`.
  3. Limites intrinsèques : JS impératif non relié à `__tcSeek`/`gsap.globalTimeline`, coût de cuisson Chromium -> FFmpeg à l'export (mitigé par cache SHA-256), et frontière avec les effets NLE natifs (WebGL 2, `subject_mask`, masques complexes).

### Pilier 2 — Synchronisation & Unification entre toutes les timelines
- **Problème racine :** 4 timelines DOM/Svelte hétérogènes historiques, états locaux divergents, surcharge DOM > 15 min, désynchronisation CLI agent <-> UI pendant un drag humain.
- **Architecture constatée dans le code :**
  - Moteur `<canvas>` virtualisé unique (`TimelineCanvasSurface.svelte`, `timelineCanvasRenderer.ts`, `timelineHitTest.ts`, `timelineViewportVirtualizer.ts`) alimenté par 4 adaptateurs (`montageTimelineAdapter.ts`, `audioTimelineAdapter.ts`, `textAudioTimelineAdapter.ts`, `visualsTimelineAdapter.ts`).
  - État partagé `timelineViewport.svelte.ts`, barre de chronologies et règle/toolbar unifiées.
  - Synchro révision + WebSocket (`studioLiveSync.svelte.ts`, `passage_sync.rs`, `composition_asset_sync.rs`, `timeline_diff.rs`, `StudioAgentDiffBar.svelte`), liens sources vivants + cache-busting média.
  - Co-édition sécurisée par baux SQLite (`src/workspace_leases/`, `workspaceLeases.svelte.ts`, `ZoneLockShield.svelte`) + `Optimistic Drag Lock`.
- **Signaux de vigilance relevés côté Cloud :**
  1. Séparation mentale et technique entre le montage global (`<TimelineCanvasSurface>`) et la sous-timeline interne `LiveSceneTimelinePanel.svelte` (20,1 Ko) : aucun effet de bord ne doit altérer par surprise la durée globale du bloc sur Piste 1.
  2. Poids de `src/editing_studio/composition.rs` (152,9 Ko) et `src/editing_studio/timeline_edit.rs` (136,8 Ko).

### Pilier 3 — Combinaison Agent + Scripts réutilisables (variables) + Double Plan + Cascade Skills
- **Problème racine :** permettre même à un petit modèle IA de produire vite, de manière reproductible, sans dériver et sans bricoler du code jetable à chaque épisode.
- **Architecture constatée dans le code :**
  - Registre déclaratif unique `src/agent_registry/` (15+ catalogues CLI, `catalog_live`, `catalog_scripts`, `search`, `suggest`, `history`, `tool_governance`) + > 100 schémas JSON v1 + `agent-control/*.mjs`, 9 `recipes/*.json`, 15 `template-manifests/*.v1.json`, `visual-formats-catalog.v1.json`.
  - Double Plan : `src/channel_plan/` (`channel-plan launch`) + `src/active_planner/` (18+ étapes, vérificateurs bloquants `verifier/quality.rs` : `retention_audit`, `copyright_audit`, diversité visuelle/audio, modes de revue humaine configurables).
  - Cascade de Skills à 3 niveaux : Global (38 skills + export `SKILL.md` via `skills_export.rs`) -> Chaîne (`niche_forge` / `niche_skills`) -> Projet (`project_skills` + Décision humaine), fusionnée déterministement par Rust (`skill_resolver.rs`, `EffectiveStepSkill <= 6 000 o`), UI `SkillsHubScreen.svelte` / `SkillsCascadeSimulator.svelte`, et `src/capability_lab/` (`software_gaps`).
- **Signaux de vigilance relevés côté Cloud :**
  1. Preuve terrain déjà active sur l'épisode pilote `00000020` (10 recettes `medias/00000020/01_sources/motion_craft/*.recipe.json`, 3 captures UI calibrées, 7 rapports `docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-*`).
  2. Hygiène dépôt : `repo-pulse.json` indique **142 fichiers non commités** et `StudioFrameReviewView.svelte` atteint **44 816 o** (à ~1,2 Ko du plafond bloquant de 45 Ko = 46 080 o).

---

## 2. Synthèse du Benchmark Marché Internet (fin 2026)

| Pilier | Solutions majeures du marché fin 2026 | Ce que Track Content fait mieux | Ce que le marché fait mieux / pistes à évaluer |
| :--- | :--- | :--- | :--- |
| **Pilier 1 : Agent HTML <-> Édition humaine** | • **Code-to-Video agent-first :** HyperFrames (HeyGen, Apache 2.0, HTML/CSS/SVG+GSAP + DOM check), Remotion, Motion Canvas, VideoFlow (`VideoJSON`).<br>• **Canvas motion IA :** Hera (éclatement en calques + Brand Kit + MCP), Jitter.<br>• **NLE bidirectionnel Code <-> Canvas :** Diffusion Studio (action canevas <-> édition code temps réel sur timeline 4K), ChatCut, Palmier.<br>• **NLE pro :** DaVinci (`Edit <-> Fusion`), Descript Underlord. | Isolation non destructive des retouches humaines dans `sceneOverrides` (sans risquer de corrompre un script GSAP généré) + échappatoire Voie 1 + contexte NLE long-format complet (voix, montage, audit YPP). | • Édition bidirectionnelle temps réel fluide (type Diffusion Studio) et fiabilité zéro-écart entre aperçu WebView2 et rendu export.<br>• Risque de fragmentation si plusieurs moteurs internes (`LiveScene`, `frame_studio`, `template_macro`) se recouvrent. |
| **Pilier 2 : Timelines unifiées & Co-édition** | • Consensus technique : `<canvas>` virtualisé + WebCodecs pour éviter la saturation DOM.<br>• Collaboration : CRDT (Yjs/Automerge) pour texte/design vs verrous de zone/piste en post-prod (DaVinci Cloud, Avid). La plupart des agents vidéo 2026 (Descript, ChatCut, Aura) utilisent undo/propositions plutôt que de la co-édition simultanée. | Trio révision monotone + `Optimistic Drag Lock` + baux SQLite par projet/zone (`workspace_leases` / `ZoneLockShield`) bien mieux adapté au ripple vidéo qu'un CRDT pur. | À vérifier en local : fluidité réelle > 15 min, coût de synchro WS/ETag, et robustesse des cas limites entre timeline globale et sous-timeline Scène. |
| **Pilier 3 : Agent + Scripts + Plans + Skills** | • Convergence standard `SKILL.md` (`agentskills.io`) + divulgation progressive.<br>• Packs de workflow structurés (Superpowers, Spec-to-Ship, UniVA-Skill) + boucles de critique visuelle automatisée (VLM critic loops).<br>• **Serveurs MCP natifs** (Hera, Palmier, BeHooked, n8n-mcp) pour exposer automatiquement les outils typés à tout agent externe. | Cascade 3 niveaux déterministe compilée par Rust (`<= 6 000 o`) + `autoChecks` bloquants sur la vraie Composition SQLite (très rare sur le marché). | • **Façade MCP native** réutilisant `agent_registry` + les 100+ schémas JSON v1 existants.<br>• **Bibliothèque de recettes paramétrées** encore jeune par rapport au potentiel de production multi-épisodes.<br>• Boucle d'auto-critique visuelle systématique sur chaque scène rendue. |

---

## 3. Les 6 Questions Précises pour ton Avis Local

Inspecte le code source réel, `git status`, les rapports `EP01-BENCHLAB-HOOK30-*` et les fichiers clés des 3 piliers (sans rien modifier dans le code), puis réponds franchement à ces 6 points :

1. **Pilier 1 (`LiveScene v1` + `Motion Craft` + `Edit <-> Fusion`) — Vérité du code :**
   - Où en est concrètement `LS1–LS3.1` dans le code actuel ? Qu'est-ce qui est réellement solide vs fragile ou incomplet (ex. contrat `data-tc-*`, `sceneOverrides`, double-clic, `custom_html`, cuisson export `composition_bake.rs`, `motion_craft_unpack.rs`, parité aperçu WebView2 vs FFmpeg/Chromium) ?
   - La coexistence de `motion_craft`/`LiveScene`, `frame_studio`, `template_macro.rs`, `creative_system.rs` et `hyperframes-lab/` crée-t-elle déjà de la confusion pour les agents ou de la maintenance inutile ? Que faut-il conserver, fusionner ou déprécier ?

2. **Pilier 2 (Timelines unifiées & Co-édition) — Vérité du code :**
   - `<TimelineCanvasSurface>` et les 4 adaptateurs sont-ils vraiment unifiés ou reste-t-il des branches legacy / comportements divergents (notamment avec `LiveSceneTimelinePanel.svelte` ou `StudioTimelineStrip.svelte`) ?
   - Les verrous (`workspace_leases`, `Optimistic Drag Lock`, `studioLiveSync.svelte.ts`) ont-ils des points de friction ou angles morts visibles dans le code ou sur les tests récents ?

3. **Pilier 3 (Agent + Scripts à variables + Plans + Skills) — Retour terrain EP01 BenchLab (`00000020`) :**
   - En lisant les rapports `EP01-BENCHLAB-HOOK30-*` et les 10 recettes `medias/00000020/01_sources/motion_craft/*.recipe.json`, qu'est-ce qui a **vraiment** fonctionné dans la boucle réelle et qu'est-ce qui a freiné ou obligé à itérer (v1 -> v2 -> v3 human) ?
   - Le plafond `<= 6 000 octets` de `EffectiveStepSkill`, l'export `SKILL.md`, et `agent_registry` ont-ils montré des limites concrètes ?

4. **Arbitrage franc sur les pistes Marché 2026 :**
   - Évalue franchement chacune des 4 pistes suivantes (**À faire maintenant / Plus tard / À rejeter (over-engineering)**) en justifiant par le code :
     - **Piste A :** Exposer une façade **MCP native** légère par-dessus `agent_registry` (réutilisant les schémas v1 existants).
     - **Piste B :** Aller vers du **bidirectionnel Code <-> Canevas** (style Diffusion Studio) OU rester strictement sur **`sceneOverrides` séparés** (et pourquoi).
     - **Piste C :** Renforcer la **bibliothèque de recettes/scènes réutilisables paramétrées par variables** + boucle de vérification visuelle automatique (contact-sheet / check DOM).
     - **Piste D :** Rationaliser / unifier les moteurs créatifs qui se chevauchent + rembourser la dette de modularité (`motionCraftLive.svelte.ts`, `StudioFrameReviewView.svelte`, gros fichiers Rust).

5. **État sanitaire immédiat du dépôt :**
   - Résume factuellement ce que contiennent les **142 fichiers non commités** (catégories : production pilote `00000020`, skills, docs, `dist/`, code ?) et vérifie si le test terrain `LS3.1` est prêt à tourner sur le binaire compilé actuel ou s'il y a un prérequis manquant.

6. **Ta feuille de route recommandée (Top 3 + Anti-priorités) :**
   - Si tu étais aux commandes demain matin, quelles seraient les **3 actions exactes dans l'ordre** (avec taille estimée et bénéfice utilisateur concret), et quelles sont les **2 choses à NE PAS faire maintenant** ?

---

## 4. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton rapport dans :
`native/track-content-desktop/docs/architecture-review/THREE-PILLARS-LOCAL-OPINION.md`

Contraintes de format (pour une lecture fiable et rapide côté Cloud) :
- **Taille cible :** entre **6 Ko et 22 Ko** (dense, concret, zéro remplissage).
- **Preuves factuelles obligatoires :** cite les chemins exacts, fonctions/structs clés, tailles en octets ou constats des rapports `EP01-BENCHLAB-HOOK30-*` que tu as réellement lus.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud)`
  2. `## 1. Pilier 1 — État réel, fragilités & moteurs créatifs`
  3. `## 2. Pilier 2 — État réel des timelines & synchronisation`
  4. `## 3. Pilier 3 — Retour terrain EP01 BenchLab & limites Skills/Plans`
  5. `## 4. Arbitrage Marché 2026 (Tableau A / B / C / D)`
  6. `## 5. État sanitaire (142 fichiers dirty, plafonds, prêt pour LS3.1 ?)`
  7. `## 6. Top 3 Recommandations ordonnées & 2 Anti-priorités`
- **Interdictions strictes :** ne modifie aucun fichier de code source, ne touche à aucun fichier protégé, ne lance aucun `cargo build`/`test` ni `pnpm build`, et ne fais aucun `git commit`.
