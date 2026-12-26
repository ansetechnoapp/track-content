# Brief d'Architecture Cloud -> Agent Local — Pool Vidéo IA 0 € Monétisable, Planification A-roll/B-roll & Évaluation Google Colab MCP

- **Date :** 2026-12-26
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `f254d2a7` · 1 694 fichiers suivis · `dirtyCount: 0` · `snapshotSha256: 582ba8334b5fec65dedd9918c397eec60517c299ff8a327c30c0d4a329e961c6`
- **Mode demandé à l'agent local :** **LECTURE SEULE + RÉFLEXION CRITIQUE D'ARCHITECTURE** (aucune modification de code source, aucun build Cargo/pnpm, aucun commit Git — seul fichier à créer : `native/track-content-desktop/docs/architecture-review/AI-VIDEO-POOL-AND-PLAN-LOCAL-OPINION.md`).

---

## 0. Objectif de cette consultation

L'utilisateur vise une **organisation, structure et architecture à 100 % propre** — zéro bricolage, zéro dette de maintenance, zéro duplication de schémas — autour d'un besoin précis :

1. **Objectif produit (Monétisation YouTube/AdSense & Multi-chaînes) :** ne **jamais** faire des vidéos 100 % IA (risque *Inauthentic Content* YPP), mais sécuriser un **apport quotidien fiable de 5 à 15+ clips vidéo IA 0 €** (sans carte bancaire, exploitable depuis Cotonou / `WAT = UTC+1`, politique **0 € · Zéro IA Locale**) uniquement pour **quelques A-roll héros et B-roll clés par épisode** (typiquement **4 à 8 clips / épisode**, cap strict `<= 20 %` de la durée visuelle), le reste demeurant natif (`LiveScene / Motion Craft`, `Plateau 2.5D`, `Frame & Design Parallaxe`, archives réelles Wikimedia/NASA/Internet Archive).
2. **Décision en amont dans le Plan de Montage :** savoir **dès le plan de montage** (*avant* toute génération) quels beats précis reçoivent un **A-roll IA** ou un **B-roll IA**, à quel timecode, avec quelle méthode (`first_frame_i2v`, `start_end_i2v`, `text_to_video`), quel moteur 0 € commercialement sûr, et quelles vérifications automatiques verrouillent la monétisation.
3. **Évaluation franche de Google Colab MCP :** l'utilisateur a également évoqué **Google Colab MCP** comme piste possible de calcul GPU gratuit à distance (0 IA locale sur son PC).

**Consigne clé :** tu as le droit — et même le devoir — de **contredire l'avis Cloud**, de signaler toute redondance avec l'existant dans le dépôt (notamment entre `shot-list.v1.json`, `script_visuals.rs`, `visual_formats.rs`, `flow_browser/`, `connections_hub/`, `creative_quota.rs` et `copyright_audit.rs`), et de proposer **ta propre architecture cible** si tu vois un découpage plus propre, plus simple ou plus robuste.

---

## 1. Synthèse de l'Audit Marché Vidéo IA Gratuit à Crédits Quotidiens (décembre 2026)

Sur 22 plateformes évaluées en décembre 2026 (après disparition/verrouillage en 2026 des anciens favoris Kling 66 cr/j, Hailuo quotidien, Sora, Grok gratuit, Luma, Pika, SeaArt Stamina auto, Genspark sans export), voici le **Top 10 + 3 compléments haute qualité** classés selon les contraintes exactes de Track Content Desktop (**16:9 + I2V + 0 € sans carte + Cotonou + Monétisation YouTube**) :

### A. Pool « Liste Blanche Monétisation » (commercialement sûr en gratuit)

| Priorité | Fournisseur | Quota gratuit vérifié (déc. 2026) | Modèles & Sortie | 16:9 & I2V | Contraintes / Garde-fous |
| :---: | :--- | :--- | :--- | :--- | :--- |
| **P1** | **Google Flow** (`labs.google/flow`) | **50 cr/j** = **5 clips/j** Veo 3.1 Lite (reset 24 h) | **Veo 3.1 Lite** (720p, 8 s, audio) & **Omni Flash 1.2** (360p draft 1 cr/s) | Oui 16:9 · Start+End Frame & Ingredients 8 s | Déjà dans CEF (`agent-control/flow-*.mjs`) · Bénin supporté · **Pause pointe 15h–18h WAT** · Désactiver visible watermark · SynthID/C2PA |
| **P2** | **LoreMotion** (`loremotion.com`) | **Illimité** (1 pub pré-roll/clip) + check-in quotidien | **LTX-2.5** (720p, 3/5/8 s, audio) *(exclure MiniMax H3 pour diffusion US/UE)* | Oui 16:9 · Vrai First-Frame I2V | **0 filigrane** · Privé · Purge **48 h** · CGU §4.3 commercial explicite · Adblock off |
| **P3** | **Hugging Face Spaces ZeroGPU** (`huggingface.co/spaces`) | **5 min GPU/j** (~2–3 runs/j, reset 24 h) | **Wan 2.2 TI2V-5B** (`1280×704`), **Kandinsky 6.0 Pro Distill** (1080p VSR + audio), **LTX-2.5** | Oui 16:9 · T2V & I2V | **Apache 2.0 / MIT** · 0 filigrane · Token HF déjà dans Windows Keyring · Compte même les runs échoués |
| **P4** | **Adobe Firefly Free** (`firefly.adobe.com`) | Limité quotidien (~1–2 clips 5 s/j) | **Firefly Video Model** (modèle propriétaire uniquement) | Oui 16:9 · T2V & I2V | Référence juridique commerciale · 0 filigrane visible · C2PA |
| **Secours 1** | **Vheer** (`vheer.com/ai-image-to-video`) | Gratuit (limite quotidienne en compte) | Vheer Quality (~768×432, 5 ou 10 s, muet) | Oui 16:9 · **First+End Frame I2V** | CGU 9 déc. 2026 commercial OK en vidéo · 0 filigrane · Purge **6 h** |
| **Secours 2** | **TAAFT Video Generator** (`theresanaiforthat.com/@taaft/video-generator`) | **100 vidéos/j** (reset 01h00 WAT) | Modèle opaque **480p**, 8 s fixe + son | Landscape · 3–6 images réf. (**pas** first-frame I2V) | Commercial explicite · 0 filigrane · File **18–20 min** -> uniquement B-roll flouté/incrusté ou upscalé via **Upsampler** |
| **Secours 3 (prudent)** | **ZSky AI** (`zsky.ai`) & **Agnes AI Free API** (`platform.agnes-ai.com`) | Illimité (ZSky) / Fair-use API ~2 RPM (Agnes `2.5-flash`) | 720p 5 s (ZSky) / 720p 4–12 s First+Last Frame (Agnes) | Oui 16:9 · I2V | ZSky : **carton fin « MADE WITH zsky.ai »** à rogner + fuir essai Pro 24h · Agnes : séparer strictement l'API de l'app Pavo (non-commercial + domaine `app.pavo-ai.work` blacklisté) |

*(Complément utilitaire 0 € : **Upsampler Free Tools** `upsampler.com/free-tools` — Wan 2.2 / LTX + upscaler vidéo gratuit pour rehausser 480p -> 1080p.)*

### B. Liste Noire Monétisation (interdits sur projets `adsense_only` / monétisés)
- **Movoa / FreeImageToVideo**, **Flyne AI**, **Dreamina (hors-US)**, **PixVerse Basic**, **Qwen Chat**, **Raphael AI**, **Viggle AI**, **Bing Video Creator**, **Meta Vibes** (flou commercial + 9:16 par défaut + feed public + risque Content ID musique), **GizAI invité** (filigrane/droits conditionnels).
- Usage strictement limité aux brouillons internes non publiés (ou jamais importables sur un projet monétisé).

---

## 2. Constats Vérifiés dans le Code Source Actuel (`f254d2a7`)

L'inspection en lecture seule via Auto-Bridge a mis en évidence **6 points d'accroche réels — et une tension structurelle importante à trancher** :

1. **Tension SSOT entre deux modèles de planification visuelle déjà présents :**
   - **Couche Plan (`docs/shot-list.v1.json`) :** `schemas/visual-shot-list.v1.schema.json` + `src/editing_studio/visual_formats.rs` (`GENERATION_METHODS` inclut déjà `"ai_generative"`, `COST_TIERS` inclut `"free_quota_ai"`) + `resources/editing-studio/visual-skills/visual_production_director.md` + contrôle bloquant `shot_list_format_diversity` dans `src/active_planner/verifier/quality.rs`.
   - **Couche Atelier Visuels (`script_visuals.rs`) :** `src/editing_studio/script_visuals.rs` définit déjà **`VisualBeatRole`** (`ARoll`, `BrollAction`, `ArchiveProof`, `SchemaMotion`, `FlowIllustration`, `KineticTypography`, `Breathing`) et **`VisualTargetMedium`** (`VideoClip`, `LocalImage`, `MotionGraphic`, `FlowImage`, `TextGraphic`, `AudioOnly`) !
   - **Question architecturale majeure :** comment relier proprement `shot-list.v1.json` (étape `09 · visual_shot_list`) et `script_visuals.rs` (atelier Visuels + transfert timeline) pour que le choix *« ce beat = A-roll IA / B-roll IA, méthode I2V, fournisseur cible »* ait **une seule source de vérité** sans doublon ?

2. **Plan de montage à 19 micro-étapes (`src/niche_forge/compiler.rs`) :**
   - Étape 09 (`visual_shot_list`), Étape 10 (`broll_and_archive_sourcing`), Étape 11 (`visual_coverage_check`), Étape 12 (`timeline_rough_cut`), Étape 15 (`pacing_and_style_self_audit`), Étape 19 (`final_export_and_archive`).
   - Aujourd'hui, l'étape 10 (`broll_and_archive_sourcing`) n'a que les commandes génériques de la phase `visuals` et aucune vérification sur le quota/provenance commerciale des vidéos IA générées.

3. **Audit Droit d'Auteur & Monétisation (`src/editing_studio/copyright_audit.rs`) :**
   - Actuellement, `audit_composition_copyright()` ne repère la vidéo IA que par des mots-clés sur `asset.path` / `asset.name` (`["google_flow", "flow_", "imagen", "veo_", "ai_gen"]`).
   - Il ne détecte pas encore : les autres fournisseurs du pool, les **fournisseurs gratuits non commerciaux** (qui doivent devenir un **`blocker`**), les **pistes audio IA non coupées** (`source_audio_muted_clip_ids` absent pour un clip vidéo IA -> risque Content ID), ni le **dépassement du plafond de part vidéo IA** (ex. `> 20 %` ou `> 25 %` de la durée visuelle -> risque *Inauthentic Content*).

4. **Point d'ingestion média (`src/sites/flow_browser/media_import.rs` & `src/storage/browser_media.rs`) :**
   - `media_import.rs` ingère déjà les fichiers téléchargés du Navigateur CEF dans `ProjectMediaPaths`, calcule le `sha256`, vérifie les dimensions et écrit `ArtifactRecord` + `OperationRecord`. C'est le point naturel pour attacher une **provenance structurée** (URL source, `provider_id`, `commercial_safe`, `ai_role`, `has_ai_audio`) sans dépendre fragilement du seul nom de fichier.

5. **Modèle de quota 0 € déjà éprouvé (`src/editing_studio/frame_studio/creative_quota.rs` & `cloud_stt/quota.rs`) :**
   - `CreativeQuotaStore` gère déjà les fenêtres UTC, les seuils préventifs et les erreurs dures `BILLING_REQUIRED_BLOCKED` en pur Rust atomique.

6. **Navigateur CEF, Favoris & Veille (`src/sites/bookmarks.rs`, `human_verification.rs`, `capability_lab/tech_watch.rs`) :**
   - Chromium possède le CRUD des favoris (`bookmarks.rs`), `human_verification.rs` gère déjà les pauses propres `unlock_gate` pour login/captcha, et `tech_watch.rs` surveille déjà les évolutions externes.

---

## 3. Avis Préliminaire de l'Architecte Cloud (à challenger franchement)

### Avis 1 — Ne surtout PAS coder 10 scrapers DOM dans `flow_browser/`
`flow_browser.rs` (140 Ko) et `agent-control/flow-page.mjs` (27 Ko) sont déjà coûteux à maintenir. Les sites vidéo IA gratuits changent d'UI chaque mois.
**Proposition Cloud (architecture en 3 couches de couplage décroissant) :**
- **Couche 1 — Registre déclaratif + Compteur de Quotas 0 € en Rust :** un fichier `resources/editing-studio/ai-video-providers.v1.json` (actualisable sans recompiler, relié à `tech_watch`) + un compteur local façon `CreativeQuotaStore` (connaissant aussi la fenêtre de pointe `15h–18h WAT` de Google Flow).
- **Couche 2 — Planification A-roll / B-roll IA intégrée au Plan de Montage (Étape 09 -> 10 -> 12 -> 15) :**
  - Cap monétisation : **2–3 A-roll IA** (`first_frame_i2v` depuis *Frame & Design*) + **2–5 B-roll IA** max par épisode (`<= 20 %` de la durée totale), décidés à l'étape 09 **avant** la génération, validés après Previs / Mute Test à 0 crédit.
  - Exécution étape 10 : **Voie API directe Rust** là où c'est sans DOM (**Hugging Face ZeroGPU** via token déjà dans Keyring ; éventuellement **Agnes AI Free API** après vérification juridique), **Voie CEF automatisée** uniquement sur **Google Flow** (déjà là) et au maximum **1 second pilier (LoreMotion)** si rentable, et **Voie CEF guidée + capture universelle (`picker.js` / `native_downloads.rs` / `humanVerificationGate`)** pour tous les autres (Firefly, Vheer, TAAFT, ZSky).
- **Couche 3 — Hygiène & Verrous automatiques à l'import + Timeline + `copyright_audit.rs` :**
  - Provenance structurée stockée à l'import (`provider_id`, `commercial_safe`, `ai_role`, `ai_audio_present`, `needs_endcard_trim`).
  - Mute automatique (`source_audio_muted_clip_ids`) à la pose sur la timeline pour tout clip vidéo IA (audio 100 % maison : *Gemini 3.8 Flash TTS + SFX CC0 -14 LUFS*).
  - 3 verrous dans `copyright_audit.rs` (`NON_COMMERCIAL_AI_PROVIDER` blocker, `AI_VIDEO_AUDIO_NOT_MUTED` warning/blocker, `EXCESSIVE_AI_VIDEO_SHARE` warning) + extension de `synthetic_disclosure_recommended`.

### Avis 2 — Évaluation Cloud de **Google Colab MCP** (idée soulevée par l'utilisateur)
Faits vérifiés en décembre 2026 :
- **Existence réelle :** Google a lancé le serveur officiel **`googlecolab/colab-mcp`** (17 mars 2026, via `uvx`, pontant un agent local vers un onglet Colab ouvert) ainsi qu'un **Colab MCP Server hébergé / Colab API** sur `colab.research.google.com`. *(Attention piège Windows : le wrapper tiers `colab-cli-mcp` basé sur `google-colab-cli` ne supporte **pas Windows** — Linux/macOS uniquement.)*
- **Atouts réels pour Track Content :**
  - **100 % Zéro IA Locale · 0 € · 100 % Commercial (Apache 2.0 / MIT)** sur GPU cloud NVIDIA T4 (16 Go VRAM) pour exécuter **Wan 2.2 TI2V-5B** ou **LTX-Video** en pur script Python/Diffusers, avec sauvegarde directe des MP4 sur **Google Drive** (déjà connecté à Track Content !).
  - **Atout caché très fort :** Colab MCP peut aussi servir d'**atelier Cloud GPU polyvalent** (upscaling vidéo batch 480p -> 1080p pour les clips TAAFT/Vheer, ou tâches lourdes ponctuelles) sans rien installer sur le PC.
- **Limites réelles (vérifiées 25 déc. 2026) :**
  - **Lenteur sur T4 gratuit :** 5–12 min de téléchargement/install par VM fraîche + **6–8 min/clip (LTX)** à **12–25 min/clip (Wan 2.2 14B GGUF)** + risque OOM sur les 12,7 Go de RAM système.
  - **Quotas opaques & CGU :** heures GPU gratuites dynamiques non publiées, coupure si l'onglet ferme ou inactivité, **interfaces web tunnelisées (type ComfyUI) restreintes en gratuit** (seul un notebook scripté pur via MCP reste propre face aux CGU, sans script anti-idle).
- **Verdict Cloud sur Google Colab MCP :** **NON** comme moteur vidéo principal (Google Flow, LoreMotion et HF ZeroGPU sont 5× à 15× plus rapides), mais **OUI à étudier comme « Joker Cloud GPU / Upscaler / Fallback Apache 2.0 »** (Phase 2 optionnelle, notebook paramétré pur Python + sortie Google Drive, strictement compatible Windows).

---

## 4. Les 7 Questions Précises pour ton Avis Local

Inspecte le code source réel du dépôt (sans rien modifier) — en particulier :
- `src/editing_studio/script_visuals.rs`, `script_visuals_store.rs`, `script_visuals_transfer.rs`
- `schemas/visual-shot-list.v1.schema.json`, `src/editing_studio/visual_formats.rs`, `resources/editing-studio/visual-formats-catalog.v1.json`, `resources/editing-studio/visual-skills/visual_production_director.md`
- `src/niche_forge/compiler.rs`, `src/active_planner/verifier/quality.rs`
- `src/editing_studio/copyright_audit.rs`, `src/editing_studio/retention_audit.rs`
- `src/editing_studio/frame_studio/creative_quota.rs`, `src/connections_hub/mod.rs`, `src/capability_lab/tech_watch.rs`
- `src/sites/flow_browser/media_import.rs`, `src/sites/flow_browser/human_verification.rs`, `src/storage/browser_media.rs`, `agent-control/flow-batch-plan.mjs`
- `src/agent_registry/` (`tool_governance.rs`, `mod.rs`) et `src/google_drive/`

Puis réponds franchement à ces **7 questions** avec preuves code (`[C]` chemin:ligne, structs/enums réels) :

1. **SSOT Plan de Montage (`shot-list.v1.json` vs `script_visuals.rs` vs `Composition`) :**
   - Aujourd'hui, comment s'articulent réellement `docs/shot-list.v1.json` (`VisualShotListV1`), `script_visuals.rs` (`VisualBeatRole::ARoll` / `BrollAction` + `VisualTargetMedium`), et le transfert vers la timeline ?
   - Où doit vivre la décision *« ce beat = A-roll IA / B-roll IA, méthode I2V, fournisseur cible, prompt, statut généré/importé »* pour atteindre **100 % SSOT** sans créer de double vérité ni casser le plafond `<= 6 000 o` d'`active-planner next` ?

2. **Intégration dans le Plan à 19 étapes (`compiler.rs` & `verifier/quality.rs`) :**
   - Quelles étapes exactes (09, 10, 11, 12, 15, 19) doivent être enrichies, quels nouveaux `AUTO_CHECK_KINDS` (s'il en faut vraiment) sont pertinents sans alourdir ou bloquer artificiellement les vidéos qui n'utilisent **0** clip vidéo IA ?
   - Faut-il un budget paramétrable par niche (`NicheStyleProfile` / `ChannelDna`, ex. `maxAiVideoSharePercent`, `maxAiClipsPerEpisode`, `monetizationSafeOnly`) ?

3. **Provenance Média, Stockage SQLite & Verrous Monétisation (`media_import.rs`, `browser_media.rs`, `copyright_audit.rs`) :**
   - Où stocker proprement la provenance d'un média IA (`provider_id`, `commercial_safe`, `ai_role`, `has_ai_audio`, `source_url`) : table SQLite existante (`artifacts` / `browser_media`), sidecar, champs sur `CompositionAsset` ? Quel choix évite les migrations fragiles tout en survivant à la réutilisation multi-projets et au `Asset Vault` ?
   - Quels verrous exacts dans `copyright_audit.rs` doivent être `blocker` vs `warning` (en tenant compte des modes `adsense_only`, `adsense_plus_affiliate`, `adsense_plus_sponsor` et des projets brouillons non publiés) ?
   - Le mute automatique (`source_audio_muted_clip_ids`) lors de l'insertion d'un clip vidéo IA sur la timeline est-il simple et sûr à brancher dans `script_visuals_transfer.rs` / `timeline_edit.rs` ?

4. **Architecture du « Pool Multi-Fournisseurs Vidéo IA 0 € » (API vs CEF vs Signets guidés) :**
   - Valides-tu le découpage en 3 couches (Registre déclaratif + API directe Rust HF ZeroGPU / CEF Flow + guidé générique), ou proposes-tu une autre organisation ?
   - Pour **Hugging Face Spaces ZeroGPU**, est-ce techniquement propre d'appeler l'API Gradio HTTP depuis Rust (`reqwest` + token HF déjà dans `connections_hub` / `asset_vault` Keyring), ou la volatilité des Spaces Gradio (endpoints qui changent, files d'attente, SSE) rend-elle un autre design préférable ?
   - Que réutiliser / refactorer dans `agent-control/flow-batch-plan.mjs` et `src/sites/flow_browser/` sans grossir `flow_browser.rs` (déjà 140 Ko) ?

5. **Ton avis indépendant sur Google Colab MCP :**
   - Compte tenu de notre stack Windows (`tao` + `wry` + Rust + Google Drive déjà intégré + agents locaux Codex/Claude Code/Gemini CLI + politique 0 IA locale), quelle place exacte donnerais-tu à **Google Colab MCP** (**À intégrer dès V1 / Phase 2 optionnelle / À garder côté agent externe hors binaire Rust / À rejeter**) ?
   - Si on l'utilise (même en Phase 2 ou via l'agent externe), quel contrat de sortie propre via Google Drive (`TrackContent/<project>/...`) permettrait de réinjecter un clip généré ou upscalé sur Colab avec sa provenance commerciale `apache_2_0` / `mit` intacte ?

6. **Organisation, Structure, Modularité & Intégration UI v2 (100 % propre) :**
   - Quels nouveaux modules exacts créer (et quels fichiers existants ne **surtout pas** grossir — attention aux plafonds `<= 200 Ko` Rust / `<= 45 Ko` UI v2) ?
   - Quelle surface UI minimale dans UI v2 (ex. `Connections Hub`, `Visuels`, `Navigateur`, `Governance` / `HomeTechWatchTab`) offre une UX claire sans ajouter un nouvel écran ni formulaire lourd ?
   - Comment exposer tout cela dans `agent_registry` (CLI + schémas JSON v1 + skills) sans augmenter le bruit de contexte des petits agents ?

7. **Ta Proposition de Feuille de Route (Lots ordonnés + Anti-priorités + Point sanitaire immédiat) :**
   - Note : `bridge-status.json` mentionne un dernier statut `ERREURS DETECTEES` sur `tc_v1.200.0_multiplatform_cockpit_lots_c1_to_c2b.zip` alors que `repo-pulse.json` indique `f254d2a7` propre (`dirtyCount: 0`). Confirme en 2 lignes si `cargo test` est aujourd'hui 100 % vert sur `f254d2a7` (en lisant les rapports récents sans lancer de build).
   - Propose ensuite **ton découpage exact en lots** (Lot 1 socle SSOT + garde-fous monétisation, Lot 2 routeur/pool + connecteurs, Lot 3 éventuel Colab MCP / upscaler, etc.) avec taille estimée (`S`/`M`/`L`), dépendances et **les 2–3 pièges d'over-engineering à rejeter absolument**.

---

## 5. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton rapport dans :
`native/track-content-desktop/docs/architecture-review/AI-VIDEO-POOL-AND-PLAN-LOCAL-OPINION.md`

Contraintes de format :
- **Taille cible :** entre **8 Ko et 24 Ko** (dense, tranché, concret, zéro remplissage).
- **Preuves factuelles obligatoires :** cite les chemins exacts, structs/enums/fonctions et numéros de lignes réellement lus dans le dépôt.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud + État sanitaire f254d2a7)`
  2. `## 1. Architecture SSOT du Plan de Montage (A-roll/B-roll IA entre shot-list, script_visuals et active_planner)`
  3. `## 2. Provenance Média, Quotas 0 € & Verrous Monétisation (SQLite + copyright_audit + mute auto)`
  4. `## 3. Architecture du Pool Multi-Fournisseurs (API Rust vs CEF vs Guidé + verdict HF ZeroGPU)`
  5. `## 4. Verdict tranché sur Google Colab MCP (Windows, CGU, contrat Drive, place exacte)`
  6. `## 5. Structure des Modules, UI v2 minimale & Surface Agent-First (agent_registry + Skills)`
  7. `## 6. Tableau Décisionnel & Feuille de Route Recommandée (Lots ordonnés + Anti-priorités)`
- **Interdictions strictes :** ne modifie aucun fichier de code source, ne touche à aucun fichier protégé, ne lance aucun `cargo build`/`test` ni `pnpm build`, et ne fais aucun `git commit`.
