# Contre-Avis Critique Local — Workflow Melvynx (Treg, Zernio, Dev Browser) vs Track Content Desktop

- **Date :** 2026-12-30 · **Auteur :** Agent Local (lecture seule stricte, `0` edit source, `0` build/test, `0` commit)
- **Base :** `main @ 2a5d7d1a` (lot Motion Grammar / Skills `tc_v1.247.0` au-dessus de `1dd5afee`)
- **Preuves :** `[E]` code vérifié · `[B]` comportement/limite runtime · `[C]` contradiction Cloud · `[R]` risque · `[K]` Gate 2 (`200 KiB` Rust / `45 KiB` UI v2, `Invoke-MaintenanceGate.ps1:170-177`) ou fichier protégé. Chemins relatifs à `backend/desktop/src/` sauf préfixe `ui/` (`frontend/desktop-ui/src/`).

---

## 0. Verdict global franc (Accord / Désaccord avec le Cloud)

**Accords confirmés**
1. **Rejet de Treg, Zernio et Dev Browser :** Treg est pay-per-call à solde prépayé par carte après ~1 $ d'essai — contraire à `0 € / 0 carte` (`memory/agents/02-budget-automatisation.md:10-12`) `[R]`. Zernio (ex-*Late*) offre 2 comptes gratuits puis 6 $/compte/mois : dépendance tierce dès la 3ᵉ chaîne `[R]`. Dev Browser viole `CEF/WebView2 intégrés uniquement` (`memory/agents/07-logiciel-de-bureau.md:106`), alors que 32 sessions CEF isolées par chaîne existent via `ChannelRecord.cef_session_id` (`workspace_hub/mod.rs:172`, `sites/browser_sessions.rs:7,46-56`) `[E]`.
2. **Supériorité de `LiveScene` et `NicheStyleProfile` :** abandonner `LiveScene` (`motion_craft.rs`) pour du HTML fermé jetable, ou dupliquer `NicheStyleProfile` qui supporte déjà 10 `StyleVariation` (`niche_forge/store_skills.rs:149-185`), serait une régression `[E]`.
3. **Priorité à la Piste 1 :** le bus `dragEntity.ts` + `localChat.svelte.ts` est prêt ; gain quotidien immédiat.

**Désaccords & angles morts majeurs (`[C]`)**
1. **`[C]` 4 coutures cassées dans les modules dits « déjà faits » (§1) :** `fast_preview.rs` omet textes/effets/OSR et ne crée pas de `studio_versions` ; `review_batch.rs` laisse `infer_phase_from_tag` mort (`#[allow(dead_code)]`, `l.53`) et force `"assembly"` (`l.253,279`) ; `skill_proposals.rs:351-389` change seulement le `status` sans appliquer de diff ; `channel_plan/store_items.rs:552-633` gère déjà l'outlier sur 1 vidéo, pas la synthèse multi-vidéos (3–5).
2. **`[C]` Consignes pré-animation sous-estimées :** dans `TextScriptTab.svelte:198-203`, `.passage-text` édite `narration_text` directement ; interdit d'y mettre des directives de mise en scène (`07-logiciel-de-bureau.md:72`) `[E][R]`.
3. **`[C]` Rectification YouTube API v3 (§5) :** Google a **abrogé le 2 nov. 2026** le verrou `private` du 28 juil. 2020 et mis `videos.insert` dans un bucket dédié (**100/j, 1 unité**). Trois vrais pièges le remplacent : défaut `public` si `privacyStatus` est omis `[R]`, scope sensible `youtube.upload` sur app *In production* non vérifiée (`connections_hub/guides.rs:117`) `[R]`, et rejet des dates futures par `published_link.rs:68-71` `[E]`.
4. **`[C]` Rejet du rendu parallèle multi-Edge `LiveScene` (§6) :** contention CPU/QuickSync/RAM sur 8 cœurs / 32 Go sans GPU dédié (`07-logiciel-de-bureau.md:124`) et `motion_craft.rs` déjà à **`129,91 KiB`** (`133 028` o, watchlist Gate 2) `[K][R]`.

---

## 1. Vérification des modules supposés « déjà faits » (angles morts ou coutures)

| Module | Réellement couvert (`[E]`) | Couture cassée / angle mort (`[E]/[B]/[R]`) |
|---|---|---|
| `editing_studio/fast_preview.rs` (`32,23 KiB`) `[K]` | `MAX_FAST_PREVIEW_SPAN_SEC = 120.0` (`l.17,413`), `1280×720@30` (`l.35-44`), auto-bake `LiveScene` (`l.514-519`), `AudioBusMixReport` (`l.59-69,250-405`). | **1.** `run_fast_preview` (`l.554-592`) n'assemble que `video_clips`, `image_clips`, `audio_clips` en `overlay=0:0` : **`text_clips`, zoom/crop/vitesse, LUTs, transitions et calques OSR absents** `[E][B]`. **2.** Écrit hors `studio_versions` (`l.436-455`) : non commentable dans `VideoReviewCommentsPanel` `[B]`. Pour une vraie revue 720p/2 min : `execute_native_unified_render` (`native_export/mod.rs:212`) avec `range_us` + `output_size` + création de version. |
| `editing_studio/native_export/mod.rs` (`23,96 KiB`) `[K]` | `SpanCache` SHA-256 (`l.309,439-461`), `worker_count = (cores/3).clamp(2,4)` (`l.607-609`), `scene_worker_count = (cores/4).clamp(1,2)` (`l.612-614`), audio en `thread::scope` (`l.319-333`). | `NativeRenderOutcome::receipt()` (`l.96-112`) logue `SpanCounts` et `loudness`, **0 `elapsedMs` par phase** (`probe`, `spans`, `audio`, `assemble`), alors que chaque segment mesure déjà sa durée (`l.456`) `[E]`. |
| `active_planner/review_batch.rs` (`23,07 KiB`) `[K]` | 4 routes (`timeline_fix`, `project_skill`, `niche_skill`, `software_gap`), timecodes `[A → B]`, `target_clip_id`, `annotated_proof_path` (`l.154-331`). | `infer_phase_from_tag` (`l.52-59`) est `#[allow(dead_code)]`, **jamais appelée**. `VideoReviewCommentsPanel.svelte:49-52` n'envoie pas `phase` ; `review_batch.rs:253,279` retombe sur `.unwrap_or("assembly")` même pour `[audio]`, `[visual]` ou `[fact_check]` `[E][R]`. |
| `capability_lab/skill_proposals.rs` (`15,20 KiB`) + `SkillsProposalsTab.svelte` (`8,04 KiB`) `[K]` | Table `capability_skill_proposals` auto-initialisée (`l.20-38`), filtres + télémétrie `agent resolve`/`LiveScene` (`SkillsProposalsTab.svelte:37-52`). | `decide_skill_proposal` (`l.351-389`) ne fait que `UPDATE ... SET status=?1, reviewer_note=?2` (`l.371-374`). **Approuver/Marquer appliquée ne modifie aucun style ni skill** `[E][B]`. |

---

## 2. Zoom Treg, Zernio, Dev Browser & Multi-plateformes (Instagram / TikTok / YouTube)

Dans Melvynx (`Melvynx/video-agent-skills`), Treg sert au volume vertical court (scraping vues Instagram/TikTok pour outliers ≥ 3× la médiane + publication tierce). Notre architecture repose sur 3 invariants :
1. **`1 chaîne = 1 plateforme` (`youtube | tiktok`) :** `ChannelRecord.platform` (`workspace_hub/mod.rs:170`) et `AnalyticsPlatform` (`channel_analytics/mod.rs:42-77`) rejettent toute autre valeur ; **Instagram n'existe nulle part** `[E]`. La liaison `ChannelNicheBinding` / `ChannelParentBinding` (`workspace_hub/mod.rs:107-153`, `channel_analytics/mod.rs:141-151`) permet déjà de partager une niche entre une chaîne YouTube et une chaîne TikTok `[E]`.
2. **TikTok sans scraping :** `creators_radar/store_tiktok.rs:1-4,18-115` épingle via oEmbed avec `is_short=1`, `view_count=0`, `outlier_ratio=0.0` ; `reference_pack.rs` exclut les shorts `[E][B]`. Analytics via CSV officiel TikTok Studio (`channel_analytics/tiktok_csv.rs`) `[E]`.
3. **Outlier → Plan déjà présent à 60 % sur YouTube :** `+ Plan Chaîne` (`ui/components/production/CreatorsRadarView.svelte:75-81`) appelle `create_item_from_video` (`channel_plan/store_items.rs:552-633`) qui importe déjà `outlier_ratio` et 3 `VideoPatternRecord` `[E]`. En revanche, `produce(video)` (`l.83-86`) émet `'creators-radar-produce'`, événement **sans aucun `addEventListener` dans `ui/`** (bouton mort) `[E][R]`.

**Réponses franches :**
- **(a) 100 % natif API officielle + CEF :** **OUI.** YouTube Data API v3 + CEF suffisent à 0 € sans carte. Si Instagram devient un vrai besoin, seule **Meta Graph API** officielle (`instagram_content_publish`, gratuite mais avec revue Meta) est envisageable — jamais Treg ni Zernio.
- **(b) Flux natif `Outlier / Créateur → Brief Remake` :** **OUI sur YouTube.** Brancher le bouton `Produire` mort et étendre `create_item_from_video` pour accepter **1 outlier ou 3–5 vidéos d'un même `creator_id`** (`StudyCreatorBundle`, `niche_forge/mod.rs:146-151`) : structure d'actes + hook + packaging transférés sur un sujet original (compatible AdSense haut RPM).
- **(c) Maintenant ou prématuré ?** Instagram Reels / scraping TikTok / multi-post = **prématuré** ; réparer `Produire` + Brief Remake YouTube = **pertinent** juste après les Pistes 1–2.

---

## 3. Audit Piste 1 — Pont 1-clic Revue & Script → Chat Copilote

**Tailles Gate 2 (`[K]`, plafond UI `45 KiB` / Rust `200 KiB`) :** `VideoReviewCommentsPanel.svelte` `26,43 KiB` (802 l., marge `18,57 KiB`) · `TextScriptTab.svelte` `15,22 KiB` (497 l., marge `29,78 KiB`) · `dragEntity.ts` `11,45 KiB` (369 l.) · `localChat.svelte.ts` `29,69 KiB` (820 l., marge `15,31 KiB`) · `local_chat/runner.rs` `51,28 KiB`. `studio.svelte.ts` et `state.svelte.ts` : **0 edit** (`app.openWorkPanelTab('home')` déjà câblé, `localChat.svelte.ts:234,240`).

**Câblage & pièges runtime (`[E]/[B]/[R]`) :**
- **Chat fermé/froid :** `sendEntityToChat(entity, { openPanel: true, mode: 'studio', promptText })` (`dragEntity.ts:321-333`) passe par `registerChatEntityHandler` (`localChat.svelte.ts:226-243`) ou `pendingChatQueue` (`dragEntity.ts:266,329`), bascule en mode `studio`, attache le jeton `[@prefix:id]`, ouvre le panneau Chat et incrémente `focusComposerSeq`.
- **Chat occupé (`streaming === true`) :** `attachEntity` (`localChat.svelte.ts:666-688`) n'interrompt rien ; valider le brouillon utilise `queuedTurn` (`l.127,751`, **slot unique**, dépilé à `chat.stream.done` `l.339-343`) `[E][B]`.
- **Plafond dur de 12 entités côté Rust :** `compose_turn_prompt_with_brief` (`local_chat/runner.rs:479-483`) fait `entities.iter().take(12)` et coupe chaque JSON à **`900` car.** ! Au-delà de 12 remarques cochées, les suivantes sont **silencieusement ignorées** `[B][R]`. De plus, `setDraftText` (`localChat.svelte.ts:702-710`) retire toute entité dont le jeton disparaît du texte. **Conclusion :** pré-remplir le brouillon sans auto-envoyer et borner/avertir si `selectedCount > 12`.
- **Zéro doublon :** `Demander les corrections →` (`ui/lib/videoReviewActions.ts:452-472`) fige un lot Avant/Après ; `Envoyer au Plan & Skills` (`VideoReviewCommentsPanel.svelte:44-68`) mute plan/skills/gaps ; `Envoyer au Chat (N)` gère l'itération live avec `annotatedProofPath ?? proof_path` (`l.191`).

**Type d'entité & Script :**
- **Ajouter `'review_comment'`** (préfixe `'review'`, label `'Remarque'`) dans `TcEntityKind` (`dragEntity.ts:12-69`, ~180 o) pour conserver `{ versionId, categoryTag, targetClipId, isGlobal, route }` en `< 450` car. JSON (`< 900` car.) `[E]`.
- **`TextScriptTab.svelte:213-255` :** ajouter `✦ Chat` dans `.passage-actions` (type `'script_passage'`, `mode: 'studio'`). La consigne de mise en scène (*« full-screen motion »*) va dans le compositeur Chat (routée vers `storyboard`/`timeline`), **jamais** dans `.passage-text` (`l.198`) qui altérerait `narration_text` (`07-logiciel-de-bureau.md:72`) `[R]`.

---

## 4. Audit Piste 2 — Golden Examples & Mémoire de Style (budgets ≤ 6 Ko / ≤ 4 Ko)

**Budgets & fichiers protégés (`[E]/[K]`) :**
- `MISSION_BUDGET_BYTES = 6_000` (`active_planner/mod.rs:54`) s'applique au **`MissionPacket` complet** (`active_planner/mission.rs:250-321`). `NicheSkillRecord.parameters` accepte `8 Ko` (`niche_forge/store_skills.rs:822-825`) et passe dans `EffectiveStepSkill` (`active_planner/skill_resolver.rs:147-156`) : dépasser `6 000` o déclenche `fit_budget` qui **dépile `global_skill_hints[1..]`, tronque `parameters` puis efface `avoid_rules` et `niche_skill.rules`** `[E][R]`.
- `MAX_RESPONSE_BYTES = 4_096` (`agent_registry/resolve.rs:15,333-373`) est mesuré en **JSON indenté** (`to_string_pretty`, `l.334`) : une réponse réelle pèse déjà **`2 838` o** (`IMPLEMENTATION-REPORT.md:107`). Y injecter des exemples provoquerait `truncated: true` `[E][R]`.
- **`storage/mod.rs` intact (`[K]`) :** `niche_forge/store.rs:17-71,142-175` est auto-migré via `ensure_style_profile_columns` (`PRAGMA table_info` + `add_column`). Tailles saines : `mod.rs` `12,19 KiB`, `store.rs` `24,71 KiB`, `compiler.rs` `27,93 KiB`, `store_skills.rs` `39,45 KiB` `[K]`.

**Architecture 2-niveaux recommandée :**
1. **Disque (hors contexte LLM) :** `frame.png` + `recipe.json` nettoyé sous `%USERPROFILE%\.track-content\TrackContent\Desktop\niche-golden-examples\<channel_id>\<example_id>\` (scope chaîne, hors `project/`).
2. **SQLite (`niche_style_profiles.golden_examples_json`, max 6) :** index léger `{ exampleId, title, intentTag, component, presetId, pngPath, recipePath, note }` (`< 2,4 Ko`).
3. **Budgets préservés :** `golden_example_ids: Vec<String>` (`< 110` o) dans `MissionStyleHints` (`active_planner/mod.rs:189-201`), **0 octet** dans `parameters` et `agent resolve`, + commande CLI `niche-forge style golden-show <id>` à l'étape 13 (`compiler.rs:124-130`).
4. **Clôture « Valider & Mémoriser » câblée :** relier l'étape 17 (`compiler.rs:148-153,242-251`) à `create_skill_proposal` (`skill_proposals.rs:251`), et ajouter `structured_patch_json` + `apply_skill_proposal` pour que `SkillsProposalsTab.svelte` applique réellement les ajouts approuvés (Règle 90/10 effective).

---

## 5. Audit Piste 3 — Publication YouTube Hybride (OAuth, quotas, verrou Privé Google, pont CEF)

**Code existant (`channel_analytics/youtube_oauth.rs`, `17,43 KiB`) `[E][K]` :** scopes strictement `.readonly` (`l.34-35`, test unitaire `l.464`), Keyring isolé `youtube-channel-oauth:{channel_id}` (`l.74-76`), garde anti-croisement Brand Account (`ensure_identity_fits`, `l.211-237`). Réutilise le `client_secret_*.json` Google Drive (`l.103-119`), et `connections_hub/guides.rs:117` conseille de passer l'app *In production* (évite l'expiration 7 j du mode *Testing*).

**Rectification factuelle Google API v3 (`[C]/[B]`) :**
- **Verrou `private` abrogé le 2 novembre 2026** (*YouTube Data API v3 Revision History*) : un projet non audité peut désormais publier hors `private` ; **omettre `status.privacyStatus` met la vidéo en `public` par défaut !**
- **Quotas restructurés :** `videos.insert` est dans un **bucket dédié : 100 appels/j (1 unité/appel)**. `thumbnails.set` (`50`), `videos.update` (`50`) et `captions.insert` (`400`) restent sur le pool général de `10 000/j`.

**3 vrais pièges à blinder (`[R]/[E]`) :**
1. **Scope sensible `youtube.upload` (`[R]`) :** sur app *In production* non vérifiée (`guides.rs:117`), `youtube.upload` peut déclencher *« This app is blocked »* hors propriétaire GCP. **Ne jamais modifier `YOUTUBE_ANALYTICS_SCOPES`** : créer une entrée Keyring séparée `youtube-channel-upload-oauth:{channel_id}` (opt-in par chaîne).
2. **Défaut `public` (`[R]`) :** forcer `status.privacyStatus = "private"` (ou `private` + `publishAt` sous `HumanGate`), `selfDeclaredMadeForKids: false`, et lier `containsSyntheticMedia` à `synthetic_disclosure_checked` (`niche_forge/compiler.rs:469-473`).
3. **Dates futures refusées (`[E][C]`) :** `channel_plan/published_link.rs:68-71` rejette `publishedAtMs > now + 24h`, et `store_items.rs:314-319` exige `linked_project_id`. Pour une vidéo planifiée à `J+3` : stocker `publishedExternalId`/`publishedUrl` avec `publishedAtMs = None` et `status = "scheduled"`, puis laisser `channel_analytics/sync.rs` dater la publication réelle.

**Verdict architecture :** le modèle hybride **API `private` (+ `.srt` `auto_captions.rs` + miniature n°1) + bouton 1-clic CEF `studio.youtube.com/video/<id>/edit`** (session `cef_session_id`, 0 automatisation DOM) reste optimal car l'API v3 ignore A/B tests miniatures/titres, mid-rolls AdSense, auto-certification et écrans de fin.

---

## 6. Audit Piste 4 — Parallélisation LiveScene & Micro-télémétrie native_export

**Pourquoi REJETER la parallélisation multi-Edge `LiveScene` (`[E]/[R]/[K]`) :**
1. **Coût lourd par process :** `run_scene_engine` (`motion_craft.rs:1539-1603`) + `studio-motion-craft-render.mjs:165-340` créent un profil temporaire, lancent un Edge/Chrome headless CDP, exécutent `runDomPreRenderAudit` (4 instants), puis capturent PNG base64 frame/frame vers `ffmpeg` (`h264_qsv`).
2. **Contention matérielle (8 cœurs / 32 Go / 0 GPU dédié, `07-logiciel-de-bureau.md:124`) :** `native_export/mod.rs:612-614` bride déjà à `scene_worker_count() = 2`. Lancer `6–10` `craft-render` simultanés sature CPU/iGPU QuickSync et provoque des timeouts `__tcReady > 10 s` (`studio-motion-craft-render.mjs:193-206`) `[R]`.
3. **Découplage déjà présent & watchdog Gate 2 (`[E]/[C]/[K]`) :** `save_motion_craft_clip_recipe_only` (`motion_craft.rs:2315`) pose une recette sans Edge ; `ensure_dirty_live_scenes_baked_with_progress` (`l.2739-2820`) + `save_baked_live_scenes` (`l.2655-2735`) exécutent **1 commit atomique** avec réessai sur `latest.revision`, sérialisé par `LeaseScopeKind::TimelineAll` (`workspace_leases/mod.rs:15,37`). `motion_craft.rs` atteint **`129,91 KiB`** (watchlist Gate 2) : ne pas l'alourdir (tout futur batch de recettes ira dans `motion_craft_batch.rs`).

**Pourquoi ACCEPTER la micro-télémétrie `native_export` :** `native_export/mod.rs` pèse `23,96 KiB` `[K]`. Chronométrer `probe_assets`, `render_spans`, `audio`, `assemble` dans `Export::run` (`l.291-368`) pour exposer `timingsMs` dans `receipt()` (`l.96-112`) = ~35 lignes (`< 1,2 Ko`), conforme à *« Mesure avant promesse »* (`07-logiciel-de-bureau.md:120-124`).

---

## 7. Tableau décisionnel final, Top 3 ordonné & 2 Anti-priorités

| Chantier | Verdict | Impact Gate 2 (`[K]`) | Protégés | Justification |
|---|---|---|---|---|
| **Piste 1** — `Envoyer au Chat (≤12)` + `✦ Chat` + `'review_comment'` | **À faire maintenant** | `+2,5 Ko` UI (`26,4 / 15,2 / 11,5 KiB`) | 0 | Gain immédiat revue/script → copilote sans altérer `narration_text`. |
| **Coutures §1** — `infer_phase_from_tag` (`review_batch.rs`) + `timingsMs` (`native_export/mod.rs`) | **À faire maintenant** | `+1,8 Ko` Rust (`23,1 / 24,0 KiB`) | 0 | Corrige le routage `"assembly"` forcé et instrumente l'export réel. |
| **Piste 2 (2-niveaux)** — `goldenExamples` disque + index SQLite + `apply_skill_proposal` | **À faire maintenant** | `+7–9 Ko` Rust (`store_skills` `39,5`, `skill_proposals` `15,2 KiB`) | 0 (`storage/mod.rs` intact) | Ancre le style sans polluer `6 Ko / 4 Ko` ; rend `SkillsProposalsTab` actif. |
| **Piste 3A** — Brief Remake (`1` ou `3–5` vidéos) + `src/channel_publish/` YouTube hybride | **Plus tard** *(après 1–2 épisodes)* | `~18–25 KiB` nouveau module + `+4 Ko` | 0 | Fort en cadence de publication ; secondaire tant que la prod tourne peu. |
| **Piste 3B** — Instagram Reels, Treg, Zernio, scraping TikTok | **À rejeter** *(Meta API seule si besoin futur)* | N/A | N/A | Hors `0 € / 0 carte`, hors `1 chaîne = 1 plateforme`, hors focus haut RPM. |
| **Piste 4A** — Rendu parallèle de `N` `LiveScene` Edge headless | **À rejeter** | Évite de gonfler `motion_craft.rs` (`129,91 KiB`) | 0 | Contention QuickSync/CPU ; l'auto-bake atomique existe déjà. |

**Top 3 ordonné :**
1. **Lot 1 :** Piste 1 (`'review_comment'` dans `dragEntity.ts`, `Envoyer au Chat (N ≤ 12)` dans `VideoReviewCommentsPanel.svelte`, `✦ Chat` non destructif dans `TextScriptTab.svelte`) + brancher `infer_phase_from_tag` (`review_batch.rs:253,279`) + `timingsMs` (`native_export/mod.rs:96`). *(Optionnel : revue 720p/2 min via `execute_native_unified_render` + `studio_versions` plutôt que `fast_preview.rs`.)*
2. **Lot 2 :** Piste 2 en 2 niveaux (`niche-golden-examples/` + `golden_examples_json` auto-migré dans `niche_forge/store.rs`, `0` octet lourd dans `MissionPacket`/`resolve`) + `structured_patch_json` / `apply_skill_proposal` dans `skill_proposals.rs`.
3. **Lot 3 :** réparer `Produire` (`CreatorsRadarView.svelte:83`) en Brief Remake (`1 outlier` ou `3–5 vidéos`), puis `src/channel_publish/` YouTube (`youtube-channel-upload-oauth:{channel_id}`, `privacyStatus: "private"` forcé, `publishedAtMs = None` si `scheduled`, pont CEF `cef_session_id`).

**2 Anti-priorités absolues :**
1. **Zéro Treg / Zernio / Dev Browser / chantier Instagram maintenant** (budget `0 €`, navigateurs intégrés uniquement, focus YouTube long-form).
2. **Zéro parallélisation multi-Edge dans `motion_craft.rs` (`129,91 KiB`)** sur 8 cœurs sans GPU dédié.
