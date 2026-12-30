# Brief d'Architecture Cloud -> Agent Local — Analyse de la Vidéo Melvynx (Workflow Montage IA, Treg, Zernio, Dev Browser) vs Track Content Desktop

- **Date :** 2026-12-30
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main @ 1dd5afee` (+ lot Motion Grammar / Skills `tc_v1.247.0` présent en working tree, `6/6 PASS` dans `backend/desktop/docs/motion-grammar-and-skills/IMPLEMENTATION-REPORT.md`)
- **Source analysée :** Melvynx — *« Le workflow de montage vidéo n°1 pour Claude vient de sortir »* (`https://youtu.be/FyKJ1v8P4A4`, 26 min, 6 étapes du script à la publication)
- **Mode demandé à l'agent local :** **LECTURE SEULE STRICTE + AVIS CRITIQUE INDÉPENDANT**
  - **Interdictions strictes :** aucune modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `.mjs`, `.json`), aucun `cargo build`/`test`/`clippy`, aucun `pnpm check`/`build`, **aucun `git commit`** (l'utilisateur gère ses commits personnellement).
  - **Seul fichier à créer :** `backend/desktop/docs/architecture-review/MELVYNX-WORKFLOW-AND-TREG-LOCAL-OPINION.md`

---

## 0. Contexte de la conversation utilisateur

L'utilisateur a soumis la vidéo complète de Melvynx en demandant d'identifier — après lecture réelle du code source de **Track Content Desktop** — quelles notions, pratiques, actions, outils ou détails méritent d'être absorbés dans le logiciel, en portant notamment une attention particulière aux outils tiers évoqués comme **Treg** (et par extension **Zernio** et **Dev Browser**).

L'utilisateur a laissé le Cloud faire une première sélection argumentée sur le code, puis demande maintenant **ton contre-avis indépendant d'agent local** avant toute décision d'implémentation. Tu as le droit et le devoir de **confirmer, nuancer ou contredire** chaque arbitrage Cloud preuves à l'appui (chemins exacts, lignes, tailles Gate 2, risques techniques ou produit).

---

## 1. Résumé factuel de la vidéo Melvynx & confrontation directe avec notre code

La vidéo présente un workflow en 6 étapes piloté par Claude Code / Codex autour d'une application locale (« studio » en side-chat) :
1. **Script & Outliers** : repérage d'outliers (2×–3× la moyenne d'un compte) via **Treg** + skills `Outlier` / `Remake`, ou rétro-ingénierie de la structure narrative sur 3–5 vidéos d'un créateur cible (ex. Ego) pour réécrire un autre sujet.
2. **Style & Banque de styles** : règles visuelles/rythmiques + **exemples réels** stockés dans un dossier de style ; capacité à décliner un même short en 6 styles.
3. **Prémontage sur transcription** : Whisper / ElevenLabs Scribe, coupe des silences/ratés, puis surlignage dans le studio local pour couper ou poser des directives de mise en scène (*« ici full-screen motion »*) avant d'animer, avec bouton **Envoyer à Claude**.
4. **Animations par passages + Moteur maison** : orchestrateur découpant le script en $N$ passages délégués à $N$ sub-agents, pré-rendu HTML/Chrome par petits clips + assemblage FFmpeg (~8,5 s vs 53 s HyperFrames / 106 s Remotion), puis optimisation périodique du moteur selon le type de vidéo.
5. **Relecture itérative & Mémoire du style** : rendu brouillon `720p` + validation sur les **2 premières minutes** avant de lancer toute une vidéo longue ; bouton 1-clic **Envoyer à Claude** sur les retours ; puis commande explicite **« Valide la vidéo, sauvegarde/mets à jour le style et lance la suivante »**.
6. **Publication automatisée** : **Treg** ou **Zernio** pour Instagram (ou compte développeur Meta officiel pour éviter les limites tiers), **API YouTube officielle** pour l'upload/planification, et **Dev Browser** (session navigateur dédiée YouTube Studio) pour les actions hors API comme les **A/B tests de miniatures/titres** (avec avertissement sur le respect des règles YouTube).

### 1.1 Ce que l'audit Cloud considère DÉJÀ PRÉSENT (ou supérieur) dans Track Content Desktop
Vérifié directement dans les fichiers du dépôt :
- **Side-chat local multi-abonnements (Claude Code, Codex, Antigravity) sans MCP externe :** `backend/desktop/src/local_chat/runner.rs` + `frontend/desktop-ui/src/lib/localChat.svelte.ts` (quotas, contexte projet en direct, relais de secours, Règle 90/10, bus universel `dragEntity.ts`).
- **Moteur rapide par segments pré-rendus + cache + FFmpeg parallèle :** `backend/desktop/src/editing_studio/native_export/mod.rs` (`span_compiler.rs`, `span_cache.rs`, `SpanCounts`, encodage matériel `probe_best_h264_encoder`, mixage audio parallèle via `std::thread::scope`) + `LiveScene` 60 fps éditable à la souris (`motion_craft.rs`, `motion_craft_presets.rs`, `dom-pre-render-audit.mjs`).
- **Brouillon rapide 720p sur 2 minutes max :** `backend/desktop/src/editing_studio/fast_preview.rs` impose déjà par défaut `1280×720 @ 30 fps`, `MAX_FAST_PREVIEW_SPAN_SEC = 120.0`, cuisson auto des `LiveScene` modifiées (`ensure_dirty_live_scenes_baked_for_composition`) et mesure audio par bus (`AudioBusMixReport`).
- **Revue vidéo & routage vers Plan / Skills / Gaps :** `VideoReviewCommentsPanel.svelte` possède déjà les 4 puces `ROUTE_CHIPS` (`Retouche`, `+ Skill Projet`, `+ Skill Chaîne`, `Gap Logiciel`) reliées à `active_planner.apply_review_batch` (`active_planner/review_batch.rs`), et `SkillsProposalsTab.svelte` + `capability_lab/skill_proposals.rs` gouvernent déjà les propositions d'évolution de skills.
- **Sessions navigateur isolées par chaîne (équivalent natif supérieur à Dev Browser) :** `backend/desktop/browser-runtime/`, `src/browser_agent_cli.rs`, `src/sites/browser_sessions.rs`, et `cef_session_id` déjà présent sur chaque chaîne dans `src/workspace_hub/mod.rs`.
- **Veille YouTube + Outliers + Patterns + OAuth YouTube isolé par chaîne :** `src/creators_radar/` (ratios d'outliers, Tri-Tier, `VideoPatternRecord` à 7 catégories), `src/channel_analytics/youtube_oauth.rs` (OAuth PKCE par chaîne `youtube-channel-oauth:{channel_id}`, Brand Accounts) et `src/channel_plan/published_link.rs`.

### 1.2 Ce que le Cloud propose d'ÉCARTER volontairement
1. **Pas de nouveau moteur « brouillon 720p / 2 min »** (`fast_preview.rs` + `native_export` `output_size`/`range_us` + `review_policy.rs` le font déjà).
2. **Pas d'abandon de `LiveScene` éditable** au profit de blocs HTML jetables fermés.
3. **Pas de couche « Style Packs » concurrente** à `NicheStyleProfile` / `DesignTokens` / `StyleVariation` (`niche_forge/store_skills.rs`) et `stage_worlds.rs`.
4. **Pas de dépendance externe à Dev Browser, Treg ou Zernio** (et aucun pilotage automatique risqué de YouTube Studio sans garde-fou humain `HumanGate`, ni logique de volume « 25 vidéos/jour » incompatible avec le positionnement AdSense haut RPM).

---

## 2. Les 4 pistes concrètes retenues par le Cloud (soumises à ton examen critique)

### Piste 1 — Pont 1-clic « Revue Vidéo & Script → Chat Copilote » (Chantier A.1)
- **Constat code :**
  - `frontend/desktop-ui/src/lib/dragEntity.ts` définit déjà `TcEntityKind` (`clip`, `time_range`, `script_passage`, `frame_capture`, `radar_video`, etc.) et `localChat.svelte.ts` expose `registerChatEntityHandler` (attache l'entité, passe en mode `studio`, ouvre `WorkPanel → Chat`, incrémente `focusComposerSeq`).
  - Pourtant, `VideoReviewCommentsPanel.svelte` (lignes 465–488) ne propose que `Demander les corrections →` et `Envoyer au Plan & Skills (N)`, sans bouton 1-clic vers le Chat.
  - De même, `TextScriptTab.svelte` (lignes 212–255) ne propose sur le passage sélectionné que `Scinder · Début · Visuels · Audio · Supprimer`, sans geste 1-clic pour envoyer un passage (coupe ou consigne de mise en scène pré-animation) vers `localChat`.
- **Proposition Cloud :** ajouter un bouton léger **« Envoyer au Chat (N) »** dans le pied de `VideoReviewCommentsPanel.svelte` (empilant timecodes, `targetClipId`, `body`, `annotatedProofPath ?? proof_path`) et un bouton **« ✦ Chat »** dans la barre d'actions de `TextScriptTab.svelte`.

### Piste 2 — « Golden Examples » concrets sur `NicheStyleProfile` + clôture « Valider & Proposer mise à jour du style » (Chantier A.2)
- **Constat code :** `niche_forge/mod.rs` et `niche_forge/store_skills.rs` stockent des règles textuelles/JSON (`DesignTokens`, `VisualGrammar`, `HookFormula`, `PacingRules`, jusqu'à 10 `StyleVariation`), mais **aucun exemple visuel réel de scène déjà validée**.
- **Proposition Cloud :** ajouter un champ borné `goldenExamples` (ex. 4 à 6 entrées max : capture PNG de référence + recette `LiveScene` réelle ou résumé structuré + note courte d'intention) sur `NicheStyleProfile`, épinglable depuis un clip réussi, et exposer une action de clôture **« Valider & proposer l'évolution du style »** passant par `capability_lab/skill_proposals.rs` / `SkillsProposalsTab.svelte` (Règle 90/10, validation humaine conservée).

### Piste 3 — La vraie leçon de **Treg / Zernio / Dev Browser** : Publication YouTube hybride + Multi-plateformes + « Outlier → Remake structuré » (Chantier B)
- **Constats code :**
  1. **Publication absente :** `channel_analytics/youtube_oauth.rs` se limite aux scopes lecture seule (`youtube.readonly yt-analytics.readonly`), et `channel_plan/published_link.rs` ne relie qu'un lien déjà publié à la main.
  2. **Trou multi-plateformes (cas d'usage Treg) :** `channel_analytics/mod.rs` verrouille `AnalyticsPlatform` à `youtube | tiktok` (`1 chaîne = 1 plateforme`), `creators_radar/store_tiktok.rs` ne fait que de l'épinglage manuel oEmbed sans vues ni ratio d'outlier, et **Instagram Reels** n'existe nulle part.
  3. **Trou « Outlier → Remake narratif » :** `CreatorsRadarView.svelte` dispose de `sendToChannelPlan(video)` et `produce(video)`, mais pas encore d'un flux structuré qui déconstruit un outlier (ou 3–5 vidéos d'un créateur suivi via `VideoPatternRecord`) en **brief de Remake original** (hook + packaging + structure narrative transférée sur un nouveau sujet).
- **Proposition Cloud :**
  1. **Module `src/channel_publish/` API-first (YouTube d'abord) :** scope `youtube.upload` opt-in par chaîne (sans casser les jetons analytics existants), upload résumable en **Privé / Planifié** sous `HumanGate` explicite, poussée titre/description/chapitres/miniature/`.srt` (`auto_captions.rs`), contrôle déclaration contenu synthétique, puis liaison automatique dans `channel_plan/published_link.rs`.
  2. **Pont CEF A/B Tests (remplace Dev Browser sans risque TOS) :** bouton 1-clic ouvrant `studio.youtube.com/video/<video_id>/edit` dans la session CEF dédiée de la chaîne (`cef_session_id` + `sites/browser_sessions.rs`) avec le dossier des variantes de miniatures prêt à glisser à la main.
  3. **Question ouverte sur le périmètre Treg (Instagram / TikTok / Outlier→Remake) :** faut-il réellement ouvrir Instagram Reels + connecteur de publication externe (Meta Graph API / webhook optionnel) maintenant, ou se limiter d'abord à **YouTube + Outlier→Remake** pour éviter la dispersion ?

### Piste 4 — Parallélisation « Orchestrateur → N rendus `LiveScene` hors-composition → Commit atomique » + micro-télémétrie `native_export` (Chantier C)
- **Constat code :** `motion_craft.rs` permet déjà `insert_on_timeline: false` avec cache SHA-256 indépendant et `DomPreRenderAudit`, mais l'insertion de $N$ scènes reste séquentielle sur la `Composition`. Côté `native_export/mod.rs`, `NativeRenderOutcome::receipt()` logue déjà `SpanCounts`, sans encore exposer les durées (`elapsedMs`) par phase (probe / OSR / FFmpeg / audio / assemble).
- **Proposition Cloud :** primitive de rendu/commit par lot hors-composition → validation DOM → 1 seul commit atomique sur la timeline (zéro course SQLite), + durées par phase dans le reçu `native_export` pour alimenter `capability_lab` si un goulot apparaît.

---

## 3. Les 7 questions précises pour ton avis critique local

Inspecte librement les fichiers réels concernés (`VideoReviewCommentsPanel.svelte`, `TextScriptTab.svelte`, `dragEntity.ts`, `localChat.svelte.ts`, `niche_forge/*`, `creators_radar/*`, `CreatorsRadarView.svelte`, `channel_analytics/youtube_oauth.rs`, `channel_plan/published_link.rs`, `motion_craft.rs`, `native_export/mod.rs`, `fast_preview.rs`, `active_planner/review_batch.rs`, `capability_lab/skill_proposals.rs`, `workspace_hub/mod.rs`, `connections_hub/*`) et réponds franchement à ces 7 points :

1. **Verdict global sur la vidéo Melvynx & les arbitrages Cloud :**
   - Y a-t-il une notion ou un détail pratique de la vidéo que le Cloud a **raté ou mal jugé** (soit sous-estimé, soit surestimé) ?
   - Confirmes-tu que `fast_preview.rs`, `native_export/mod.rs`, `review_batch.rs` et `SkillsProposalsTab.svelte` couvrent déjà réellement ce que le Cloud a écarté, ou y a-t-il un défaut caché / une couture cassée dans l'un de ces modules ?

2. **Zoom spécifique sur « Treg » (et Zernio / Dev Browser) :**
   - Comment juges-tu le besoin couvert par **Treg** dans la vidéo (veille outliers Instagram/TikTok + remake + publication sociale) au regard de l'architecture réelle de `creators_radar`, `workspace_hub` (`1 chaîne = 1 plateforme`) et `channel_analytics` ?
   - Que faut-il **vraiment** faire dans Track Content Desktop autour de Treg / Instagram / TikTok / publication :
     - (a) rester 100 % natif API officielle (YouTube d'abord, puis Meta Graph API si besoin) ?
     - (b) intégrer un flux natif **Outlier → Remake** (1 vidéo outlier ou 3–5 vidéos d'un créateur) ?
     - (c) est-ce pertinent maintenant ou prématuré par rapport à la production réelle d'épisodes ?

3. **Évaluation technique de la Piste 1 (Pont 1-clic Revue Vidéo & Script → Chat Copilote) :**
   - Vérifie le câblage exact entre `VideoReviewCommentsPanel.svelte`, `TextScriptTab.svelte`, `dragEntity.ts` et `localChat.svelte.ts` (tailles Gate 2, comportement si le Chat est fermé ou occupé / `queuedTurn`, risque de doublon avec `Demander les corrections →` ou `Envoyer au Plan & Skills`).
   - Faut-il ajouter un `TcEntityKind` dédié (ex. `review_comment`) ou réutiliser les types existants ? Et quid des consignes de mise en scène posées directement sur un passage de script avant animation ?

4. **Évaluation technique de la Piste 2 (`goldenExamples` sur `NicheStyleProfile` + « Valider & Mémoriser le Style ») :**
   - Vérifie `niche_forge/mod.rs`, `store_skills.rs`, `compiler.rs`, `active_planner/skill_resolver.rs` et le plafond strict `<= 6 000 octets` de `EffectiveStepSkill` (et `<= 4 096 octets` de `agent resolve`).
   - Où et comment stocker des exemples visuels réels sans exploser les budgets de contexte ni toucher au fichier protégé `src/storage/mod.rs` ? Comment relier proprement la clôture d'épisode à `skill_proposals.rs` ?

5. **Évaluation technique de la Piste 3 (Publication YouTube API v3 + Pont CEF A/B tests) :**
   - Vérifie `youtube_oauth.rs` (gestion des scopes, Google OAuth *Testing* mode / 7 jours, quotas YouTube Data API v3 pour `videos.insert` = 1 600 unités/upload sur 10 000/jour, risque de vérification d'app Google pour le scope `youtube.upload` en mode non vérifié où les vidéos uploadées peuvent être verrouillées en Privé par Google !).
   - Ce détail de conformité Google OAuth (`youtube.upload` sur app non auditée = blocage en Privé uniquement jusqu'à audit Google) change-t-il l'architecture recommandée (ex. upload en brouillon Privé + ouverture directe CEF YouTube Studio pour finaliser/publier + A/B test) ?

6. **Évaluation technique de la Piste 4 (Parallélisation `LiveScene` hors-composition + télémétrie `native_export`) :**
   - Vérifie dans `motion_craft.rs` (`run_scene_engine`, `SceneJobDir`, `studio-motion-craft-render.mjs`, `save_baked_live_scenes`) et `workspace_leases` si des rendus parallèles headless Edge/CEF posent des risques RAM/CPU/verrous sur le poste Windows (8 cœurs / 32 Go RAM) et si le gain vaut la complexité aujourd'hui.
   - Vérifie aussi `native_export/mod.rs` pour une micro-télémétrie par phase (`elapsedMs`).

7. **Tableau décisionnel franc, Top 3 ordonné & 2 Anti-priorités :**
   - Classe chaque piste (`À faire maintenant / Plus tard / À rejeter`) avec justification chiffrée (taille estimée, impact quotidien réel, risques Gate 2 / fichiers protégés).
   - Indique clairement l'ordre exact que tu recommandes si on lance l'implémentation après ta revue.

---

## 4. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton rapport dans :
`backend/desktop/docs/architecture-review/MELVYNX-WORKFLOW-AND-TREG-LOCAL-OPINION.md`

Contraintes de format :
- **Taille cible :** entre **8 Ko et 24 Ko** (dense, concret, zéro remplissage).
- **Preuves factuelles obligatoires :** tague tes constats (`[E]` code vérifié, `[B]` comportement/limite runtime, `[C]` contradiction argumentée avec le Cloud, `[R]` risque réel, `[K]` taille Gate 2 / fichier protégé) avec chemins et numéros de lignes exacts.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud)`
  2. `## 1. Vérification des modules supposés « déjà faits » (angles morts ou coutures)`
  3. `## 2. Zoom Treg, Zernio, Dev Browser & Multi-plateformes (Instagram / TikTok / YouTube)`
  4. `## 3. Audit Piste 1 — Pont 1-clic Revue & Script → Chat Copilote`
  5. `## 4. Audit Piste 2 — Golden Examples & Mémoire de Style (budgets ≤ 6 Ko / ≤ 4 Ko)`
  6. `## 5. Audit Piste 3 — Publication YouTube Hybride (OAuth, quotas, verrou Privé Google, pont CEF)`
  7. `## 6. Audit Piste 4 — Parallélisation LiveScene & Micro-télémétrie native_export`
  8. `## 7. Tableau décisionnel final, Top 3 ordonné & 2 Anti-priorités`
- **Rappel des interdictions strictes :** 0 fichier de code source modifié, 0 build `cargo`/`pnpm`, **0 `git commit`**.
