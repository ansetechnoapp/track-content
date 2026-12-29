# Cloud Architecture Brief — Quotas « Niveau Terminal », Conscience Agents & 9 Tops, Pool Vidéo IA Actif & File Multi-Projets de Prompts Assistés

- **Date :** 2026-12-29
- **Auteur :** Architecte Cloud (Gemini) — sur la base de l'audit croisé des 8 captures utilisateur + lecture directe du dépôt `main @ 6b5a51bf` + retours terrain utilisateur
- **Destinataire :** Agent Local (contre-analyse indépendante en **LECTURE SEULE stricte** avant toute implémentation)
- **Réponse attendue :** `backend/desktop/docs/architecture-review/QUOTAS-AGENTS-ASSISTED-HUB-LOCAL-OPINION.md`
- **Règle d'or de cette revue :** l'agent local a le **droit et le devoir de contredire** toute hypothèse Cloud preuves terrain à l'appui (`[E]` exécution/CLI réel, `[B]` binaire/OS Windows, `[C]` code source, `[R]` registre/schéma, `[K]` budget/modularité).

---

## 0. Synthèse de toute notre réflexion (du point de départ jusqu'à la vision cible)

Cette réflexion est partie d'un audit global de **Track Content Desktop** demandé par l'utilisateur à partir de 8 captures réelles du logiciel et de ses terminaux (`Paramètres → Google Drive`, `Connexions & Clés API` à 12/14, `Quotas & Contexte`, `Planificateur actif` sur *BenchLab EP01*, terminal `Claude Code /usage` et terminal `Antigravity CLI 1.6.5 /usage`).

Cinq questions structurantes ont guidé toute notre analyse :
1. **Réalité terrain des 14 services configurés :** les 12 services déjà connectés à 0 € (Google AI Studio, Groq, Cloudflare Workers/Flux/D1, Poof, Cloudinary, ImageKit, Hugging Face, GitHub Releases, Backblaze B2, Pixabay, Google Drive, YouTube) sont-ils **réellement câblés et utilisés activement** par le logiciel et par les agents ?
2. **Cartographie des « Tops » & anti-surcharge de contexte :** quels classements/cascades déterministes existent dans le logiciel, les agents les connaissent-ils vraiment, et disposent-ils d'un système « chercher → trouver → utiliser → passer à la suite » sans saturer leur fenêtre de contexte ? Et quand une capacité manque vraiment dans le logiciel, passent-ils bien par **`software_gap`** dans *Capability Lab* ?
3. **Activation réelle du Pool Vidéo IA 0 € (dont TAAFT, LoreMotion, HF ZeroGPU, Vheer, ZSky, Upsampler) :** pourquoi le comparatif Top 10 (notamment **TAAFT 100 clips/j** + rehaussement **Upsampler** et le cas **Agnes AI Free API**) n'est-il pas encore activement exploité dans la logique — **tout en maintenant un verrou absolu anti-vidéo 100 % générée** (`<= 20 %` durée, hard-block `> 25 %`, max 8 clips, 80–85 % montage natif) ?
4. **Lisibilité des Quotas :** pourquoi les terminaux (`Claude Code` et `Antigravity 1.6.5`) sont-ils infiniment plus clairs et fiables que l'interface *Quotas & Contexte* du logiciel ?
5. **Partage intelligent Automatisation vs Aide Humaine (« File Multi-Projets de Prompts & Génération Assistée ») :** comment permettre à l'humain d'aider ponctuellement sur les actions génératives externes trop lentes, fragiles ou interdites aux bots (copier un prompt déjà prêt → coller sur le site → générer → auto-importer dans le bon projet sans réfléchir ni classer), **sans JAMAIS déléguer à l'humain des tâches de recherche média/info que l'agent peut obtenir seul** (scripts HTTP/API ou CEF intégré) ?

---

## 1. Constat vérifié sur le code source (`main @ 6b5a51bf`)

### 1.1 Ce qui est déjà solidement câblé (et qu'il faut préserver, pas réinventer)
* **Moteurs 0 € déjà codés en Rust avec gardes anti-facture :**
  * `cloud_stt/mod.rs` : cascade auto `Gemini Transcribe 1 → Groq Whisper Turbo → Cloudflare Whisper → Whisper local` (et `Groq ZDR → Local` en mode privé).
  * `frame_studio/{creative_cloud.rs, ephemeral_media.rs, ephemeral_enhance.rs, decompose.rs}` : cascade éphémère avec suppression cloud garantie (`EphemeralRemoteGuard`) : `Cloudinary` (22k/25k tx) / `Poof` (95/100) / `ImageKit` (620/650 unités), plus fonds `Cloudflare flux-1-schnell` avec 3 000 Neurons sanctuarisés pour le STT.
  * `voice_studio/pipeline.rs` : cascade `Gemini TTS macro-blocs Quota-Safe → Edge TTS local`.
  * `asset_vault/` : `Hugging Face` (100 Go), `GitHub Releases` (< 2 Gio), `Cloudflare D1 Edge Index` (ETag 304), `Backblaze B2` (snapshots SQLite WAL-safe).
  * `sites.rs` : API native **Pixabay** (cache 24 h, 100 req/min) ; **Pexels** suspendu côté Pexels pour les nouvelles clés API → contournement CEF intégré (`broll-search pexels`).
  * `ai_video_pool/` + `resources/editing-studio/ai-video-providers.v1.json` + `provider_provenance.rs` + `copyright_audit.rs` : 9 fournisseurs commerciaux en liste blanche, 11 en liste noire (`movoa`, `meta_vibes`, `gizai`, `pavo_app`, etc.), provenance globale `media_provenance_by_sha256`, plafonds YPP (`<= 20 %`, hard-block `> 25 %`, max 8 clips, mute audio IA).
* **Système anti-surcharge de contexte déjà présent :**
  * 6 routeurs compacts `agentskills.io` générés par `editing_studio/skills_export.rs`.
  * `agent_registry/resolve.rs` (`agent resolve --task "<intention>"`, plafonné à `4 096` octets).
  * `active_planner/` (`active-planner next`, plafonné à `6 000` octets).
  * `capability_lab/` (`SoftwareGapRecord` avec 7 couches `rust/webgl/cli/ui/audio/assets/workflow`).
  * `GovernanceScreen.svelte` : déjà structuré en 4 onglets (`inbox | vision | rules | history`) avec bascule `Projet actif | Toute la chaîne` et un précédent direct de file multi-projets 1-clic (`VisionMissionQueuePanel.svelte` avec `scope = 'all' | 'project' | 'niche'`).

---

## 2. Les 18+ failles et manques identifiés (à faire contre-auditer par l'agent local)

### Bloc A — Quotas « Niveau Terminal » & Visibilité Pool Vidéo IA 0 €
1. **Antigravity (`agy`) figé sur l'ancienne hypothèse `agy 1.5.2` :**
   * En `local_chat/usage.rs:940-949`, la phrase `"Quota serveur non exposé par agy 1.5.2 (suivi local)"` est codée en dur.
   * Or la capture terminal utilisateur du 29/12/2026 montre **`Antigravity CLI 1.6.5`** affichant clairement 2 groupes séparés : **GEMINI MODELS** (`85.43%` restant semaine, refresh `4d 3h 47m`, 5 h `100%`) et **CLAUDE AND GPT MODELS** (`50.00%` restant semaine, refresh `3d 22h 59m`, 5 h `100%`) + plan `Google AI Pro`.
   * *Hypothèse Cloud à vérifier par l'agent local :* pourquoi le logiciel détecte-t-il encore `1.5.2` (`C:\Users\kevin\.gemini\bin\agy.exe` + `agy.version.json`) alors que le terminal lance `1.6.5` ? Existe-t-il deux installations `agy`, un `agy.version.json` obsolète, et quelle commande non-interactive (`agy usage --json` ? autre ?) et latence réelle expose `1.6.5` sur Windows ?
2. **Bug mathématique critique dans `local_chat/usage.rs::parse_rate_limit_window` (~ligne 245) :**
   * `if v <= 1.0 && obj.get("utilization").is_some() && v > 0.0 { v * 100.0 }` transforme une utilisation Claude réelle de `1.0` (**1 %**) en **100 % épuisé** (ce qui fausse aussi `suggest_fallback_target()` dont le seuil d'exclusion est `>= 98.0`).
   * *Correction proposée :* distinguer explicitement les champs `0..100` (Claude `utilization`, Codex `used_percent`) des fractions `0..1` (Antigravity `remainingFraction` → `used = (1.0 - frac) * 100.0`).
3. **Sonde Claude OAuth (`probe_claude_oauth_usage_opt_in`) :**
   * Opt-in caché en bas du popover (`allow_claude_oauth_probe: false` par défaut), `User-Agent` figé (`claude-code/2.1`), champs `seven_day_opus` / `seven_day_sonnet` / `extra_usage` ignorés, et surtout **effacement des dernières barres serveur valides** (`save_quota_cache(..., None, None, ...)`) dès qu'un HTTP `429` ou `401` survient.
   * *À vérifier localement :* endpoint exact actuel (`api.anthropic.com/api/oauth/usage` vs évolution récente) et comportement sur `claude.exe` installé (lecture seule stricte, 0 écriture `.credentials.json`, 0 fuite de jeton).
4. **Lisibilité UI Quotas (`ChatQuotaPopover.svelte`, `LocalAgentSubscriptionsCard.svelte`) :**
   * Aligner la lisibilité sur les terminaux : **2 barres nettes `5 h` / `7 j` avec `%` + compte à rebours reset exact**, support des **sous-groupes de modèles** (`modelGroups[]` pour Antigravity *Gemini* vs *Claude & GPT* et éventuellement Claude par famille), relégation des chemins `.exe` tronqués en tooltip, et message honnête pour Codex (`Relevé serveur au 1er tour Codex` + persistance tant que `resets_at` non expiré).
5. **Pool Vidéo IA 0 € absent de `collect_media_quotas_snapshot()` (`local_chat/usage.rs:815`) :**
   * Ajouter les compteurs issus de `ai_video_pool::quota::quick_pool_status()` (Google Flow 5/j + alerte pause pointe `15h–18h WAT`, LoreMotion 12/j, HF ZeroGPU 3/j, TAAFT 100/j, Vheer 8/j, ZSky 10/j, Upsampler 3/j) dans le tiroir Quotas médias 0 € + micro-jauges d'usage sur les cartes *Paramètres → Connexions & Clés API* (preuve d'activité réelle).

### Bloc B — Cerveau des Agents, 9 Tops, Pool Vidéo IA Actif & Réflexe `software_gap`
6. **Prompt système du Chat intégré (`local_chat/runner.rs::compose_turn_prompt`, lignes 360–375) :**
   * Aujourd'hui, le mode Studio n'injecte qu'une phrase générique sans mentionner `agent resolve`, `active-planner next`, les 6 routeurs de skills, les 9 Tops 0 € (`video:scene-media`, `frame-studio`, `ai-video`, `cloud_stt`, `vault`, `Cloudflare Flux`) ni l'obligation `software_gap`.
   * *Correction proposée :* préambule compact (~400–500 octets) verrouillant le réflexe « `agent resolve` d'abord → `active-planner next` → pipelines natifs 0 € → `software_gap` si vrai manque moteur, jamais de script jetable ».
   * *Question mode Conseil :* Claude Conseil (`--tools Read,Glob,Grep`) ne peut exécuter aucune lecture CLI ; comment enrichir au mieux `studio_context` (sans casser la sécurité lecture seule ni alourdir le prompt) ?
7. **`agent_registry/resolve.rs` exclut `Surface::Script` (ligne 158) :**
   * `commands()` ne cherche que dans `vec![Surface::Cli, Surface::Live]`. Un agent qui demande *« chercher vite des images illustratives ou B-roll sans navigateur »* ne reçoit donc pas `video:scene-media`, `media-archive-search.mjs`, `openverse-image-search.mjs` ou `agent-control.mjs broll-search` dans son colis de 4 Ko.
   * *Correction proposée :* inclure jusqu'à 2 résultats `Surface::Script` dans `resolve.rs` (dans la limite stricte `MAX_RESPONSE_BYTES = 4_096`) + enrichir les mots-clés FR/EN dans `catalog_cli_ai_video.rs` (`taaft`, `vheer`, `zsky`, `upsampler`, `firefly`, `upscale`, `i2v`) et `catalog_scripts.rs`.
8. **Activation réelle de TAAFT (#4, 100/j) & Upsampler dans `ai_video_pool/planner.rs` (en gardant le verrou anti-100 %-IA intact) :**
   * **Bug trouvé (`planner.rs:113`) :** quand un beat IA n'a pas de mode explicite, `planner.rs` impose `AiVideoMode::FirstFrameI2v`. Comme `taaft` ne déclare que `text_to_video`, `recommend_provider()` l'élimine systématiquement et renvoie `None` même en pause pointe Flow (`15h–18h WAT`) ou quotas 720p épuisés !
   * **Corrections proposées :**
     * Autoriser un **repli contrôlé `b_roll_insert` vers `text_to_video` (`taaft`)** quand aucun fournisseur I2V 720p n'est disponible ou quand aucune image ancre n'est requise (sans jamais abaisser les `a_roll_hero` qui exigent 720p+ I2V).
     * Ajouter sur `PlannedAiVideoBeat` des métadonnées explicites : `needsUpscale: bool` (vrai pour `480p` : `taaft`, `vheer`), `recommendedUpscaler: Option<String>` (`"upsampler"` si dispo, sinon floutage/incrustation), et `dispatchStrategy: "on_demand" | "background_batch"` (`"background_batch"` pour `taaft` file 18–20 min et `colab_gpu_notebook`).
     * Ajouter **`vidou`** (`vidou.ai`) en liste noire monétisation (`blacklistedProviders`) pour ne pas laisser ses fichiers en `Unverified`.
     * Enregistrer un vrai ticket **`software_gap`** dans *Capability Lab* pour **Agnes AI Free API** (#3, 83/100, 720p 4–12 s I2V automatisable HTTP) — en attente de validation clé + étanchéité juridique vis-à-vis de `app.pavo-ai.work`.
     * **Verrou absolu préservé :** `maxAiVideoSharePct = 20`, `hardBlockAiVideoSharePct = 25`, `maxAiVideoClips = 8` (3 A-roll + 5 B-roll), 80–85 % montage natif minimum, audio IA muté par défaut.
9. **Mise à jour des routeurs/skills & hygiène sourcing web fin 2026 :**
   * Intégrer explicitement dans `web_media_research_router.md` : **Cloudflare `flux-1-schnell`** (fonds rapides 0 navigateur), **Frame Studio** (`auto_cloud_cutout` / `auto_upscale`), **Coffre Cloud (`vault`)** et **Pool Vidéo IA** (`ai-video` avant tout accès Flow).
   * Auditer `tools/media-archive-search.mjs` et `tools/openverse-image-search.mjs` (conformité `User-Agent` Wikimedia 2026, backoff `403/429`, zéro dépendance Google Custom Search API qui ferme le 01/01/2027).
   * Évaluer une action propre de **capture d'URL officielle 1920×1080** via CEF pour les chaînes Tech (*BenchLab : n8n vs Make vs Zapier*).
   * Synchroniser `.agents/skills/` (`skills_export.rs`) + test de garde anti-dérive.

---

## 3. Nouvelle brique stratégique : la « File Multi-Projets de Prompts & Génération Assistée » (Lot C)

L'utilisateur a formulé un rappel produit majeur qui complète parfaitement notre architecture *Agent-First + Humain Directeur Artistique* :

> L'humain est aussi là pour aider rapidement sur les tâches manuelles pénibles pour un bot — en particulier **coller des prompts déjà préparés sur des sites de génération vidéo/image** et récupérer les médias pour les projets concernés — **dans un espace central multi-projets**, avec un maximum d'automatisation pour que l'humain n'ait ni à parler, ni à réfléchir, ni à classer les fichiers. **Mais** on ne doit **JAMAIS** se décharger sur l'humain de travaux de recherche média/info que l'agent peut obtenir seul (scripts HTTP/API ou CEF intégré).

### 3.1 La frontière d'or : Qu'est-ce que l'agent fait SEUL vs Qu'est-ce qui va dans la File Assistée ?

| Catégorie d'action | Exécutant autorisé | Règle stricte |
|---|---|---|
| **Recherche d'infos, fact-checking, presse, transcriptions YT** | **100 % Agent seul** (`web_research_py.py`, Wikipedia, `yt-dlp`) | **INTERDIT** de mettre dans la File Assistée. |
| **Recherche & téléchargement d'images/B-roll libres** (`Pixabay API`, `Wikimedia`, `Internet Archive`, `NASA`, `Musées CC0`, `Openverse`, `Iconify`) | **100 % Agent seul** (`video:scene-media`, `media-archive-search.mjs`, `openverse-image-search.mjs`) | **INTERDIT** de mettre dans la File Assistée. |
| **Traitements IA 0 € par API** (`Gemini TTS/STT`, `Groq`, `Cloudflare STT/Flux`, `Cloudinary`, `Poof`, `ImageKit`) | **100 % Agent seul** (Rust natif) | **INTERDIT** de mettre dans la File Assistée. |
| **Recherche B-roll stock dans CEF** (`Pexels`, `Mixkit`, `Coverr` via `broll-search` / `broll-collect`) | **Agent seul par défaut** | Uniquement une carte `unlock_gate` courte si CAPTCHA Cloudflare — jamais la recherche entière. |
| **Génération vidéo/image sur sites `cef_guided` (anti-bot, pré-roll pub, file longue, UI mouvante)** : `LoreMotion`, `TAAFT` (file 18–20 min), `HF ZeroGPU`, `Adobe Firefly`, `Vheer`, `ZSky`, `Upsampler` | **File Assistée Multi-Projets** (Agent prépare 100 % du prompt + ancre + cible ; Humain copie/colle/génère ; logiciel auto-importe) | **Cas d'usage n° 1 de la File.** L'agent ne se bloque PAS : il enfile les cartes et continue le reste du montage en parallèle. |
| **Google Flow (`cef_flow`) — arbitrage temps/fiabilité** | **Agent seul par défaut, bascule intelligente vers File Assistée** | Si l'automatisation CEF Flow dépasse un seuil de lenteur/échec (ex. `> 90 s` sur un clic, `>= 2` échecs sélecteur DOM, CAPTCHA/login) OU pour un gros lot urgent, l'agent bascule automatiquement le lot (`flow-batch-plan` / `flow-video-plan`) dans la File Assistée plutôt que de brûler 10 min et des tokens. |
| **Prompts préparés par l'Agent Cloud (Gemini Web)** | **File Assistée Multi-Projets** (via Google Drive `docs/gemini_bridge/` → ingestion automatique) | Un agent Cloud peut déposer un fichier JSON de prompts pour un projet, qui apparaît aussitôt dans la même file locale ! |

### 3.2 Parcours Humain « Zéro réflexion, Zéro parole, Zéro classement »
1. **Un seul endroit multi-projets (pas de nouvel écran isolé dans la Sidebar) :**
   * Proposition Cloud : intégrer la **File Prompts & Générations** comme **nouvel onglet dans `Gouvernance & Décisions`** (aux côtés de *Boîte de décisions* et *Missions Vision*, sur le modèle déjà éprouvé de `VisionMissionQueuePanel.svelte`), avec un badge compteur visible et des filtres :
     * **Portée :** `Tous les projets` (par défaut pour travailler en lot !) · `Chaîne active` · `Projet actif`.
     * **Groupement :** par **Fournisseur / Site** (`Google Flow`, `LoreMotion`, `TAAFT`, `Vheer`, `ZSky`, `HF ZeroGPU`, `Upsampler`) ou par **Projet** — pour que l'humain ouvre *LoreMotion* ou *TAAFT* une seule fois et colle 4 prompts de 2 projets différents en 60 secondes !
2. **Anatomie d'une carte ultra-actionnable (zéro texte à rédiger par l'humain) :**
   * En-tête compact : `[Badge Projet + Chaîne]` · `[Beat / Timecode ex. 00:18–00:24]` · `[Fournisseur + Statut quota / alerte pause pointe 15h–18h WAT]` · `[Source: Agent Local | Agent Cloud]`.
   * **Bloc Prompt prêt à l'emploi** + bouton principal **`📋 Copier le prompt`** (et si `first_frame` / image référence requise : miniature + bouton **`📎 Copier / Révéler l'image ancre`**).
   * **Pilules réglages exacts** en lecture 1 seconde : `16:9` · `720p` · `Modèle : LTX-2.5` · `⚠ Ignorer MiniMax H3` (ou `TAAFT : lancer en arrière-plan 18–20 min`).
   * Bouton **`🌐 Ouvrir sur <Site> (CEF)`** : ouvre l'URL exacte du fournisseur dans le CEF intégré **en armant automatiquement le contexte de réception (`active_assisted_job_id`)** pour cette carte !
3. **Boucle de retour 100 % automatique (zéro « Enregistrer sous », zéro renommage) :**
   * Dès que le téléchargement CEF se déclenche (`native_downloads.rs`), si un `active_assisted_job_id` correspond à l'hôte (ou via glisser-déposer / `Capturer` sur la carte) :
     1. Copie atomique dans le **bon projet** (`medias/<folderId>/02_generations/ai_videos/` ou `01_sources/images/`) ;
     2. Calcul `sha256` + scellage `MediaProvenanceV1` (`provider_provenance.rs`) + enregistrement dans `AiVideoQuotaStore` ;
     3. Rattachement automatique au `passage_id` cible dans `ScriptVisualDocument` (création/mise à jour du candidat avec `media_path`, `media_sha256`, provenance) + marquage `needsUpscale` / `needsEndcardTrimMs` si applicable ;
     4. Passage de la carte en statut `done` (ou `awaiting_upscale` → auto-génère la carte **Upsampler** si 480p plein écran !) et **notification temps réel WebSocket + réveil de l'agent**.
   * **Fallback drag-and-drop / sélection fichier 1-clic** sur la carte au cas où l'humain a récupéré un fichier hors CEF (avec la même validation SHA-256 + provenance + liaison `passage_id`).

### 3.3 Garde-fous critiques de la File Assistée
* **Anti-abus agent (`NO_RESEARCH_DELEGATION`) :** le schéma d'insertion dans la File Assistée accepte uniquement des types génératifs/transformation bornés (`ai_video_clip`, `ai_image_plate`, `video_upscale`, `flow_batch_images`), avec `provider_id` issu de la liste blanche + respect obligatoire des plafonds `EpisodeAiCaps` (`<= 20 %` / max 8 clips). Un agent ne peut **techniquement pas** créer une tâche de recherche Pixabay/Wikimedia/B-roll dans cette file !
* **Non-bloquant par défaut :** créer des cartes dans la File Assistée ne met PAS l'autopilote en blocage dur tant que d'autres étapes non dépendantes (voix, LiveScene, archives, B-roll scripté) peuvent avancer.

---

## 4. Bloc D — Finitions UI/UX & Cohérence Écrans (constatées sur les captures)

10. **Google Drive `auto_sync_enabled` (Image 1 + `rg "auto_sync_enabled"`) :** la case cochée et les boutons `5 min | 10 min | 15 min` ne déclenchent actuellement aucun timer arrière-plan dans Rust. Trancher proprement : **soit** câbler un vrai timer discret (uniquement si dirty + non verrouillé), **soit** retirer les boutons `5/10/15 min` et afficher clairement *Synchronisation à la demande*.
11. **Bug visuel barre collante `SettingsDriveTab.svelte` (Image 1) :** `Réglages enregistrés / Enregistrer la configuration` chevauche et coupe la carte `Guide GEMINI_INDEX.md`. Corriger l'espacement / flux bas de page.
12. **Planificateur actif (Image 6) :** compacter les 5 barres horizontales empilées (regrouper la politique de revue dans un popover compact) et éviter que le tiroir `NOYAU STYLE & SKILLS` recouvre la minimap en bas à droite.
13. **Page *Connexions & Clés API* (Images 3–5) :** ajouter le filtre `Manquants (2)`, afficher un badge honnête `API en pause · CEF prêt` sur Pexels, ajouter les micro-jauges d'usage réel sur les cartes 0 €, corriger le `?` isolé dans `OAuth navigateur, clés & guides ?` et masquer discrètement le `OAuth Client ID` dans *Configuration avancée*.
14. **Badge version `Desktop v0.1.0` figé (Images 1 & 3) + ménage des 3 fichiers de diagnostic anciens à la racine `backend/desktop/`** (`.text-audio-cdp-diagnostic.json`, `playback-audit-input.json`, `playback-audit-request.json` si non utilisés par les tests).

---

## 5. Plan Directeur Proposé (4 Lots Séquentiels)

| Lot | Intitulé | Contenu principal | Priorité |
|---|---|---|---|
| **Lot A** | **Quotas « Niveau Terminal » & Pool Vidéo IA Visible** | Support `Antigravity CLI 1.6.5` (groupes *Gemini* / *Claude & GPT*), fix bug critique `v <= 1.0 → 100 %`, durcissement sonde Claude OAuth (sans effacer le cache sur 429/401), refonte barres `%` + reset dans `ChatQuotaPopover` & `LocalAgentSubscriptionsCard`, ajout `ai_video_pool` dans `collect_media_quotas_snapshot()` + micro-jauges *Connexions*. | **P1 (Immédiat)** |
| **Lot B** | **Cerveau Agents, 9 Tops, Pool Vidéo IA Actif & `software_gap`** | Préambule compact `local_chat/runner.rs`, `Surface::Script` dans `agent_registry/resolve.rs`, enrichissement mots-clés `catalog_cli_ai_video.rs`, fix `ai_video_pool/planner.rs` (repli contrôlé `b_roll_insert` → `taaft` + `needsUpscale` → `upsampler` + `background_batch` + `vidou` blacklisté + plafonds anti-100 %-IA préservés), ticket `software_gap` Agnes AI Free API, mise à jour routeurs/skills + audit scripts HTTP 2026 (`Wikimedia`/`Openverse`). | **P1 bis** |
| **Lot C** | **File Multi-Projets « Prompts & Génération Assistée »** | Store SQLite SSOT multi-projets (`assisted_prompt_jobs` ou module dédié), CLI/RPC + ingestion Cloud Drive, garde-fou anti-délégation de recherche (`NO_RESEARCH_DELEGATION`), onglet dédié dans `Gouvernance & Décisions` (groupement par site/projet, 1-clic Copier prompt + Copier/Révéler ancre + Ouvrir CEF armé), auto-routage des téléchargements `native_downloads.rs` → bon projet + provenance SHA-256 + liaison `passage_id` + chaîne auto 480p → Upsampler. | **P2 (Fort levier prod)** |
| **Lot D** | **Finitions UI/UX & Cohérence Écrans** | Décision finale `auto_sync_enabled` Drive, fix chevauchement `SettingsDriveTab`, compaction barre + minimap *Planificateur actif*, filtre `Manquants` + badge Pexels + `?` + masquage Client ID, version build dynamique, ménage racine. | **P3** |

---

## 6. Questions précises pour la contre-analyse de l'Agent Local (LECTURE SEULE STRICTE)

Merci d'auditer le poste et le dépôt **sans rien modifier** et de répondre factuellement aux **8 points suivants** dans `backend/desktop/docs/architecture-review/QUOTAS-AGENTS-ASSISTED-HUB-LOCAL-OPINION.md` :

1. **Terrain `Antigravity CLI 1.6.5` vs `1.5.2` :**
   * Vérifie quels binaires `agy` / `antigravity` existent sur le poste (`%USERPROFILE%\.gemini\bin\agy.exe`, `PATH`, `%LOCALAPPDATA%`), ce que contient `agy.version.json`, ce que renvoie `agy --version` et `agy --help`, et **quelle commande exacte** (ex. `agy usage --json` ou autre) expose les quotas *Gemini* + *Claude & GPT* vus dans le terminal, ainsi que sa **latence mesurée en ms** et son schéma JSON exact (sans jamais afficher aucun jeton/secret).
2. **Terrain `Claude Code` & `Codex` :**
   * Vérifie le bug `v <= 1.0 → 100 %` dans `local_chat/usage.rs:245`, la version réelle de `claude.exe`, le format réel de la réponse/endpoint OAuth (lecture seule sans jamais modifier `.credentials.json` ni logger de secret), et si la garde `429/401` conservant le dernier relevé horodaté pose un quelconque effet de bord.
3. **Architecture du Lot B (`runner.rs`, `resolve.rs`, `planner.rs`) :**
   * Vérifie les tailles exactes de `local_chat/runner.rs`, `agent_registry/resolve.rs`, `ai_video_pool/planner.rs`, `ai_video_pool/quota.rs` et `catalog_cli_ai_video.rs`.
   * Valides-tu le repli contrôlé `b_roll_insert → taaft (text_to_video)` + `needsUpscale → upsampler` sans casser les tests existants de `ai_video_pool/tests.rs` ni affaiblir le plafond `<= 20 % / 8 clips` ?
   * Quel est ton diagnostic exact sur les scripts `tools/media-archive-search.mjs`, `tools/openverse-image-search.mjs` et `tools/web_research_py.py` (User-Agent Wikimedia, backoff, absence de Google Custom Search, pertinence d'une commande `capture-web-proof` CEF pour *BenchLab*) ?
4. **Évaluation terrain des actions navigateur lentes vs File Assistée (Lot C) :**
   * En te basant sur le code réel de `agent-control/{flow-page.mjs, flow-commands.mjs, broll-commands.mjs, browser-ensure.mjs}` et ton expérience terrain des tests/runs, **quelles actions navigateur prennent réellement trop de temps ou échouent trop souvent** pour un agent et méritent une bascule/escalade rapide vers la File Assistée (avec seuils chiffrés proposés : ex. timeout / nb d'échecs DOM) — et lesquelles doivent **impérativement** rester 100 % automatisées côté agent ?
5. **Architecture SSOT & UX de la File Multi-Projets « Prompts & Génération Assistée » (Lot C) :**
   * **Stockage :** vaut-il mieux une table SQLite dédiée dans un nouveau module `src/assisted_prompts/` (pattern `CREATE TABLE IF NOT EXISTS`, zéro migration `storage/mod.rs`) ou l'étendre dans `ai_video_pool` / `autopilot` ?
   * **Emplacement UI :** valides-tu un 5ᵉ onglet dans `GovernanceScreen.svelte` (qui fait déjà combien de Ko ?), ou un composant dédié monté dans `GovernanceScreen` + un raccourci dans `WorkPanel` / `StudioVisualsView` ?
   * **Auto-routage CEF (`native_downloads.rs` + `media_import.rs` + `provider_provenance.rs`) :** comment verrouiller proprement le contexte de réception (`active_assisted_job_id`) quand l'humain ouvre un site depuis une carte de la File, afin que le téléchargement atterrisse dans le **bon projet** (même si un autre projet est ouvert dans le Studio !) et se lie automatiquement au bon `passage_id` sans risquer d'écraser une autre session ?
   * **Entrée Agent Cloud (Gemini Web) :** quel contrat de fichier Drive léger (`docs/gemini_bridge/assisted_prompts/` ou extension de `propositions/` ?) s'intègre le plus proprement avec `google_drive/editing_bridge.rs` et `vision_missions/inbox_watcher.rs` ?
6. **Arbitrage `Google Drive auto_sync_enabled` & Finitions Lot D :**
   * Recommandes-tu de **câbler un vrai timer arrière-plan** pour `auto_sync_enabled` (et à quel coût/risque de verrous SQLite/Drive) ou de **retirer les boutons `5/10/15 min`** et assumer la synchro à la demande ?
   * Vérifie les fichiers exacts à toucher pour les 4 finitions (`SettingsDriveTab.svelte`, `PlannerCanvasScreen.svelte` / `PlannerReviewPolicyBar.svelte`, `SettingsConnectionsTab.svelte`, version build, et si les 3 fichiers racine `.text-audio-cdp-diagnostic.json`, `playback-audit-*.json` sont référencés par des tests).
7. **Budgets de modularité & fichiers protégés (Gate 2) :**
   * Liste tout fichier du périmètre Lots A–D proche des plafonds (`200 Ko` Rust, `45 Ko` Svelte/CSS) et les extractions préventives à prévoir avant de coder.
8. **Tableau Décisionnel Final & Conseils francs :**
   * Rends un tableau synthétique `Brique | Verdict (Feu vert / À ajuster / À rejeter) | Lot | Risque / Preuve | Conseil concret`, plus toute idée meilleure que tu vois depuis le terrain local pour rendre la collaboration **Agent Local + Agent Cloud + Humain** encore plus fluide.
