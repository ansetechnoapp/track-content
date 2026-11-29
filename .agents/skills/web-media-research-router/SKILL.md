---
name: web-media-research-router
description: Orchestrateur de recherche Internet et d'illustration pour Track Content. Décompose un script ou passage en beats visuels, choisit la bonne famille de sources (Stock, Wikimedia, Internet Archive, Musées/NASA, SVG Iconify, YouTube/Presse), applique les règles anti-répétition et gèle les fichiers réels dans le hub média.
---

# Routeur de Recherche Internet & Illustration (Track Content)

Utiliser ce skill comme point d'entrée dès qu'un agent doit illustrer un script, trouver des preuves documentaires ou préparer des médias visuels pour **VUES DU STUDIO → Visuels** et **Montage vidéo**.

## Règles non négociables

1. **Budget zéro strict** ([02-budget-automatisation.md](../../../memory/agents/02-budget-automatisation.md)) : aucun paiement, aucune carte bancaire, aucun crédit consommé.
2. **Zéro navigateur externe** ([07-logiciel-de-bureau.md](../../../memory/agents/07-logiciel-de-bureau.md#L222)) : Chrome/Edge externes, Playwright/Puppeteer/Crawl4AI autonomes sont **interdits**. Utiliser uniquement les scripts HTTP/API (`tools/media-archive-search.mjs`, `tools/web_research_py.py`, `tools/openverse-image-search.mjs`) ou le **CEF intégré (`chrome_sites`)** via `agent-control.mjs`.
3. **Fin du « papier peint »** ([10-recherche-medias-broll.md](../../../memory/agents/10-recherche-medias-broll.md#L157-L176)) :
   - **4 à 8 actifs visuels distincts par minute** de narration.
   - **Max 2 réutilisations** d'un même média dans toute la vidéo, jamais consécutives ni dans le même chapitre.
   - **Image fixe (Ken Burns)** plafonnée à **4–6 secondes** consécutives.
   - Requête sémantique concrète (**action + sujet + cadrage + ambiance + orientation**), jamais un paysage générique passif pour un fait technique ou dramatique.
4. **Fin des fiches vides (`0 placements` / `idea` / `reference`)** : toute recherche d'illustration doit aboutir à des fichiers locaux réels dans `medias/<folderId>/01_sources/{images|b-roll}/` avec `media_path`, `media_sha256`, provenance et placement calé sur `Composition`.
5. **Nouvelle recherche dans une autre chronologie** : chaque nouvelle recherche visuelle (2ᵉ, 3ᵉ passe, etc.) doit être importée et présentée dans **une autre chronologie** (`--composition-id <id>` ou `--new-chronology`), jamais mélangée dans la chronologie d'une recherche antérieure. Les pistes peuvent ensuite être copiées ou transférées d'une chronologie à une autre (et vice versa) depuis le menu d'actions de piste (`⋮`).

## Matrice de routage immédiat (quel skill charger)

| Type de beat narratif | Skill à charger | Voie principale (zéro friction) |
|---|---|---|
| Scène contemporaine générique (bureau, route, laboratoire, sport, nature, lifestyle) | [`search-stock-video-public`](../search-stock-video-public/SKILL.md) | `sites` API Pixabay (si `preflight` = `ready`) → CEF `broll-search`/`broll-collect` (Pexels, Pixabay, Mixkit, Coverr) |
| Lieu réel précis, portrait historique, carte, photo d'époque, schéma encyclopédique | [`search-wikimedia-archives`](../search-wikimedia-archives/SKILL.md) | `node tools/media-archive-search.mjs --provider wikimedia` (sans clé, licences filtrées) |
| Film d'archive, bande d'actualité, industrie/science rétro, Prelinger | [`search-internet-archive`](../search-internet-archive/SKILL.md) | `node tools/media-archive-search.mjs --provider internet-archive` + coupe FFmpeg HTTP directe (`-ss ... -t ...`) + `scene-detect` |
| Espace, science, fusées, tableaux/gravures CC0, photos d'art ou CC0 générales | [`search-open-museums-science`](../search-open-museums-science/SKILL.md) | `media-archive-search.mjs` (`nasa`, `met-museum`, `art-institute-chicago`) + `openverse-image-search.mjs` |
| Pictogramme, icône UI, logo tech, diagramme vectoriel pour Niveau 2/3 (`GraphicClip` / `gsap_local`) | [`search-svg-vectors-icons`](../search-svg-vectors-icons/SKILL.md) | `media-archive-search.mjs --provider iconify --output-svg ...` (inclut nettoyage `svgo`) |
| Citation vidéo, extrait parlé, transcription minutée, film/réplique de référence | [`search-youtube-transcripts-clips`](../search-youtube-transcripts-clips/SKILL.md) | `web_research_py.py yt-search / yt-transcript` (`youtube-transcript-api` + `yt-dlp`) ; Clip.Cafe = `reference_only` |
| Vérification d'un fait, date, article de presse, contexte avant de chercher un visuel | [`search-web-factcheck-press`](../search-web-factcheck-press/SKILL.md) | `web_research_py.py web-search / web-extract` (`ddgs` auto/bing + `trafilatura`) + Wikipedia API |
| Scène impossible à filmer ou illustration stylisée sur mesure (Niveau 4) | [`google-flow-images`](../google-flow-images/SKILL.md) | Google Flow dans CEF intégré |

## Pipeline obligatoire en 6 étapes

1. **Analyser le script** : découper chaque passage en beats de 2 à 6 s (`start_us` → `end_us`, `act_id`, `visual_role`, `target_medium`, `visual_brief`) via [`script-to-video-pipeline`](../script-to-video-pipeline/SKILL.md) et vérifier d'abord si `medias/<folderId>/` contient déjà un média réutilisable.
2. **Construire une table de routage automatique** via `node tools/script-visuals-orchestrator.mjs plan-route --input <passages.json> --output <routing.json>`.
3. **Chercher et filtrer** via le skill spécialisé : 3–5 candidats max par beat, rejeter sponsorisés/payants/NC/ND, vérifier l'orientation (`16:9` ou `9:16`) et noter les contenus générés par IA (Google Flow CEF + `flow-collect` pour `flow_image`).
4. **Acquérir et geler dans le hub** : préparer un manifeste `track-content-media-acquisition-v1` (max 20 médias par manifeste) et exécuter :
   ```powershell
   pnpm run video:media-research --manifest project/<folderId>/production/<nom>.json --local-project-id <folderId> --acquire
   ```
   puis `node tools/script-visuals-orchestrator.mjs ingest-acquired --input <acquired.json> --project-id <uuid> --expected-revision <rev> --output <import.json>`.
5. **Contrôler visuellement, animer et dédupliquer** : `ingest-acquired` vérifie SHA-256 et `image-phash` (`tools/web_research_py.py image-phash`). Aucun placement image ne peut rester fixe (`STATIC_IMAGE_FORBIDDEN`) : tout `ImageClip` transféré doit être animé (`keyframes`, `slow_zoom` ≤ 6 s ou `GraphicClip` motion superposé).
6. **Injecter, valider et prévisualiser** : exécuter `editing-studio script-visuals import`, `transfer-all --confirm`, animer via `timeline edit`, valider `editing-studio script-visuals check <project-id>` (0 erreur), puis rendre un preview borné via `editing-studio timeline preview <request.json>` (`240p` puis inspecter les images extraites) avant le 1080p final. Voir aussi [`memory/agents/13-pipeline-script-vers-video.md`](../../memory/agents/13-pipeline-script-vers-video.md).
