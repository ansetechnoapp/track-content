# Brief d'Architecture Cloud -> Agent Local — Visionnage Vidéo Cloud (Inspiration style `rea-video`, Audit A/B & Pont Google Drive Automatique)

- **Date :** 2026-12-29
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `1c95a941` (`dirtyCount: 0`, 1 829 fichiers suivis, `snapshotSha256: d6b5ac7c2b572116b785ec81ad4653474a096cfba4abd0db416f7eb1abefc6fa`)
- **Mode demandé à l'agent local :** **LECTURE SEULE STRICTE + AUDIT APPROFONDI + AVIS CRITIQUE INDÉPENDANT** (0 modification de code source, 0 build `cargo`/`pnpm`, 0 test exécuté, 0 `git commit` — **seul fichier à créer** : `backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-LOCAL-OPINION.md`).

---

## 0. Contexte produit & intention exacte de l'utilisateur

L'utilisateur souhaite enrichir le processus de création vidéo par agents de **Track Content Desktop** en s'appuyant sur trois réalités concrètes :
1. **Objectif Monétisation YouTube (AdSense / YPP) & mot d'ordre « Inspiration » :**
   - S'inspirer des meilleures idées du skill viral **`rea-video`** (*Reverse Engineer Anything for Video* : décomposition plan par plan, nature de fabrication filmé/IA/code/3D/screencast, rythme des cuts, séparation voix/musique/SFX, preuves honnêtes `seen` / `inferred` / `unknown`, fichier structuré en couches `VIDEO.md`) **sans jamais tomber dans le clonage** (qui serait sanctionné par YouTube *Inauthentic Content*).
   - La finalité est **l'inspiration multi-références (>= 3 créateurs)** pour produire quelque chose de **nouveau et meilleur** (*Matrice de Surpassement*).
2. **Délégation du visionnage vidéo à l'Agent Cloud + Détection automatique via Google Drive :**
   - Les agents locaux sont excellents pour piloter le Studio, le CLI, la timeline et les `autoChecks`, mais limités pour « regarder et entendre » réellement une vidéo en mouvement (fluidité, rythme réel, lisibilité, équilibre voix/musique/SFX, effet *slop* IA).
   - **Google Drive étant déjà connecté au logiciel**, l'utilisateur veut que l'agent Cloud visionne les vidéos selon des directives précises (skills) et dépose ses rapports sur Drive, et que **le logiciel détecte automatiquement ces rapports selon le projet (et/ou la niche)** pour alimenter la suite du workflow.
3. **Hésitation précise à trancher avec toi :**
   - L'utilisateur se demande si **l'agent local doit générer un prompt à copier-coller dans le chat Cloud** pour lancer ce visionnage, ou s'il existe un mécanisme plus propre, plus fiable et moins pénible.

**Règle de franchise absolue :** tu as plein mandat pour **contredire l'Architecte Cloud**, signaler toute redondance ou complexité inutile dans le code réel, et proposer une architecture plus simple, plus fiable ou mieux alignée avec le moteur existant. Cite systématiquement tes preuves réelles (`fichier:ligne`, structs, RPC, tailles).

---

## 1. Constats vérifiés dans le dépôt vivant (`main @ 1c95a941`)

L'inspection en lecture seule via Auto-Bridge a confirmé qu'une grande partie de la plomberie existe déjà — avec **5 écarts précis** à évaluer :

| Domaine | Fichiers vérifiés | Ce qui existe déjà | Écarts / Questions repérés côté Cloud |
| :--- | :--- | :--- | :--- |
| **Pont Google Drive & détection inbound** | `src/google_drive/editing_bridge.rs` (72,5 Ko), `scope.rs` (26,1 Ko), `auto_sync.rs` (12,0 Ko), `mod.rs` (19,9 Ko), `engine.rs`, `src/ui_bridge/drive.rs` | • Pack sortant `project/<folderId>/gemini_bridge/context/` (`timeline-snapshot.json`, `timeline-summary.md`, `media-catalog.json`, `contact-sheet.jpg`).<br>• Découverte entrante + import non destructif 1-clic dans `gemini_bridge/propositions/*.json` avec journal anti-doublon SHA-256 (`ImportedProposalsLedger`).<br>• `scope.rs` autorise déjà `md/json/html/png/jpg` dans `docs/` et `04_rendus/previews_360p` + `04_rendus/previews_240p` dans `ALLOWED_MEDIA_CATEGORIES`. | 1. **`editing_bridge.rs` pèse déjà 72,5 Ko** (à ne pas surcharger ; créer un sous-module dédié si besoin).<br>2. `ProjectLocalRoots::discover_for_folder` ne couvre que les dossiers **Projet** (8–32 chiffres) : aucun espace Drive partagé **Niche / Chaîne** (ex. `_niches/<channelId>/`) n'existe encore pour les rapports d'inspiration périodiques.<br>3. Vérifier comment tourne réellement la boucle `auto_sync` en tâche de fond aujourd'hui (`worker.rs` ? timer ?) pour garantir une détection automatique réactive sans coût disque/CPU excessif. |
| **Vue Comparaison & Top 3 Niche** | `src/ui_bridge/studio_comparison.rs` (13,5 Ko), `src/creators_radar/reference_pack.rs` (21,3 Ko), `src/services/context_share/comparison.rs` (13,8 Ko), `frontend/desktop-ui/src/components/studio/StudioComparisonView.svelte` | • `build_catalog_entries` charge automatiquement le Top 3 YouTube de la niche (`youtubeVideoId`, `video_url`, `embedUrl`, `referenceTier`, `outlierRatio`, `recommendedRank`) sans téléchargement local.<br>• `comparison_instant_payload` crée déjà un bundle d'images fixes + prompt (`montage_frame.png` + `example_1..4_frame.png`). | 4. **Bug/oubli vérifié à `studio_comparison.rs:66` :** appelle `select_niche_reference_pack(..., 6, 90, 240)` qui passe `prefer_faceless = false` en dur, alors que `reference_pack.rs` possède `select_niche_reference_pack_with_options` (bonus `+35.0` faceless).<br>5. `ComparisonExampleTarget` (`studio_comparison.rs:192`) exige un `path` local + `sha256` : il ne gère pas encore les slots YouTube ni un aperçu vidéo `360p` exporté sur Drive. |
| **Plan compilé 19 étapes & Vérificateurs** | `src/niche_forge/compiler.rs` (27,9 Ko), `src/active_planner/verifier.rs` + `verifier/quality.rs`, `src/editing_studio/retention_audit.rs`, `copyright_audit.rs` | • Plan 19 étapes récemment enrichi par Storyboard Option B-bis : Étape 09 (Porte A), Étape 10 (Sourcing), Étape 11 (Porte B illustrée + `audit-mark`), Étapes 12–14 (Montage/2.5D/SFX), Étape 15 (`pacing_and_style_self_audit`), Étape 16 (`human_segment_review`), Étape 17 (`episode_postmortem_skill_upgrade`). | Où brancher les **3 temps** (Niche périodique, Porte Hook 0–30 s, Audit final A/B) dans les 19 étapes **sans** casser les tests existants, **sans** ajouter de friction sur les vidéos standard, et en gardant `active-planner next <= 6 000 o` ? |
| **Boîte de Décisions & Revue Live** | `src/autopilot/store_decisions.rs` (25,1 Ko), `src/editing_studio/review_live.rs`, `src/active_planner/review_batch.rs` | • `HumanDecisionCard` (`blocking`, `target_studio_view`, `remembered_directive`, `save_as_project_skill`).<br>• Remarques horodatées + application en lot `apply-review-batch`. | Peut-on **auto-résoudre** proprement une carte de décision en attente dès qu'un `vision_report.v1.json` valide arrive de Google Drive, et injecter automatiquement ses constats horodatés dans la revue / `apply-review-batch` ? |
| **Client Gemini 0 € déjà présent** | `src/editing_studio/frame_studio/cloud.rs` (`DEFAULT_VISION_MODEL = "gemini-3.8-flash"`, `read_gemini_api_key()`), `src/editing_studio/voice_studio/gemini_client.rs` | • Lecture clé API gratuite Windows Keyring + appel `generativelanguage.googleapis.com/v1beta` + garde-fou strict `BILLING_REQUIRED_BLOCKED`. | Est-ce pertinent d'offrir une voie **API Gemini Free Tier (`v1beta`)** automatique en option pour les contrôles courts (Hook 30 s) — ou vaut-il mieux **tout unifier sur Google Drive + Chat Cloud 1-clic** (0 quota API, visionnage natif YouTube, modèle plus fort) ? |

---

## 2. Position préliminaire de l'Architecte Cloud (à challenger franchement)

### Décision 1 — Non au prompt rédigé par l'agent local ; oui au « Paquet de Mission déterministe Rust + Micro-prompt UI 1-clic »
- **Pourquoi rejeter la rédaction de prompt par l'agent local :** dérive de consignes/chemins chez les petits modèles, gaspillage de tokens, risque de casser le parsing automatique au retour.
- **Proposition Cloud :**
  1. L'agent local appelle une **commande CLI déterministe** (ex. `drive vision request ...` ou `comparison cloud-request ...`) qui ne génère aucun texte libre.
  2. **Rust** exporte un aperçu léger si nécessaire (`04_rendus/previews_360p/<mission>.mp4`), vérifie que les `autoChecks` locaux gratuits sont déjà verts, puis écrit un fichier contrat **`vision_requests/<request_id>.request.json`** sur Google Drive (contenant URLs YouTube Top 3 Niche filtrées `prefer_faceless`, chemin Drive de l'aperçu, grille/skill attendu, et chemin exact de sortie `vision_reports/<request_id>.report.json`).
  3. **L'UI** (carte **Boîte de Décisions**, bouton dans **Forge de Niche** ou barre **Comparaison**) fournit un bouton **« Copier le micro-prompt (1 clic) »** ultra-court et invariant (2 lignes : ID de mission, chemin Drive requête, chemin Drive rapport).
  4. Au retour, **Google Drive synchronise → le logiciel détecte automatiquement le `.report.json`**, vérifie son schéma + SHA-256 anti-doublon, résout la carte de décision, affiche le verdict dans **Comparaison** / **Forge de Niche**, et rend la main à l'agent local avec des actions structurées.

### Décision 2 — Cadence asymétrique en 3 temps (Niche périodique + Projet systématique)
1. **Temps 1 — Inspiration Niche (Amont, niveau Niche/Chaîne · Périodique, jamais à chaque épisode) :**
   - Déclenché uniquement au **Bootstrap d'une niche**, puis sur **fraîcheur expirée (30–45 jours ou 8–10 épisodes)**, **nouvel outlier / sous-format**, ou **2 épisodes consécutifs sous cible**.
   - Le Cloud visionne 3 à 5 références YouTube compatibles (extraits clés : Hook 0–30 s + 2 séquences phares) et dépose un **Dossier d'Inspiration en couches** qui alimente `niche_style_profiles`, les `styleVariations`, les `niche_skills` et une **Matrice de Surpassement** (garder les mécaniques qui retiennent, corriger les faiblesses des concurrents, interdire le clonage).
   - Pendant un épisode normal, l'agent local **ne lance pas** cette passe : il consomme simplement la couche compilée existante.
2. **Temps 2 — Porte Hook 0–30 s (Niveau Projet · Avant l'assemblage complet) :**
   - Après passage vert des `autoChecks` locaux gratuits (`retention_audit`, `copyright_audit`, `preview capture`), option/verrou de contrôle rapide sur le Hook 0–30 s (`previews_360p/hook_30s.mp4`) pour éviter de monter 8 minutes sur un Hook faible.
   - *Point ouvert soumis à ton arbitrage :* faut-il que ce Temps 2 soit **systématique** (bloquant), **configurable** (comme `pause_after_storyboard`), ou **exécuté en silencieux via API Gemini Free Tier** quand une clé existe et sinon optionnel en Chat Cloud ?
3. **Temps 3 — Audit Final A/B « Œil Neuf » (Niveau Projet · Étape 15/16 après Étape 14, dans `Comparaison`) :**
   - Systématique sur chaque projet avant export final. Le Cloud visionne l'aperçu complet (`previews_360p/full_preview.mp4`) face au Top 3 Niche, remplit le **Verdict** dans **Comparaison**, crée les remarques horodatées dans **Lecteur vidéo**, et classe chaque constat en 4 sorties : `timeline_fix` (retouche immédiate), `project_skill`, `niche_skill`, ou `software_gap` (**Capability Lab**).

### Décision 3 — Contrat JSON unique (`vision_request.v1` ↔ `vision_report.v1`) & Skills complémentaires sans inflation
- Un **seul contrat JSON** pour les 3 temps (`missionKind`: `"niche_inspiration" | "hook_30s_gate" | "final_ab_audit"`), portant les preuves inspirées de REA (`evidence: "seen" | "inferred" | "unknown"`, `timecodeSec`), un score d'originalité anti-clone YPP (`originalityCheck`), un verdict (`"pass" | "revise" | "blocked"`), et des items actionnables typés.
- Côté Skills, 4 compétences métier à couvrir (soit en skills dédiés, soit intégrés aux skills existants — à arbitrer avec toi pour ne pas gonfler `.agents/skills/` ni dépasser `<= 6 000 o`) :
  1. Dissection multi-références honnête (`seen`/`inferred`/`unknown`, nature de fabrication, audio voix/musique/SFX) ;
  2. Synthèse d'Inspiration & Matrice de Surpassement (anti-clone YPP, >= 3 créateurs) ;
  3. Garde-fous d'exécution anti-slop (1 point focal, Test Muet, mix SFX audible) ;
  4. Critique « Œil Neuf » A/B + routage Post-Mortem (`Retouche` / `Skill Projet` / `Skill Chaîne` / `Gap Logiciel`).

---

## 3. Les 7 Questions Précises pour ton Avis Local

Inspecte directement le code source réel concerné (notamment `src/google_drive/{mod,scope,auto_sync,engine,editing_bridge,api_v3,desktop_folder}.rs`, `src/ui_bridge/{drive,studio_comparison,niche_forge,autopilot}.rs`, `src/worker.rs`, `src/creators_radar/reference_pack.rs`, `src/niche_forge/{compiler,store,store_skills}.rs`, `src/active_planner/{verifier.rs,verifier/quality.rs,skill_resolver.rs,review_batch.rs,review_policy.rs}`, `src/autopilot/store_decisions.rs`, `src/editing_studio/{fast_preview.rs,review_live.rs,skills_export.rs,frame_studio/cloud.rs}`, `src/agent_registry/resolve.rs`, `frontend/desktop-ui/src/components/studio/StudioComparisonView.svelte`, `frontend/desktop-ui/src/components/planner/PlannerNicheForgeView.svelte`, `frontend/desktop-ui/src/components/governance/GovernanceDecisionInbox.svelte` et `resources/editing-studio/`).

Réponds franchement à ces **7 questions** avec preuves vérifiées (`fichier:ligne`) :

1. **Verdict sur le « Prompt copier-coller » vs « Mission Drive déterministe + 1-clic UI » vs « API Gemini Free Tier » :**
   - Confirmes-tu que l'agent local ne doit **pas** rédiger le prompt Cloud ?
   - Entre (A) **100 % Google Drive + Chat Cloud 1-clic**, (B) **Hybride** (API Gemini `v1beta` Free Tier pour le Hook 30 s en silencieux + Chat Cloud 1-clic pour Inspiration Niche & Audit Final), et (C) **Autre voie** (ex. navigateur CEF intégré ou agent Cloud via Drive + Chat local) : quelle architecture est la plus fiable, la plus maintenable et la moins frustrante au quotidien sur Windows ?
   - Vérifie les limites réelles de l'API Gemini Free Tier (`v1beta` File API / `inlineData` pour MP4 360p de 30 s ~2–4 Mo) par rapport à `frame_studio/cloud.rs`.

2. **Architecture Google Drive (Projet + Niche) & Détection Automatique réelle :**
   - Comment fonctionne **exactement** `auto_sync` aujourd'hui dans le runtime (est-il déclenché par un worker périodique, par l'UI, ou uniquement à la demande via `drive.sync_now`) ? Vérifie `worker.rs`, `ui_bridge/drive.rs`, `google_drive/auto_sync.rs`.
   - Comment ajouter proprement l'espace Drive **Niche / Chaîne** (`_niches/<channelId>/vision/` ou autre convention) sans casser `ProjectLocalRoots::discover_for_folder` (qui impose 8–32 chiffres) ni alourdir `editing_bridge.rs` (déjà 72,5 Ko) ?
   - Comment exporter rapidement un aperçu léger `previews_360p/<mission>.mp4` : faut-il réutiliser `fast_preview.rs`, `native_export/`, ou un preset FFmpeg dédié ? Quel poids/temps de génération attendre pour 30 s et pour 8 min ?

3. **Place exacte dans le Plan à 19 étapes (`compiler.rs`) & Raccordement Storyboard / Hook / Étapes 15–17 :**
   - Maintenant que les Lots SB1–SB4 (Storyboard Portes A & B sur Étapes 09 et 11) sont dans `main`, où placer exactement :
     - la vérification de fraîcheur du **Dossier d'Inspiration Niche** (sans bloquer un épisode courant) ;
     - le **Temps 2 (Porte Hook 0–30 s)** — existe-t-il déjà une étape Hook dédiée dans les 19 étapes, ou faut-il le raccorder à l'Étape 12 (`timeline_rough_cut`) / Étape 15 (`pacing_and_style_self_audit`), ou comme mode configurable ?
     - le **Temps 3 (Audit Final A/B)** sur les Étapes 15 (`pacing_and_style_self_audit`), 16 (`human_segment_review`) et 17 (`episode_postmortem_skill_upgrade`) ?
   - Quels `autoChecks` (si nécessaires) doivent être ajoutés ou évités pour ne **jamais** bloquer un utilisateur hors-ligne ou sans Drive connecté ?

4. **Raccordement `Comparaison` (`studio_comparison.rs` + `StudioComparisonView.svelte`) & Correction `prefer_faceless` :**
   - Confirme le correctif `prefer_faceless` dans `studio_comparison.rs:66` (d'où lire proprement la propriété faceless de la chaîne active ?).
   - Comment enrichir `StudioComparisonView.svelte` et `studio_comparison.rs` pour déclencher une mission Cloud A/B (avec les 1–4 slots YouTube/locaux actifs + aperçu `360p`), afficher l'état (`En attente du rapport Drive` / `Rapport détecté`), et alimenter directement le bouton `Verdict` + les commentaires de `Lecteur vidéo` (`review_live.rs`) ?
   - Quelle différence claire garder entre **`Capturer A/B`** (instant T local immédiat pour l'agent local) et **`✦ Audit Cloud A/B`** (visionnage vidéo complet via Drive) pour qu'il n'y ait aucune confusion UI ?

5. **Auto-résolution Boîte de Décisions (`store_decisions.rs`) & Routage Post-Mortem :**
   - Est-il propre et sûr d'auto-résoudre une `HumanDecisionCard` en attente dès la détection d'un `vision_reports/<id>.report.json` valide, puis de pousser un `PushEvent` WebSocket vers l'UI ?
   - Comment mapper les items du rapport Cloud (`timeline_fix`, `project_skill`, `niche_skill`, `software_gap`, `niche_style_update`) vers les APIs Rust déjà existantes (`review_live.rs`, `review_batch.rs`, `project_skills.rs`, `niche_forge/store_skills.rs`, `capability_lab/store_ops.rs`) sans créer de code dupliqué ?

6. **Stratégie Skills (`rea-video` adapté Inspiration/Monétisation), `resolve.rs` & Plafond `<= 6 000 o` :**
   - Faut-il créer **1–2 nouveaux skills globaux** (ex. `cloud_vision_inspiration_audit` + durcissement des skills existants `niche_bootstrap_factory`, `visual_production_director`, `ypp_retention_anti_slop_audit`, `skill_postmortem_evolution`) plutôt que 4 nouveaux skills séparés ?
   - Comment s'assurer que le **prompt/skill consommé par l'Agent Cloud** (qui lit Drive) reste synchronisé avec les règles du logiciel (SSOT : faut-il embarquer un `cloud_rubric.md` ou un résumé des directives dans le paquet `vision_requests/`, ou un fichier partagé `TrackContent/_studio/CLOUD_VISION_SKILLS.md` synchronisé sur Drive) ?
   - Impact exact sur `active_planner/skill_resolver.rs` (plafond `<= 6 000 o`), `agent_registry/resolve.rs` et `skills_export.rs`.

7. **Découpage pragmatique en Lots, Risques & 2–3 Anti-priorités :**
   - Propose ton découpage exact en lots ordonnés (taille `S`/`M`/`L`, nouveaux fichiers recommandés vs fichiers à ne surtout pas grossir comme `editing_bridge.rs`, `storage/mod.rs`, `composition.rs`, `studio.svelte.ts`), les risques/cas limites (ex. Drive déconnecté, conflit de sync, rapport JSON malformé par le Cloud, vidéo de 15 min trop lourde en 360p, double import), et les **2–3 choses à rejeter absolument (over-engineering)**.

---

## 4. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton rapport factuel, critique et sourcé dans :
`backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-LOCAL-OPINION.md`

Contraintes de format :
- **Mode LECTURE SEULE STRICTE** sur le code source (0 modification de fichier existant, 0 build `cargo`/`pnpm`, 0 test exécuté, 0 `git commit`).
- **Taille cible :** entre **8 Ko et 24 Ko** (dense, tranché, concret, zéro remplissage).
- **Preuves obligatoires :** chemins exacts, noms de structs/fonctions/RPC et numéros de lignes vérifiés sur `main @ 1c95a941` (distinguer `[lu]` et `[déduit]`).
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord / Angles morts du Cloud)`
  2. `## 1. Arbitrage du canal : Prompt agent local vs Mission Drive 1-clic vs API Gemini Free Tier`
  3. `## 2. Architecture Google Drive (Projet + Niche), détection auto & export aperçu 360p`
  4. `## 3. Intégration dans le Plan 19 étapes (Niche périodique, Hook 30 s, Audit Final A/B)`
  5. `## 4. Raccordement Vue Comparaison (`prefer_faceless`, UI, Verdict, Review Live) & Boîte de Décisions`
  6. `## 5. Stratégie Skills (Inspiration/Surpassement/Anti-slop), SSOT Cloud & budget <= 6 000 o`
  7. `## 6. Tableau décisionnel (Feu vert / À ajuster / À reporter / À rejeter) & Plan par lots + Anti-priorités`
