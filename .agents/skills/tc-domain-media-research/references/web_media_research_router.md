<!-- source: track-content-desktop · section: visual_research · skill_id: web_media_research_router -->

# Routeur Recherche Multi-Sources

Décompose le script ou le passage en beats concrets, sélectionne le bon canal de recherche (stock, archives, musées, SVG, YouTube, presse) et gèle des fichiers locaux réels avec SHA-256 et placements.

## Intention

Remplacer le B-roll générique par une illustration sémantique vérifiée, diversifiée (4 à 8 actifs/min) et directement intégrée à la timeline.

## Quand utiliser

Pour orchestrer l'illustration complète d'un script ou d'un chapitre en combinant plusieurs sources gratuites sans navigateur externe.

## Quand ne pas utiliser

Ne pas utiliser si la source exacte est déjà connue (appeler directement le skill de recherche ciblé).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research web_media_research_router
```

## Consigne agent

Applique le skill 'Routeur Recherche Multi-Sources' : lis d'abord .agents/skills/tc-domain-media-research/references/web_media_research_router.md et memory/agents/10-recherche-medias-broll.md. Décompose le passage ou les passages non illustrés en beats concrets (action + sujet + cadrage + ambiance + orientation), choisis la source la mieux adaptée sans utiliser de navigateur externe, télécharge de vrais fichiers locaux dans medias/<folderId>/01_sources/ via pnpm run video:scene-media (video.scene-media-acquire ; pour Pixabay seul, sites submit <request.json> --execute-now) (zéro fiche idea/reference vide), déduplique avec image-phash et crée les placements exacts dans Visuels et Montage vidéo.

## Procédure détaillée

# Routeur de Recherche Média & Visuels (`web_media_research_router`)

## Objectif & périmètre

Ce skill orchestre la recherche visuelle d'un script ou d'un passage vidéo. Il découpe la narration en beats visuels de 3 à 6 secondes, sélectionne la famille de sources la plus pertinente (Stock vidéo, Wikimedia Commons, Internet Archive, Musées/NASA, icônes SVG Iconify, Cloudflare Flux, Frame Studio, Coffre Cloud, Pool Vidéo IA 0 € ou YouTube/Presse) et applique les règles anti-répétition avant d'importer les fichiers réels dans le hub média du projet.

## Carte des 9 « Tops » 0 € (ne jamais les oublier)

1. **Top Voix TTS** (`voice_studio`) : Gemini Flash/Flash-Lite TTS → Edge TTS local illimité → Voix humaine.
2. **Top Sous-titres STT** (`cloud_stt` mode `auto`) : Gemini Transcribe 1 → Groq Whisper Turbo (ZDR en mode privé) → Cloudflare Whisper (3 000 Neurons sanctuarisés) → Whisper local.
3. **Top Détourage, Upscale & Fond IA** (`frame-studio`) :
   - Détourage (`auto_cloud_cutout`) : Cloudinary (`e_background_removal`) / Poof API / ImageKit (`e-bgremove`) → Google Flow CEF → Native Rust.
   - Upscale (`auto_upscale`) : ImageKit (`e-upscale`) → Cloudinary (`e_enhance`).
   - **Fond IA rapide 0 navigateur** : **Cloudflare `flux-1-schnell`** (`editing-studio frame-studio generate-bg`) — privilégier Flux avant d'ouvrir Google Flow pour tout fond texturé/abstrait !
4. **Top Pool Vidéo IA 0 €** (`editing-studio ai-video pool-status` / `plan-batch`) : **#1 Google Flow** (Veo 3.1 Lite 720p, pause pointe 15h–18h WAT) → **#2 LoreMotion** (LTX-2.5, jamais MiniMax H3) → **#3 HF ZeroGPU** (Wan 2.2/Kandinsky) → **#4 Adobe Firefly** (`a_roll_hero`) → **Secours `b_roll_insert`** : **Vheer** (First+End 480p), **TAAFT** (100/j `text_to_video` 480p en lot anticipé 18–20 min), **ZSky** (720p avec rognage auto `-1 200 ms`). Tout clip 480p plein écran passe par **Upsampler** (`relay-vsr-upscaler`, 3/j). **Verrou YPP absolu : <= 20 % durée, hard-block > 25 %, max 8 clips, 80–85 % montage natif, audio IA muté.**
5. **Top Sourcing Médias, B-Roll & Archives** : `video:scene-media` (Pixabay API + Wikimedia + NASA + IA + LOC + Musées CC0) → `media-archive-search.mjs` / `openverse-image-search.mjs` / `web_research_py.py` → CEF `broll-search` (Pexels, Mixkit, Coverr) → `capture-web-proof` (CEF 1920×1080 pour UI SaaS / BenchLab).
6. **Top Formats Visuels** (`visual-formats`) : 36 formats built-in en 9 familles + pénalité anti-monotonie.
7. **Top Coffre Cloud** (`editing-studio vault`) : vérifier les packs/SFX déjà stockés sur Hugging Face / GitHub Releases / Edge D1 avant de re-télécharger ; backups SQLite WAL sur Backblaze B2.
8. **Top Relais Agents CLI** : Antigravity / Claude Code / Codex CLI.
9. **Top Références Créateurs** : Creators Radar Tri-Tier + Missions Cloud Vision.

> **Règle `software_gap` & Frontière File Assistée :**
> - Si une capacité moteur manque vraiment : enregistrer un ticket structuré `software_gap` dans *Capability Lab* et appliquer le meilleur repli natif (jamais de script Python jetable).
> - **Zéro délégation de recherche à l'humain (`NO_RESEARCH_DELEGATION`)** : l'agent réalise SEUL toute recherche d'infos, d'archives, d'images libres, de B-roll stock et d'API 0 €. Seules les générations IA externes (`cef_guided`, Flow Vidéo, escalade Flow Images lente/bloquée, ou Upsampler) peuvent être déposées dans la **File Prompts Assistés**.

## Commandes CLI exactes

```text
track-content-desktop --compact agent resolve --task "<intention>" --project-id <id>
track-content-desktop --compact editing-studio ai-video pool-status
track-content-desktop --compact editing-studio ai-video plan-batch <project-id> --doc <doc.json>
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
track-content-desktop --compact sites submit <request.json> --execute-now
pnpm run video:scene-media --project-id <projet-... | folderId> --query "<action sujet cadrage>" [--role b_roll|a_roll] [--prefer video|image] [--duration-sec 5]
pnpm run video:scene-media --project-id <projet-... | folderId> --scenes-file <scenes.json | shot-list.v1.json> [--batch-name <nom>]
node backend/desktop/agent-control.mjs capture-web-proof --url <https://...> --folder-id <folderId>
```

## Acquisition par lot (`video.scene-media-acquire`)

`pnpm run video:scene-media` enchaîne Pixabay (via `sites submit --execute-now`, clé gardée dans le Keyring), les archives publiques, la découpe, le contrôle visuel et les crédits. Une `shot-list.v1.json` du Directeur Visuel est lue telle quelle : seuls les plans `video_broll` et `reuse_archive` sont acquis (2 à 12 s).

Une URL externe directe (`sourceUrl`) est refusée sans licence vérifiée : fournir `licenseName` et `licenseUrl`, ou `useYtdlp` sur une source CC BY (NC, ND et SA refusées). Les scènes refusées figurent dans `unresolved` avec leur motif.

## Procédure étape par étape

1. **Découper le script en beats** : identifier chaque unité narrative de 3 à 6 secondes et définir le besoin visuel exact (preuve documentaire, B-roll d'ambiance, capture web officielle, fond Flux, schéma vectoriel, archive historique ou plan IA borné).
2. **Router vers la bonne source** :
   - Ambiance/action moderne → `search_stock_video_public` (Pixabay API → CEF Pexels, Mixkit, Coverr).
   - Faits, cartes, portraits, schémas → `search_wikimedia_archives`.
   - Films historiques ou domaine public → `search_internet_archive`.
   - Espace, sciences, œuvres d'art CC0 → `search_open_museums_science`.
   - Pictogrammes et logos vectoriels → `search_svg_vectors_icons`.
   - Interfaces SaaS, tarifs ou pages officielles (ex. BenchLab) → `capture-web-proof` (CEF 1920×1080).
   - Fond texturé / studio rapide sans navigateur → `frame-studio generate-bg` (**Cloudflare Flux-1-schnell**).
   - Détourage / upscale rapide 0 € → `frame-studio` (`auto_cloud_cutout` / `auto_upscale`).
   - Clips vidéo IA bornés (<= 20 %, max 8 clips) → `ai_video_hero_and_broll_pool` (`ai-video pool-status` + `plan-batch`).
   - Citations presse ou extraits YouTube → `search_web_factcheck_press` / `search_youtube_transcripts_clips`.
3. **Geler et importer** : stocker les fichiers réels localement avec SHA-256 et licence vérifiée, puis lancer `editing-studio script-visuals check` avant `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Zéro image fixe prolongée** : varier les plans et sources d'un beat à l'autre.
- **Critère de validation** : `script-visuals check` passe sans média manquant ni licence ambiguë.

## Procédure opérationnelle complète

Utiliser ce skill comme point d'entrée dès qu'un agent doit illustrer un script, trouver des preuves documentaires ou préparer des médias visuels pour **VUES DU STUDIO → Visuels** et **Montage vidéo**.

### Règles non négociables

1. **Budget zéro strict** ([02-budget-automatisation.md](../../../../memory/agents/02-budget-automatisation.md)) : aucun paiement, aucune carte bancaire, aucun crédit consommé.
2. **Zéro navigateur externe** ([07-logiciel-de-bureau.md](../../../../memory/agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé)) : Chrome/Edge externes, Playwright/Puppeteer/Crawl4AI autonomes sont **interdits**. Utiliser uniquement les scripts HTTP/API (`tools/media-archive-search.mjs`, `tools/web_research_py.py`, `tools/openverse-image-search.mjs`) ou le **CEF intégré (`chrome_sites`)** via `agent-control.mjs`.
3. **Fin du « papier peint »** ([10-recherche-medias-broll.md](../../../../memory/agents/10-recherche-medias-broll.md#exigences-éditoriales--diversité-correspondance-sémantique-et-anti-répétition)) :
   - **4 à 8 actifs visuels distincts par minute** de narration.
   - **Max 2 réutilisations** d'un même média dans toute la vidéo, jamais consécutives ni dans le même chapitre.
   - **Image fixe (Ken Burns)** plafonnée à **4–6 secondes** consécutives.
   - Requête sémantique concrète (**action + sujet + cadrage + ambiance + orientation**), jamais un paysage générique passif pour un fait technique ou dramatique.
4. **Fin des fiches vides (`0 placements` / `idea` / `reference`)** : toute recherche d'illustration doit aboutir à des fichiers locaux réels dans `medias/<folderId>/01_sources/{images|b-roll|references}/` (et `02_generations/{flow_images|ai_videos}/` pour les générations IA) avec `media_path`, `media_sha256`, provenance et placement calé sur `Composition`.
5. **Nouvelle recherche dans une autre chronologie** : chaque nouvelle recherche visuelle (2ᵉ, 3ᵉ passe, etc.) doit être importée et présentée dans **une autre chronologie** (`--composition-id <id>` ou `--new-chronology`), jamais mélangée dans la chronologie d'une recherche antérieure.

### Matrice de routage immédiat (quel skill charger)

| Type de beat narratif | Skill / Outil à charger | Voie principale (zéro friction) |
|---|---|---|
| Scène contemporaine générique (bureau, route, laboratoire, sport, nature, lifestyle) | [`search_stock_video_public`](search_stock_video_public.md) | `sites` API Pixabay (si `preflight` = `ready`) → CEF `broll-search`/`broll-collect` (Pexels, Pixabay, Mixkit, Coverr) |
| Lieu réel précis, portrait historique, carte, photo d'époque, schéma encyclopédique | [`search_wikimedia_archives`](search_wikimedia_archives.md) | `node tools/media-archive-search.mjs --provider wikimedia` (sans clé, licences filtrées) |
| Film d'archive, bande d'actualité, industrie/science rétro, Prelinger | [`search_internet_archive`](search_internet_archive.md) | `node tools/media-archive-search.mjs --provider internet-archive` + coupe FFmpeg HTTP directe (`-ss ... -t ...`) + `scene-detect` |
| Espace, science, fusées, tableaux/gravures CC0, photos d'art ou CC0 générales | [`search_open_museums_science`](search_open_museums_science.md) | `media-archive-search.mjs` (`nasa`, `met-museum`, `art-institute-chicago`, `loc`) + `openverse-image-search.mjs` |
| Pictogramme, icône UI, logo tech, diagramme vectoriel pour Niveau 2/3 (`GraphicClip` / `gsap_local`) | [`search_svg_vectors_icons`](search_svg_vectors_icons.md) | `media-archive-search.mjs --provider iconify --output-svg ...` (inclut nettoyage `svgo`) |
| Page officielle, tarif SaaS ou preuve web HD (BenchLab / Tech) | `agent-control.mjs capture-web-proof` | Capture CEF 1920×1080 vers `medias/<folderId>/01_sources/references/` + SHA-256 |
| Fond texturé / studio IA rapide sans navigateur | [`frame_design_parallax_studio`](../../tc-domain-live-scene-and-motion/references/frame_design_parallax_studio.md) | `editing-studio frame-studio generate-bg` (**Cloudflare `flux-1-schnell`**, 0 navigateur) |
| Détourage sujet ou upscale d'archive 0 € | [`frame_design_parallax_studio`](../../tc-domain-live-scene-and-motion/references/frame_design_parallax_studio.md) | `editing-studio frame-studio decompose` (`auto_cloud_cutout`) / `enhance` (`auto_upscale`) |
| Pack SFX / actif réutilisable déjà archivé | `editing-studio vault` | Vérifier le Coffre Cloud local/Edge D1 (Hugging Face / GitHub Releases) |
| Citation vidéo, extrait parlé, transcription minutée, film/réplique de référence | [`search_youtube_transcripts_clips`](search_youtube_transcripts_clips.md) | `web_research_py.py yt-search / yt-transcript` (`youtube-transcript-api` + `yt-dlp`) ; Clip.Cafe = `reference_only` |
| Vérification d'un fait, date, article de presse, contexte avant de chercher un visuel | [`search_web_factcheck_press`](search_web_factcheck_press.md) | `web_research_py.py web-search / web-extract` (`ddgs` auto/bing + `trafilatura`) + Wikipedia API |
| Clip vidéo IA héros / insert borné (<= 20 %, max 8 clips) | [`ai_video_hero_and_broll_pool`](ai_video_hero_and_broll_pool.md) | `editing-studio ai-video pool-status` + `plan-batch` (Flow / LoreMotion / HF ZeroGPU / Vheer / TAAFT + Upsampler) |
| Scène impossible à filmer ou illustration stylisée sur mesure (Niveau 4) | [`google-flow-images`](../../google-flow-images/SKILL.md) | Google Flow dans CEF intégré (ou escalade vers la File Prompts Assistés si lent/bloqué) |

### Commande rapide batch A-roll & B-roll (voie recommandée zéro script jetable)

Ne **jamais** écrire un script Python jetable dans `%TEMP%` pour récupérer ou recadrer des images/vidéos. Utiliser le pipeline permanent unifié (`video.scene-media-acquire`) qui interroge Pixabay Vidéo/Photo API en CLI directe (`sites submit --execute-now`) + Wikimedia + NASA + Internet Archive + Library of Congress + Musées CC0, découpe les vidéos en `3–8 s` sans coupure interne (`PySceneDetect`), gère l'A-roll avec audio conservé (ou nettoyage de silences `clean-aroll`), vérifie le `pHash` / contraste et génère une planche-contact PNG :

```powershell
# Scène rapide (vidéo B-roll HD prioritaire, repli image libre automatique)
pnpm run video:scene-media --project-id <folderId> --query "cleanroom engineer silicon wafer macro" --role b_roll --prefer video --duration-sec 5 --batch-name test-scene

# Lot complet multi-scènes (1 à 100 scènes B-roll + A-roll) ou directement depuis plan-route
pnpm run video:scene-media --project-id <folderId> --scenes-file project/<folderId>/production/media/scenes.json --batch-name acte-01
pnpm run video:scene-media --project-id <folderId> --from-routing project/<folderId>/production/media/routing.json --batch-name acte-01
```

`--scenes-file` accepte aussi une `shot-list.v1.json` (plans `video_broll` et `reuse_archive` seulement). Une `sourceUrl` directe est refusée sans `licenseName` + `licenseUrl`, sauf `useYtdlp` sur une source CC BY.

### Pipeline obligatoire en 6 étapes

1. **Analyser le script** : découper chaque passage en beats de 2 à 6 s (`start_us` → `end_us`, `act_id`, `visual_role`, `target_medium`, `visual_brief`) via [`script_to_video_pipeline`](../../tc-domain-pipeline-and-audit/references/script_to_video_pipeline.md) et vérifier d'abord si `medias/<folderId>/` ou `editing-studio vault` contient déjà un média réutilisable.
2. **Construire une table de routage automatique** via `node tools/script-visuals-orchestrator.mjs plan-route --input <passages.json> --output <routing.json>`.
3. **Chercher et filtrer** via le skill spécialisé : 3–5 candidats max par beat, rejeter sponsorisés/payants/NC/ND, vérifier l'orientation (`16:9` ou `9:16`) et noter les contenus générés par IA.
4. **Acquérir et geler dans le hub** : préparer un manifeste `track-content-media-acquisition-v1` (max 20 médias par manifeste) et exécuter :
   ```powershell
   pnpm run video:media-research --manifest project/<folderId>/production/<nom>.json --local-project-id <folderId> --acquire
   ```
   puis `node tools/script-visuals-orchestrator.mjs ingest-acquired --input <acquired.json> --project-id <uuid> --expected-revision <rev> --output <import.json>`.
5. **Contrôler visuellement, animer et dédupliquer** : `ingest-acquired` vérifie SHA-256 et `image-phash` (`tools/web_research_py.py image-phash`). Aucun placement image ne peut rester fixe (`STATIC_IMAGE_FORBIDDEN`) : tout `ImageClip` transféré doit être animé (`keyframes`, `slow_zoom` ≤ 6 s ou `GraphicClip` motion superposé).
6. **Injecter, valider et prévisualiser** : exécuter `editing-studio script-visuals import`, `transfer-all --confirm`, animer via `timeline edit`, valider `editing-studio script-visuals check <project-id>` (0 erreur), puis rendre un preview borné via `editing-studio timeline preview <request.json>` (`240p` puis inspecter les images extraites) avant le 1080p final. Voir aussi [`memory/agents/13-pipeline-script-vers-video.md`](../../../../memory/agents/13-pipeline-script-vers-video.md).
